pub mod cursor;
pub mod elements;
pub mod image;
pub mod pointer;
mod popups;
mod scene;
pub mod title_bars;
pub mod windows;

use cursor::{ClientCursor, CursorState};
use popups::{crop, Popups};
use scene::LayerKey;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::delegate_compositor;
use smithay::delegate_cursor_shape;
use smithay::delegate_data_device;
use smithay::delegate_output;
use smithay::delegate_seat;
use smithay::delegate_shm;
use smithay::delegate_xdg_shell;
use smithay::desktop::{utils::under_from_surface_tree, WindowSurfaceType};
use smithay::input::keyboard::{
    FilterResult, KeyboardHandle, Keycode, Keysym, KeysymHandle, ModifiersState, XkbConfig,
};
use smithay::input::pointer::{CursorImageStatus, PointerHandle};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::output::{Mode as OutputMode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Display, DisplayHandle, ListeningSocket, Resource};
use smithay::utils::{Logical, Point, Serial, Size, Transform, SERIAL_COUNTER};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    with_states, with_surface_tree_downward, CompositorClientState, CompositorHandler,
    CompositorState, SurfaceAttributes, TraversalAction,
};
use smithay::wayland::cursor_shape::CursorShapeManagerState;
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::selection::data_device::{
    clear_data_device_selection, set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler,
    DataDeviceState, ServerDndGrabHandler,
};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::shell::kde::decoration::KdeDecorationState;
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    XdgToplevelSurfaceData,
};
use smithay::wayland::shm::{ShmHandler, ShmState};
use smithay::wayland::tablet_manager::TabletSeatHandler;
use spheradian_core::desktop::Edges;
use spheradian_core::title::safe_title;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use title_bars::TitleBars;
use winit::keyboard::KeyCode;

/// Shortest interval between two rounds of `wl_surface.frame` callbacks (about 60 Hz).
const FRAME_CALLBACK_INTERVAL: Duration = Duration::from_millis(16);

#[derive(Debug)]
pub enum WaylandWindowEvent {
    Created {
        id: u64,
        title: String,
    },
    Committed {
        id: u64,
        title: String,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    Destroyed {
        id: u64,
    },
    /// A window was maximized or restored, so the windows need new places and sizes.
    Rearranged,
    /// A client wants its window to follow the pointer until the button is released.
    DragRequested {
        id: u64,
        edges: Edges,
    },
}

#[derive(Default)]
struct ClientState {
    compositor: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

/// What an image shows: the title, the size if it was cropped, and the surfaces.
type Delivered = (String, Option<Size<i32, Logical>>, Vec<LayerKey>);

struct ManagedToplevel {
    id: u64,
    surface: ToplevelSurface,
    maximized: bool,
    /// The image last sent to the renderer.
    delivered: Option<Delivered>,
}

pub struct WaylandState {
    compositor_state: CompositorState,
    shm_state: ShmState,
    xdg_shell_state: XdgShellState,
    kde_decoration_state: KdeDecorationState,
    seat_state: SeatState<Self>,
    data_device_state: DataDeviceState,
    display_handle: DisplayHandle,
    #[allow(dead_code)]
    output_state: OutputManagerState,
    seat: Seat<Self>,
    pointer: PointerHandle<Self>,
    keyboard: Option<KeyboardHandle<Self>>,
    pixman: Option<PixmanRenderer>,
    next_id: u64,
    toplevels: Vec<ManagedToplevel>,
    popups: Popups,
    cursor: CursorState,
    /// The window with keyboard focus. One of its popups may hold the keyboard instead.
    focused_window: Option<u64>,
    pending_events: Vec<WaylandWindowEvent>,
}

impl WaylandState {
    fn new(display: &mut Display<Self>, title_bars: TitleBars) -> Self {
        let dh = display.handle();
        let compositor_state = CompositorState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let xdg_shell_state =
            XdgShellState::new_with_capabilities::<Self>(&dh, windows::CAPABILITIES);
        let kde_decoration_state = title_bars::offer(&dh, title_bars);
        let mut seat_state = SeatState::new();
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let output_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);

        // The global lives as long as the display. Nothing has to be asked of its state.
        CursorShapeManagerState::new::<Self>(&dh);

        let output = Output::new(
            "spheradian-1".to_string(),
            PhysicalProperties {
                size: Size::from((520, 320)),
                subpixel: Subpixel::Unknown,
                make: "Spheradian".to_string(),
                model: "Sphere-1".to_string(),
            },
        );
        let mode = OutputMode {
            size: Size::from((1280, 800)),
            refresh: 60_000,
        };
        output.change_current_state(
            Some(mode),
            Some(Transform::Normal),
            None,
            Some((0, 0).into()),
        );
        output.set_preferred(mode);
        let _output_global = output.create_global::<Self>(&dh);

        let mut seat = seat_state.new_wl_seat(&dh, "seat0");
        let pointer = seat.add_pointer();
        let keyboard = match seat.add_keyboard(XkbConfig::default(), 250, 35) {
            Ok(kb) => Some(kb),
            Err(err) => {
                log::warn!("Wayland keyboard init failed ({err}); keyboard forwarding disabled");
                None
            }
        };
        let pixman = match PixmanRenderer::new() {
            Ok(r) => Some(r),
            Err(err) => {
                log::warn!("Pixman SHM renderer init failed: {err}");
                None
            }
        };

        Self {
            compositor_state,
            shm_state,
            xdg_shell_state,
            kde_decoration_state,
            seat_state,
            data_device_state,
            display_handle: dh,
            output_state,
            seat,
            pointer,
            keyboard,
            pixman,
            next_id: 1,
            toplevels: Vec::new(),
            popups: Popups::default(),
            cursor: CursorState::default(),
            focused_window: None,
            pending_events: Vec::new(),
        }
    }

    fn surface_by_id(&self, id: u64) -> Option<WlSurface> {
        self.toplevels
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.surface.wl_surface().clone())
    }

    /// The topmost surface at a point of a window, and where that surface starts.
    fn surface_under(
        &self,
        window: &WlSurface,
        point: Point<f64, Logical>,
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let popups = self.popups.of_window(window).into_iter().rev();
        popups
            .chain([(window.clone(), Point::default())])
            .find_map(|(surface, origin)| {
                under_from_surface_tree(&surface, point, origin, WindowSurfaceType::ALL)
            })
            .map(|(surface, origin)| (surface, origin.to_f64()))
    }

    /// Gives the keyboard to the focused window, or to the popup in charge of it.
    fn update_keyboard_focus(&mut self) {
        let window = self.focused_window.and_then(|id| self.surface_by_id(id));
        let target = window.map(|window| self.popups.keyboard_holder(&window).unwrap_or(window));
        if let Some(keyboard) = self.keyboard.clone() {
            keyboard.set_focus(self, target, SERIAL_COUNTER.next_serial());
        }
    }

    /// Reads the cursor that the client below the pointer asks for.
    fn update_cursor(&mut self) {
        if let Some(renderer) = self.pixman.as_mut() {
            self.cursor.update(renderer);
        }
    }

    /// Queues a new image for every window whose surfaces or title changed.
    fn deliver_changed_windows(&mut self) {
        self.update_cursor();
        let Some(renderer) = self.pixman.as_mut() else {
            return;
        };
        for toplevel in &mut self.toplevels {
            let root = toplevel.surface.wl_surface();
            // Leaves out the shadow around the window, which would push it away from the frame.
            let crop = crop(root);
            let shown_from = crop.unwrap_or_default().loc;
            let mut layers = scene::surface_layers(root, Point::default() - shown_from);
            for (popup, origin) in self.popups.of_window(root) {
                layers.extend(scene::surface_layers(&popup, origin - shown_from));
            }
            let current = (
                toplevel_title(root),
                crop.map(|crop| crop.size),
                layers.iter().map(|layer| layer.key.clone()).collect(),
            );
            if toplevel.delivered.as_ref() == Some(&current) {
                continue;
            }
            if let Some(image) = scene::flatten(renderer, root, current.1, &layers) {
                self.pending_events.push(WaylandWindowEvent::Committed {
                    id: toplevel.id,
                    title: current.0.clone(),
                    width: image.width,
                    height: image.height,
                    rgba: image.rgba,
                });
            }
            toplevel.delivered = Some(current);
        }
    }

    /// Tells every client surface that a new frame may be drawn. Clients such as terminals
    /// and toolkits stop painting until this arrives.
    fn send_frame_callbacks(&self, time_ms: u32) {
        for toplevel in &self.toplevels {
            let window = toplevel.surface.wl_surface();
            answer_frame_callbacks(window, time_ms);
            for (popup, _) in self.popups.of_window(window) {
                answer_frame_callbacks(&popup, time_ms);
            }
        }
        if let Some(surface) = self.cursor.surface() {
            answer_frame_callbacks(surface, time_ms);
        }
    }
}

fn answer_frame_callbacks(root: &WlSurface, time_ms: u32) {
    with_surface_tree_downward(
        root,
        (),
        |_, _, &()| TraversalAction::DoChildren(()),
        |_, states, &()| {
            let mut attrs = states.cached_state.get::<SurfaceAttributes>();
            for callback in attrs.current().frame_callbacks.drain(..) {
                callback.done(time_ms);
            }
        },
        |_, _, &()| true,
    );
}

/// The title a client chose, made safe to show next to the badge of its trust domain.
fn toplevel_title(surface: &WlSurface) -> String {
    with_states(surface, |states| {
        let data = states.data_map.get::<XdgToplevelSurfaceData>()?;
        data.lock().ok()?.title.as_deref().map(safe_title)
    })
    .filter(|title| !title.is_empty())
    .unwrap_or_else(|| String::from("Wayland Window"))
}

impl BufferHandler for WaylandState {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

impl CompositorHandler for WaylandState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(
        &self,
        client: &'a smithay::reexports::wayland_server::Client,
    ) -> &'a CompositorClientState {
        static FALLBACK: OnceLock<CompositorClientState> = OnceLock::new();
        match client.get_data::<ClientState>() {
            Some(data) => &data.compositor,
            None => FALLBACK.get_or_init(CompositorClientState::default),
        }
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.popups.configure_new(surface);
    }
}

impl ShmHandler for WaylandState {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl XdgShellHandler for WaylandState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        windows::configure_new(&surface);
        let title = format!("Wayland App {id}");
        self.toplevels.push(ManagedToplevel {
            id,
            surface,
            maximized: false,
            delivered: None,
        });
        self.pending_events
            .push(WaylandWindowEvent::Created { id, title });
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        self.set_maximized(&surface, true);
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        self.set_maximized(&surface, false);
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: WlSeat, serial: Serial) {
        self.request_drag(&surface, serial, Edges::default());
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: WlSeat,
        serial: Serial,
        edge: xdg_toplevel::ResizeEdge,
    ) {
        let edges = windows::edges(edge);
        if !edges.is_none() {
            self.request_drag(&surface, serial, edges);
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, positioner: PositionerState) {
        let windows: Vec<_> = self
            .toplevels
            .iter()
            .map(|t| t.surface.wl_surface().clone())
            .collect();
        self.popups.open(surface, positioner, &windows);
    }

    /// Lets a menu take the keyboard, but only from the focused window it belongs to.
    fn grab(&mut self, surface: PopupSurface, _seat: WlSeat, _serial: Serial) {
        let focused = self.focused_window.and_then(|id| self.surface_by_id(id));
        if focused.is_some() && self.popups.window_of(surface.wl_surface()) == focused {
            self.popups.grab_keyboard(surface.wl_surface());
            self.update_keyboard_focus();
        } else {
            self.popups.dismiss(&surface);
        }
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        self.popups.place(&surface, positioner);
        surface.send_repositioned(token);
    }

    fn popup_destroyed(&mut self, surface: PopupSurface) {
        self.popups.remove(surface.wl_surface());
        self.update_keyboard_focus();
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if let Some(pos) = self
            .toplevels
            .iter()
            .position(|t| t.surface.wl_surface() == surface.wl_surface())
        {
            let removed = self.toplevels.remove(pos);
            self.popups.remove_window(surface.wl_surface());
            self.pending_events
                .push(WaylandWindowEvent::Destroyed { id: removed.id });
        }
    }
}

impl SeatHandler for WaylandState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&Self::KeyboardFocus>) {}
    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        self.cursor.request(image);
    }
}

// Cursor shapes also exist for tablet tools, which the server does not offer.
impl TabletSeatHandler for WaylandState {}

impl OutputHandler for WaylandState {}

// Copy and paste between clients. Every client is currently in the same trust domain
// (`UntrustedNet`), so they share one selection. Per-domain selections need per-domain
// Wayland connections first.
impl SelectionHandler for WaylandState {
    type SelectionUserData = ();
}

impl DataDeviceHandler for WaylandState {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}

impl ClientDndGrabHandler for WaylandState {}
impl ServerDndGrabHandler for WaylandState {}

delegate_compositor!(WaylandState);
delegate_shm!(WaylandState);
delegate_xdg_shell!(WaylandState);
delegate_seat!(WaylandState);
delegate_data_device!(WaylandState);
delegate_output!(WaylandState);
delegate_cursor_shape!(WaylandState);

pub struct WaylandServer {
    display: Display<WaylandState>,
    socket: ListeningSocket,
    socket_name: String,
    state: WaylandState,
    started: Instant,
    held_buttons: Vec<u32>,
    last_frame_callbacks: Option<Instant>,
}

impl WaylandServer {
    pub fn start(title_bars: TitleBars) -> Result<Self, String> {
        let socket = ListeningSocket::bind_auto("wayland", 1..32)
            .map_err(|e| format!("failed to bind Wayland socket: {e}"))?;
        let socket_name = socket
            .socket_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| "invalid Wayland socket name".to_string())?
            .to_string();
        Self::with_socket(socket, socket_name, title_bars)
    }

    fn with_socket(
        socket: ListeningSocket,
        socket_name: String,
        title_bars: TitleBars,
    ) -> Result<Self, String> {
        let mut display = Display::<WaylandState>::new()
            .map_err(|e| format!("failed to create Wayland display: {e}"))?;
        let state = WaylandState::new(&mut display, title_bars);
        log::info!("Spheradian Wayland compositor listening on {socket_name}");
        Ok(Self {
            display,
            socket,
            socket_name,
            state,
            started: Instant::now(),
            held_buttons: Vec::new(),
            last_frame_callbacks: None,
        })
    }

    pub fn socket_name(&self) -> &str {
        &self.socket_name
    }

    /// Starts a program that connects to this server.
    pub fn spawn(&self, command: &str) {
        let program = std::process::Command::new(command)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .spawn();
        if let Err(err) = program {
            log::warn!("Failed to launch '{command}': {err}");
        }
    }

    /// Starts a program with its arguments. It sees only this compositor, not the display that
    /// the compositor itself may run on.
    pub fn start_application(&self, command: &[String]) {
        let Some((program, arguments)) = command.split_first() else {
            return;
        };
        let started = std::process::Command::new(program)
            .args(arguments)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .env_remove("DISPLAY")
            .stdin(std::process::Stdio::null())
            .spawn();
        match started {
            // Somebody has to wait for its end, or the system keeps an entry for it.
            Ok(mut child) => drop(std::thread::spawn(move || child.wait())),
            Err(err) => log::warn!("Failed to start '{program}': {err}"),
        }
    }

    /// Becomes readable when [`Self::dispatch`] has something to do.
    pub fn wake_sources(&self) -> io::Result<[OwnedFd; 2]> {
        Ok([
            self.socket.as_fd().try_clone_to_owned()?,
            self.display.as_fd().try_clone_to_owned()?,
        ])
    }

    /// Accepts new clients and handles what all of them sent.
    pub fn dispatch(&mut self) -> Vec<WaylandWindowEvent> {
        self.handle_clients();
        self.state.update_cursor();
        self.flush();
        std::mem::take(&mut self.state.pending_events)
    }

    /// Lets the clients draw again, after their last pictures were shown.
    pub fn frame_shown(&mut self) {
        self.state.send_frame_callbacks(self.now_ms());
        self.flush();
    }

    pub fn poll_events(&mut self) -> Vec<WaylandWindowEvent> {
        self.handle_clients();
        self.state.deliver_changed_windows();
        let frame_due = self
            .last_frame_callbacks
            .is_none_or(|last| last.elapsed() >= FRAME_CALLBACK_INTERVAL);
        if frame_due {
            self.last_frame_callbacks = Some(Instant::now());
            self.state.send_frame_callbacks(self.now_ms());
        }
        self.flush();
        std::mem::take(&mut self.state.pending_events)
    }

    fn handle_clients(&mut self) {
        while let Ok(Some(stream)) = self.socket.accept() {
            if let Err(err) = self
                .display
                .handle()
                .insert_client(stream, Arc::new(ClientState::default()))
            {
                log::warn!("Failed to insert Wayland client: {err}");
            }
        }
        if let Err(err) = self.display.dispatch_clients(&mut self.state) {
            log::warn!("Wayland dispatch error: {err}");
        }
    }

    pub fn flush(&mut self) {
        if let Err(err) = self.display.flush_clients() {
            log::warn!("Wayland flush error: {err}");
        }
    }

    /// Milliseconds since the server started, wrapping as the Wayland protocol allows.
    /// Clients compare these timestamps to detect double clicks.
    fn now_ms(&self) -> u32 {
        (self.started.elapsed().as_millis() & u128::from(u32::MAX)) as u32
    }

    /// The cursor to show while the pointer is over a client window.
    pub fn cursor(&self) -> &ClientCursor {
        self.state.cursor.current()
    }

    pub fn focus_window(&mut self, id: Option<u64>) {
        let surface = id.and_then(|wid| self.state.surface_by_id(wid));
        self.state.focused_window = id;
        self.state.popups.dismiss_grabs(surface.as_ref());
        self.state.update_keyboard_focus();
        // Only the client with keyboard focus may see or set the clipboard. This is done here
        // because Smithay does not report the loss of focus to `SeatHandler::focus_changed`.
        let dh = self.state.display_handle.clone();
        let client = surface.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(&dh, &self.state.seat, client);
    }

    /// Drops the current clipboard selection, so no client can paste it any more.
    pub fn clear_clipboard(&mut self) {
        let dh = self.state.display_handle.clone();
        clear_data_device_selection(&dh, &self.state.seat);
    }

    pub fn send_key(&mut self, code: KeyCode, pressed: bool) {
        if let Some(evdev) = winit_keycode_to_evdev(code) {
            self.send_evdev_key(evdev, pressed);
        }
    }

    /// Lets go of all keys, so none stays pressed when the host stops sending keys.
    pub fn release_keys(&mut self) {
        let keyboard = self.state.keyboard.as_ref();
        let pressed = keyboard.map(KeyboardHandle::pressed_keys);
        for key in pressed.unwrap_or_default() {
            self.send_evdev_key(key.raw().saturating_sub(8), false);
        }
        self.flush();
    }

    /// Sends a key by its code in `<linux/input-event-codes.h>`.
    pub fn send_evdev_key(&mut self, evdev: u32, pressed: bool) {
        self.key(evdev, pressed, |_, _| FilterResult::<()>::Forward);
    }

    /// Takes note of a key that no client gets. Returns its symbol, and the character that it
    /// writes. With `Ctrl` or `Alt` it writes none.
    pub fn keep_key(&mut self, evdev: u32, pressed: bool) -> Option<(Keysym, Option<char>)> {
        self.key(evdev, pressed, |modifiers, key| {
            let symbol = key.modified_sym();
            let writes = !(modifiers.ctrl || modifiers.alt || modifiers.logo);
            let character = symbol.key_char().filter(|_| writes);
            FilterResult::Intercept((symbol, character))
        })
    }

    fn key<T>(
        &mut self,
        evdev: u32,
        pressed: bool,
        filter: impl FnOnce(&ModifiersState, KeysymHandle<'_>) -> FilterResult<T>,
    ) -> Option<T> {
        let kb = self.state.keyboard.clone()?;
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let key_state = if pressed {
            smithay::backend::input::KeyState::Pressed
        } else {
            smithay::backend::input::KeyState::Released
        };
        // XKB keycodes in Linux/Wayland are evdev scancode + 8.
        let xkb_keycode = Keycode::new(evdev + 8);
        kb.input(
            &mut self.state,
            xkb_keycode,
            key_state,
            serial,
            time,
            |_, modifiers, key| filter(modifiers, key),
        )
    }
}

/// Maps `winit::keyboard::KeyCode` to Linux evdev scancodes (`<linux/input-event-codes.h>`).
pub fn winit_keycode_to_evdev(code: KeyCode) -> Option<u32> {
    match code {
        KeyCode::Escape => Some(1),
        KeyCode::Digit1 => Some(2),
        KeyCode::Digit2 => Some(3),
        KeyCode::Digit3 => Some(4),
        KeyCode::Digit4 => Some(5),
        KeyCode::Digit5 => Some(6),
        KeyCode::Digit6 => Some(7),
        KeyCode::Digit7 => Some(8),
        KeyCode::Digit8 => Some(9),
        KeyCode::Digit9 => Some(10),
        KeyCode::Digit0 => Some(11),
        KeyCode::Minus => Some(12),
        KeyCode::Equal => Some(13),
        KeyCode::Backspace => Some(14),
        KeyCode::Tab => Some(15),
        KeyCode::KeyQ => Some(16),
        KeyCode::KeyW => Some(17),
        KeyCode::KeyE => Some(18),
        KeyCode::KeyR => Some(19),
        KeyCode::KeyT => Some(20),
        KeyCode::KeyY => Some(21),
        KeyCode::KeyU => Some(22),
        KeyCode::KeyI => Some(23),
        KeyCode::KeyO => Some(24),
        KeyCode::KeyP => Some(25),
        KeyCode::BracketLeft => Some(26),
        KeyCode::BracketRight => Some(27),
        KeyCode::Enter => Some(28),
        KeyCode::ControlLeft => Some(29),
        KeyCode::KeyA => Some(30),
        KeyCode::KeyS => Some(31),
        KeyCode::KeyD => Some(32),
        KeyCode::KeyF => Some(33),
        KeyCode::KeyG => Some(34),
        KeyCode::KeyH => Some(35),
        KeyCode::KeyJ => Some(36),
        KeyCode::KeyK => Some(37),
        KeyCode::KeyL => Some(38),
        KeyCode::Semicolon => Some(39),
        KeyCode::Quote => Some(40),
        KeyCode::Backquote => Some(41),
        KeyCode::ShiftLeft => Some(42),
        KeyCode::Backslash => Some(43),
        KeyCode::KeyZ => Some(44),
        KeyCode::KeyX => Some(45),
        KeyCode::KeyC => Some(46),
        KeyCode::KeyV => Some(47),
        KeyCode::KeyB => Some(48),
        KeyCode::KeyN => Some(49),
        KeyCode::KeyM => Some(50),
        KeyCode::Comma => Some(51),
        KeyCode::Period => Some(52),
        KeyCode::Slash => Some(53),
        KeyCode::ShiftRight => Some(54),
        KeyCode::AltLeft => Some(56),
        KeyCode::Space => Some(57),
        KeyCode::CapsLock => Some(58),
        KeyCode::F1 => Some(59),
        KeyCode::F2 => Some(60),
        KeyCode::F3 => Some(61),
        KeyCode::F4 => Some(62),
        KeyCode::F5 => Some(63),
        KeyCode::F6 => Some(64),
        KeyCode::F7 => Some(65),
        KeyCode::F8 => Some(66),
        KeyCode::F9 => Some(67),
        KeyCode::F10 => Some(68),
        KeyCode::ControlRight => Some(97),
        KeyCode::AltRight => Some(100),
        KeyCode::Home => Some(102),
        KeyCode::ArrowUp => Some(103),
        KeyCode::PageUp => Some(104),
        KeyCode::ArrowLeft => Some(105),
        KeyCode::ArrowRight => Some(106),
        KeyCode::End => Some(107),
        KeyCode::ArrowDown => Some(108),
        KeyCode::PageDown => Some(109),
        KeyCode::Insert => Some(110),
        KeyCode::Delete => Some(111),
        KeyCode::SuperLeft => Some(125),
        KeyCode::SuperRight => Some(126),
        _ => None,
    }
}

#[cfg(test)]
mod client_tests;
#[cfg(test)]
mod cursor_tests;
#[cfg(test)]
mod drag_tests;
#[cfg(test)]
mod pointer_tests;
#[cfg(test)]
mod popup_tests;
#[cfg(test)]
mod real_app_tests;
#[cfg(test)]
mod test_client;
#[cfg(test)]
mod title_bar_tests;
#[cfg(test)]
mod window_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keycode_mapping_covers_ascii_and_control_keys() {
        assert_eq!(winit_keycode_to_evdev(KeyCode::Escape), Some(1));
        assert_eq!(winit_keycode_to_evdev(KeyCode::Enter), Some(28));
        assert_eq!(winit_keycode_to_evdev(KeyCode::KeyA), Some(30));
        assert_eq!(winit_keycode_to_evdev(KeyCode::Space), Some(57));
    }

    #[test]
    fn wayland_server_starts_and_polls_without_panicking() {
        if let Ok(mut server) = WaylandServer::start(TitleBars::Clients) {
            assert!(server.socket_name().starts_with("wayland-"));
            assert!(server.poll_events().is_empty());
        }
    }
}
