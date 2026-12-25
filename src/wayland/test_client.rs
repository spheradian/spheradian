//! A minimal Wayland client for testing the server end to end.

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use wayland_client::backend::ObjectId;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer,
    wl_data_source, wl_keyboard, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{
    delegate_noop, event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::shell::client::{
    xdg_popup, xdg_positioner, xdg_surface, xdg_toplevel, xdg_wm_base,
};
use wayland_protocols_misc::server_decoration::client::{
    org_kde_kwin_server_decoration, org_kde_kwin_server_decoration_manager,
};

const TEXT: &str = "text/plain;charset=utf-8";

type KdeDecorationManager =
    org_kde_kwin_server_decoration_manager::OrgKdeKwinServerDecorationManager;

#[derive(Default)]
pub struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    subcompositor: Option<wl_subcompositor::WlSubcompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    seat: Option<wl_seat::WlSeat>,
    data_manager: Option<wl_data_device_manager::WlDataDeviceManager>,
    cursor_shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    decorations: Option<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
    kde_decorations: Option<KdeDecorationManager>,
    /// The answers about who draws the title bar.
    pub decoration_modes: Vec<WEnum<zxdg_toplevel_decoration_v1::Mode>>,
    enter_serial: u32,
    pointer_serial: u32,
    press_serial: u32,
    copied: Vec<u8>,
    offer: Option<wl_data_offer::WlDataOffer>,
    pub selection_events: u32,
    pub frames_done: u32,
    pub button_times: Vec<u32>,
    /// Evdev button code and whether it was pressed.
    pub buttons: Vec<(u32, bool)>,
    pub scrolls: Vec<ScrollEvent>,
    pub keyboard_on: Option<ObjectId>,
    /// Evdev codes, and whether the key went down.
    pub keys: Vec<(u32, bool)>,
    /// The surface below the pointer and the position on it.
    pub pointer_at: Option<(ObjectId, f64, f64)>,
    /// Menu index with the x, y, width and height it was given.
    pub menu_configures: Vec<(usize, [i32; 4])>,
    /// Menu index with the token of the answered request.
    pub menu_repositions: Vec<(usize, u32)>,
    pub menus_dismissed: Vec<usize>,
    pub window_configures: Vec<WindowConfigure>,
    pub capabilities: Vec<xdg_toplevel::WmCapabilities>,
    pub close_requests: u32,
}

/// The size and states a window was asked to take.
#[derive(Debug)]
pub struct WindowConfigure {
    pub size: (i32, i32),
    pub states: Vec<xdg_toplevel::State>,
}

#[derive(Debug, PartialEq)]
pub enum ScrollEvent {
    /// Distance along an axis. Positive is down or right.
    Distance(wl_pointer::Axis, f64),
    /// Whole wheel steps along an axis.
    Steps(wl_pointer::Axis, i32),
    Stop(wl_pointer::Axis),
}

/// Where a menu opens, relative to its parent.
#[derive(Clone, Copy)]
pub struct MenuSpec {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub grab: bool,
}

#[derive(Clone, Copy)]
pub enum Parent {
    Window,
    Menu(usize),
}

pub struct Menu {
    pub surface: wl_surface::WlSurface,
    xdg: xdg_surface::XdgSurface,
    popup: xdg_popup::XdgPopup,
}

pub struct TestClient {
    queue: EventQueue<State>,
    conn: Connection,
    device: wl_data_device::WlDataDevice,
    pointer: wl_pointer::WlPointer,
    surface: wl_surface::WlSurface,
    xdg: xdg_surface::XdgSurface,
    pub toplevel: xdg_toplevel::XdgToplevel,
    pub menus: Vec<Menu>,
    pub state: State,
}

impl TestClient {
    /// Connects and maps a toplevel. `pump` must run the server.
    pub fn connect(stream: UnixStream, pump: &mut dyn FnMut()) -> Self {
        let conn = Connection::from_socket(stream).expect("client connection");
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let mut state = State::default();
        settle(&conn, &mut queue, &mut state, pump);

        let seat = state.seat.clone().expect("wl_seat");
        let _keyboard = seat.get_keyboard(&qh, ());
        let pointer = seat.get_pointer(&qh, ());
        let manager = state.data_manager.clone().expect("wl_data_device_manager");
        let device = manager.get_data_device(&seat, &qh, ());
        let surface = state
            .compositor
            .as_ref()
            .expect("wl_compositor")
            .create_surface(&qh, ());
        let xdg = state
            .wm_base
            .as_ref()
            .expect("xdg_wm_base")
            .get_xdg_surface(&surface, &qh, ());
        let toplevel = xdg.get_toplevel(&qh, ());
        surface.commit();
        settle(&conn, &mut queue, &mut state, pump);
        Self {
            queue,
            conn,
            device,
            pointer,
            surface,
            xdg,
            toplevel,
            menus: Vec::new(),
            state,
        }
    }

    pub fn settle(&mut self, pump: &mut dyn FnMut()) {
        settle(&self.conn, &mut self.queue, &mut self.state, pump);
    }

    pub fn copy(&mut self, text: &str) {
        let qh = self.queue.handle();
        self.state.copied = text.as_bytes().to_vec();
        let manager = self.state.data_manager.as_ref().expect("data manager");
        let source = manager.create_data_source(&qh, ());
        source.offer(TEXT.to_string());
        self.device
            .set_selection(Some(&source), self.state.enter_serial);
    }

    pub fn is_offered_title_bars(&self) -> bool {
        self.state.decorations.is_some() || self.state.kde_decorations.is_some()
    }

    /// Lets the desktop draw the title bar, until the client asks for something else.
    pub fn decorate(&self) -> zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1 {
        let manager = self.state.decorations.as_ref().expect("xdg-decoration");
        manager.get_toplevel_decoration(&self.toplevel, &self.queue.handle(), ())
    }

    /// The same with the protocol of KDE, which has no answer before the client asks.
    pub fn decorate_like_kde(&self) -> org_kde_kwin_server_decoration::OrgKdeKwinServerDecoration {
        let manager = self
            .state
            .kde_decorations
            .as_ref()
            .expect("KDE decorations");
        manager.create(&self.surface, &self.queue.handle(), ())
    }

    pub fn has_offer(&self) -> bool {
        self.state.offer.is_some()
    }

    /// Asks the current offer for its text. Read the result after both clients settle.
    pub fn request_paste(&self) -> UnixStream {
        let (reader, writer) = UnixStream::pair().expect("socket pair");
        let offer = self.state.offer.as_ref().expect("a clipboard offer");
        offer.receive(TEXT.to_string(), writer.as_fd());
        self.conn.flush().expect("flush");
        reader
    }

    /// Opens a menu and returns its index in `menus`.
    pub fn open_menu(&mut self, parent: Parent, spec: MenuSpec) -> usize {
        let qh = self.queue.handle();
        let compositor = self.state.compositor.as_ref().expect("wl_compositor");
        let surface = compositor.create_surface(&qh, ());
        let wm_base = self.state.wm_base.as_ref().expect("xdg_wm_base");
        let xdg = wm_base.get_xdg_surface(&surface, &qh, ());
        let parent = match parent {
            Parent::Window => &self.xdg,
            Parent::Menu(index) => &self.menus[index].xdg,
        };
        let index = self.menus.len();
        let popup = xdg.get_popup(Some(parent), &self.positioner(spec), &qh, index);
        if spec.grab {
            let seat = self.state.seat.as_ref().expect("wl_seat");
            popup.grab(seat, self.state.enter_serial);
        }
        surface.commit();
        self.menus.push(Menu {
            surface,
            xdg,
            popup,
        });
        index
    }

    pub fn reposition_menu(&self, menu: usize, spec: MenuSpec) {
        const TOKEN: u32 = 7;
        let positioner = self.positioner(spec);
        self.menus[menu].popup.reposition(&positioner, TOKEN);
    }

    pub fn commit_menu(&self, menu: usize) {
        self.menus[menu].surface.commit();
    }

    pub fn close_menu(&self, menu: usize) {
        self.menus[menu].popup.destroy();
        self.menus[menu].xdg.destroy();
        self.menus[menu].surface.destroy();
    }

    pub fn menu_surface_id(&self, menu: usize) -> ObjectId {
        self.menus[menu].surface.id()
    }

    pub fn window_surface_id(&self) -> ObjectId {
        self.surface.id()
    }

    /// Places the top-left corner of a menu at `spec`, sliding it if it does not fit.
    fn positioner(&self, spec: MenuSpec) -> xdg_positioner::XdgPositioner {
        use xdg_positioner::{Anchor, ConstraintAdjustment, Gravity};
        let wm_base = self.state.wm_base.as_ref().expect("xdg_wm_base");
        let positioner = wm_base.create_positioner(&self.queue.handle(), ());
        positioner.set_size(spec.width, spec.height);
        positioner.set_anchor_rect(spec.x, spec.y, 1, 1);
        positioner.set_anchor(Anchor::TopLeft);
        positioner.set_gravity(Gravity::BottomRight);
        positioner
            .set_constraint_adjustment(ConstraintAdjustment::SlideX | ConstraintAdjustment::SlideY);
        positioner
    }

    /// Uses a one-colour image as the cursor over the client's windows.
    pub fn set_cursor_image(&mut self, size: (i32, i32), xrgb: u32, hotspot: (i32, i32)) {
        let qh = self.queue.handle();
        let compositor = self.state.compositor.as_ref().expect("wl_compositor");
        let surface = compositor.create_surface(&qh, ());
        self.draw_on(&surface, size.0, size.1, xrgb);
        let serial = self.state.pointer_serial;
        self.pointer
            .set_cursor(serial, Some(&surface), hotspot.0, hotspot.1);
    }

    pub fn hide_cursor(&self) {
        self.pointer
            .set_cursor(self.state.pointer_serial, None, 0, 0);
    }

    pub fn set_cursor_shape(&self, shape: wp_cursor_shape_device_v1::Shape) {
        let shapes = self.state.cursor_shapes.as_ref().expect("cursor shapes");
        let device = shapes.get_pointer(&self.pointer, &self.queue.handle(), ());
        device.set_shape(self.state.pointer_serial, shape);
    }

    /// Creates an independently updating subsurface of the window at `x`, `y`.
    pub fn add_subsurface(
        &mut self,
        x: i32,
        y: i32,
    ) -> (wl_surface::WlSurface, wl_subsurface::WlSubsurface) {
        let qh = self.queue.handle();
        let compositor = self.state.compositor.as_ref().expect("wl_compositor");
        let surface = compositor.create_surface(&qh, ());
        let subcompositor = self.state.subcompositor.as_ref().expect("wl_subcompositor");
        let subsurface = subcompositor.get_subsurface(&surface, &self.surface, &qh, ());
        subsurface.set_position(x, y);
        subsurface.set_desync();
        self.surface.commit();
        (surface, subsurface)
    }

    /// Fills the window with one colour and asks for a frame callback.
    pub fn draw(&mut self, width: i32, height: i32, xrgb: u32) {
        self.draw_on(&self.surface.clone(), width, height, xrgb);
    }

    /// Asks to move the window, as a reaction to the last press that this client saw.
    pub fn request_move(&self) {
        let seat = self.state.seat.as_ref().expect("wl_seat");
        self.toplevel._move(seat, self.state.press_serial);
    }

    /// Pretends that this client saw the last press of another one.
    pub fn guess_press_serial_of(&mut self, other: &Self) {
        self.state.press_serial = other.state.press_serial;
    }

    pub fn request_resize(&self, edge: xdg_toplevel::ResizeEdge) {
        let seat = self.state.seat.as_ref().expect("wl_seat");
        self.toplevel.resize(seat, self.state.press_serial, edge);
    }

    /// Declares which part of the surface is the window. The rest is its shadow.
    pub fn set_window_geometry(&self, [x, y, width, height]: [i32; 4]) {
        self.xdg.set_window_geometry(x, y, width, height);
        self.surface.commit();
    }

    /// Commits the window again without changing anything.
    pub fn commit_unchanged(&mut self) {
        self.surface.commit();
    }

    /// Attaches a solid `width` x `height` buffer to `surface` and asks for a frame callback.
    pub fn draw_on(&mut self, surface: &wl_surface::WlSurface, width: i32, height: i32, xrgb: u32) {
        let qh = self.queue.handle();
        let len = width * height * 4;
        let path = std::env::temp_dir().join(format!(
            "spheradian-test-shm-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("shm file");
        std::fs::remove_file(&path).expect("unlink shm file");
        file.write_all(&xrgb.to_ne_bytes().repeat((width * height) as usize))
            .expect("fill shm file");
        let shm = self.state.shm.as_ref().expect("wl_shm");
        let pool = shm.create_pool(file.as_fd(), len, &qh, ());
        let buffer = pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Xrgb8888,
            &qh,
            (),
        );
        surface.attach(Some(&buffer), 0, 0);
        surface.damage_buffer(0, 0, width, height);
        surface.frame(&qh, ());
        surface.commit();
    }
}

pub fn read_all(mut reader: UnixStream) -> String {
    reader
        .set_read_timeout(Some(std::time::Duration::from_secs(5)))
        .expect("read timeout");
    let mut text = String::new();
    reader.read_to_string(&mut text).expect("clipboard text");
    text
}

/// Exchanges messages with the server until both sides are quiet.
fn settle(
    conn: &Connection,
    queue: &mut EventQueue<State>,
    state: &mut State,
    pump: &mut dyn FnMut(),
) {
    for _ in 0..4 {
        conn.flush().expect("flush");
        pump();
        if let Some(guard) = queue.prepare_read() {
            // `WouldBlock` only means that the server had nothing to say.
            let _ = guard.read();
        }
        queue.dispatch_pending(state).expect("dispatch");
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name, interface, ..
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_compositor" => state.compositor = Some(registry.bind(name, 4, qh, ())),
            "wl_subcompositor" => state.subcompositor = Some(registry.bind(name, 1, qh, ())),
            "wp_cursor_shape_manager_v1" => {
                state.cursor_shapes = Some(registry.bind(name, 1, qh, ()));
            }
            "zxdg_decoration_manager_v1" => {
                state.decorations = Some(registry.bind(name, 1, qh, ()));
            }
            "org_kde_kwin_server_decoration_manager" => {
                state.kde_decorations = Some(registry.bind(name, 1, qh, ()));
            }
            "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
            "xdg_wm_base" => state.wm_base = Some(registry.bind(name, 5, qh, ())),
            "wl_seat" => state.seat = Some(registry.bind(name, 5, qh, ())),
            "wl_data_device_manager" => {
                state.data_manager = Some(registry.bind(name, 3, qh, ()));
            }
            _ => {}
        }
    }
}

impl Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1,
        event: zxdg_toplevel_decoration_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zxdg_toplevel_decoration_v1::Event::Configure { mode } = event {
            state.decoration_modes.push(mode);
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Enter {
                serial, surface, ..
            } => {
                state.enter_serial = serial;
                state.keyboard_on = Some(surface.id());
            }
            wl_keyboard::Event::Leave { .. } => state.keyboard_on = None,
            wl_keyboard::Event::Key {
                key,
                state: key_state,
                ..
            } => {
                let pressed = key_state == WEnum::Value(wl_keyboard::KeyState::Pressed);
                state.keys.push((key, pressed));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Button {
                serial,
                time,
                button,
                state: button_state,
                ..
            } => {
                let pressed = button_state == WEnum::Value(wl_pointer::ButtonState::Pressed);
                if pressed {
                    state.press_serial = serial;
                }
                state.button_times.push(time);
                state.buttons.push((button, pressed));
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(axis),
                value,
                ..
            } => state.scrolls.push(ScrollEvent::Distance(axis, value)),
            wl_pointer::Event::AxisDiscrete {
                axis: WEnum::Value(axis),
                discrete,
            } => state.scrolls.push(ScrollEvent::Steps(axis, discrete)),
            wl_pointer::Event::AxisStop {
                axis: WEnum::Value(axis),
                ..
            } => state.scrolls.push(ScrollEvent::Stop(axis)),
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                state.pointer_serial = serial;
                state.pointer_at = Some((surface.id(), surface_x, surface_y));
            }
            wl_pointer::Event::Leave { .. } => state.pointer_at = None,
            _ => {}
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        _: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
        }
    }
}

impl Dispatch<xdg_popup::XdgPopup, usize> for State {
    fn event(
        state: &mut Self,
        _: &xdg_popup::XdgPopup,
        event: xdg_popup::Event,
        menu: &usize,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_popup::Event::Configure {
                x,
                y,
                width,
                height,
            } => state.menu_configures.push((*menu, [x, y, width, height])),
            xdg_popup::Event::Repositioned { token } => state.menu_repositions.push((*menu, token)),
            xdg_popup::Event::PopupDone => state.menus_dismissed.push(*menu),
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.frames_done += 1;
        }
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_device::Event::Selection { id } = event {
            state.offer = id;
            state.selection_events += 1;
        }
    }

    event_created_child!(State, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, ()),
    ]);
}

impl Dispatch<wl_data_source::WlDataSource, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_data_source::WlDataSource,
        event: wl_data_source::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_source::Event::Send { fd, .. } = event {
            std::fs::File::from(fd)
                .write_all(&state.copied)
                .expect("send clipboard text");
        }
    }
}

delegate_noop!(State: wl_compositor::WlCompositor);
delegate_noop!(State: zxdg_decoration_manager_v1::ZxdgDecorationManagerV1);
delegate_noop!(State: ignore KdeDecorationManager);
delegate_noop!(State: ignore org_kde_kwin_server_decoration::OrgKdeKwinServerDecoration);
delegate_noop!(State: wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(State: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(State: wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(State: wl_subcompositor::WlSubcompositor);
delegate_noop!(State: wl_subsurface::WlSubsurface);
delegate_noop!(State: wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
delegate_noop!(State: ignore wl_data_offer::WlDataOffer);
delegate_noop!(State: ignore xdg_wm_base::XdgWmBase);
delegate_noop!(State: xdg_positioner::XdgPositioner);

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for State {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => state.window_configures.push(WindowConfigure {
                size: (width, height),
                states: decode(&states),
            }),
            xdg_toplevel::Event::WmCapabilities { capabilities } => {
                state.capabilities = decode(&capabilities);
            }
            xdg_toplevel::Event::Close => state.close_requests += 1,
            _ => {}
        }
    }
}

/// Reads a protocol array of enum values.
fn decode<T: TryFrom<u32>>(array: &[u8]) -> Vec<T> {
    let (values, _) = array.as_chunks::<4>();
    let values = values.iter().map(|bytes| u32::from_ne_bytes(*bytes));
    values.filter_map(|value| T::try_from(value).ok()).collect()
}
