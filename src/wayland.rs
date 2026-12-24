use crate::security::validate_surface_buffer;
use smithay::backend::allocator::Fourcc as DrmFourcc;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::utils::{on_commit_buffer_handler, with_renderer_surface_state};
use smithay::backend::renderer::{ExportMem, ImportMemWl, Texture};
use smithay::delegate_compositor;
use smithay::delegate_data_device;
use smithay::delegate_output;
use smithay::delegate_seat;
use smithay::delegate_shm;
use smithay::delegate_xdg_shell;
use smithay::input::keyboard::{FilterResult, KeyboardHandle, Keycode, XkbConfig};
use smithay::input::pointer::{ButtonEvent, MotionEvent, PointerHandle};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::output::{Mode as OutputMode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::reexports::wayland_server::backend::{ClientData, ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Display, DisplayHandle, ListeningSocket, Resource};
use smithay::utils::{
    Buffer as BufferCoords, Point, Rectangle, Serial, Size, Transform, SERIAL_COUNTER,
};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    with_states, with_surface_tree_downward, BufferAssignment, CompositorClientState,
    CompositorHandler, CompositorState, SurfaceAttributes, TraversalAction,
};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::selection::data_device::{
    clear_data_device_selection, set_data_device_focus, ClientDndGrabHandler, DataDeviceHandler,
    DataDeviceState, ServerDndGrabHandler,
};
use smithay::wayland::selection::SelectionHandler;
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    XdgToplevelSurfaceData,
};
use smithay::wayland::shm::{ShmHandler, ShmState};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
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
}

#[derive(Default)]
struct ClientState {
    compositor: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

struct ManagedToplevel {
    id: u64,
    surface: ToplevelSurface,
    title: String,
}

pub struct WaylandState {
    compositor_state: CompositorState,
    shm_state: ShmState,
    xdg_shell_state: XdgShellState,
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
    pending_events: Vec<WaylandWindowEvent>,
}

impl WaylandState {
    fn new(display: &mut Display<Self>) -> Self {
        let dh = display.handle();
        let compositor_state = CompositorState::new::<Self>(&dh);
        let shm_state = ShmState::new::<Self>(&dh, vec![]);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let mut seat_state = SeatState::new();
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let output_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);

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
            pending_events: Vec::new(),
        }
    }

    fn surface_id(&self, wl_surface: &WlSurface) -> Option<u64> {
        self.toplevels
            .iter()
            .find(|t| t.surface.wl_surface() == wl_surface)
            .map(|t| t.id)
    }

    fn surface_by_id(&self, id: u64) -> Option<WlSurface> {
        self.toplevels
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.surface.wl_surface().clone())
    }

    /// Tells every client surface that a new frame may be drawn. Clients such as terminals
    /// and toolkits stop painting until this arrives.
    fn send_frame_callbacks(&self, time_ms: u32) {
        for toplevel in &self.toplevels {
            with_surface_tree_downward(
                toplevel.surface.wl_surface(),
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
    }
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
        // The handler below takes the pending buffer out of the surface attributes, so note
        // first whether this commit attached one.
        let has_new_buffer = with_states(surface, |states| {
            let mut attrs = states.cached_state.get::<SurfaceAttributes>();
            matches!(attrs.current().buffer, Some(BufferAssignment::NewBuffer(_)))
        });
        on_commit_buffer_handler::<Self>(surface);

        let Some(id) = self.surface_id(surface) else {
            return;
        };

        let mut title = String::from("Wayland Window");
        let mut extracted: Option<(u32, u32, Vec<u8>)> = None;
        let new_buffer = if has_new_buffer {
            with_renderer_surface_state(surface, |state| state.buffer().cloned()).flatten()
        } else {
            None
        };
        let pixman = &mut self.pixman;

        with_states(surface, |states| {
            if let Some(mutex) = states.data_map.get::<XdgToplevelSurfaceData>() {
                if let Ok(guard) = mutex.lock() {
                    if let Some(t) = &guard.title {
                        if !t.is_empty() {
                            title = t.clone();
                        }
                    }
                }
            }

            if let Some(buffer) = &new_buffer {
                if let Some(renderer) = pixman.as_mut() {
                    if let Ok(tex) = renderer.import_shm_buffer(buffer, Some(states), &[]) {
                        let size = tex.size();
                        let w = size.w.max(0) as u32;
                        let h = size.h.max(0) as u32;
                        if w > 0 && h > 0 {
                            let region = Rectangle::<i32, BufferCoords>::from_size(size);
                            if let Ok(mapping) =
                                renderer.copy_texture(&tex, region, DrmFourcc::Abgr8888)
                            {
                                if let Ok(bytes) = renderer.map_texture(&mapping) {
                                    let expected =
                                        (w as usize).saturating_mul(h as usize).saturating_mul(4);
                                    if bytes.len() >= expected {
                                        let rgba = bytes[..expected].to_vec();
                                        if validate_surface_buffer(w, h, &rgba).is_ok() {
                                            extracted = Some((w, h, rgba));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        });

        if let Some(entry) = self.toplevels.iter_mut().find(|t| t.id == id) {
            entry.title = title.clone();
        }
        if let Some((width, height, rgba)) = extracted {
            self.pending_events.push(WaylandWindowEvent::Committed {
                id,
                title,
                width,
                height,
                rgba,
            });
        }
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
        surface.with_pending_state(|state| {
            state.states.set(xdg_toplevel::State::Activated);
            state.size = Some(Size::from((900, 600)));
        });
        surface.send_configure();
        let title = format!("Wayland App {id}");
        self.toplevels.push(ManagedToplevel {
            id,
            surface,
            title: title.clone(),
        });
        self.pending_events
            .push(WaylandWindowEvent::Created { id, title });
    }

    fn new_popup(&mut self, _surface: PopupSurface, _positioner: PositionerState) {}

    fn grab(&mut self, _surface: PopupSurface, _seat: WlSeat, _serial: Serial) {}

    fn reposition_request(
        &mut self,
        _surface: PopupSurface,
        _positioner: PositionerState,
        _token: u32,
    ) {
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if let Some(pos) = self
            .toplevels
            .iter()
            .position(|t| t.surface.wl_surface() == surface.wl_surface())
        {
            let removed = self.toplevels.remove(pos);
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
    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

impl OutputHandler for WaylandState {}

// Copy and paste between clients. Every client is currently in the same trust domain
// (`TrustedWork`), so they share one selection. Per-domain selections need per-domain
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

pub struct WaylandServer {
    display: Display<WaylandState>,
    socket: ListeningSocket,
    socket_name: String,
    state: WaylandState,
    started: Instant,
    last_frame_callbacks: Option<Instant>,
}

impl WaylandServer {
    pub fn start() -> Result<Self, String> {
        let socket = ListeningSocket::bind_auto("wayland", 1..32)
            .map_err(|e| format!("failed to bind Wayland socket: {e}"))?;
        let socket_name = socket
            .socket_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| "invalid Wayland socket name".to_string())?
            .to_string();
        Self::with_socket(socket, socket_name)
    }

    fn with_socket(socket: ListeningSocket, socket_name: String) -> Result<Self, String> {
        let mut display = Display::<WaylandState>::new()
            .map_err(|e| format!("failed to create Wayland display: {e}"))?;
        let state = WaylandState::new(&mut display);
        log::info!("Spheradian Wayland compositor listening on {socket_name}");
        Ok(Self {
            display,
            socket,
            socket_name,
            state,
            started: Instant::now(),
            last_frame_callbacks: None,
        })
    }

    pub fn socket_name(&self) -> &str {
        &self.socket_name
    }

    pub fn poll_events(&mut self) -> Vec<WaylandWindowEvent> {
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
        let frame_due = self
            .last_frame_callbacks
            .is_none_or(|last| last.elapsed() >= FRAME_CALLBACK_INTERVAL);
        if frame_due {
            self.last_frame_callbacks = Some(Instant::now());
            self.state.send_frame_callbacks(self.now_ms());
        }
        if let Err(err) = self.display.flush_clients() {
            log::warn!("Wayland flush error: {err}");
        }
        std::mem::take(&mut self.state.pending_events)
    }

    /// Milliseconds since the server started, wrapping as the Wayland protocol allows.
    /// Clients compare these timestamps to detect double clicks.
    fn now_ms(&self) -> u32 {
        (self.started.elapsed().as_millis() & u128::from(u32::MAX)) as u32
    }

    pub fn focus_window(&mut self, id: Option<u64>) {
        let surface = id.and_then(|wid| self.state.surface_by_id(wid));
        let serial = SERIAL_COUNTER.next_serial();
        if let Some(kb) = self.state.keyboard.clone() {
            kb.set_focus(&mut self.state, surface.clone(), serial);
        }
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

    pub fn send_pointer_motion(&mut self, id: u64, x_px: f64, y_px: f64) {
        let Some(surface) = self.state.surface_by_id(id) else {
            return;
        };
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let ptr = self.state.pointer.clone();
        ptr.motion(
            &mut self.state,
            Some((surface, Point::from((0.0, 0.0)))),
            &MotionEvent {
                location: Point::from((x_px, y_px)),
                serial,
                time,
            },
        );
        ptr.frame(&mut self.state);
    }

    pub fn send_pointer_button(&mut self, button: u32, pressed: bool) {
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let state = if pressed {
            smithay::backend::input::ButtonState::Pressed
        } else {
            smithay::backend::input::ButtonState::Released
        };
        let ptr = self.state.pointer.clone();
        ptr.button(
            &mut self.state,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        ptr.frame(&mut self.state);
    }

    pub fn send_key(&mut self, code: KeyCode, pressed: bool) {
        let Some(evdev) = winit_keycode_to_evdev(code) else {
            return;
        };
        let Some(kb) = self.state.keyboard.clone() else {
            return;
        };
        let time = self.now_ms();
        let serial = SERIAL_COUNTER.next_serial();
        let key_state = if pressed {
            smithay::backend::input::KeyState::Pressed
        } else {
            smithay::backend::input::KeyState::Released
        };
        // XKB keycodes in Linux/Wayland are evdev scancode + 8.
        let xkb_keycode = Keycode::new(evdev + 8);
        kb.input::<(), _>(
            &mut self.state,
            xkb_keycode,
            key_state,
            serial,
            time,
            |_, _, _| FilterResult::Forward,
        );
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
        if let Ok(mut server) = WaylandServer::start() {
            assert!(server.socket_name().starts_with("wayland-"));
            assert!(server.poll_events().is_empty());
        }
    }

    mod client {
        //! A minimal Wayland client used to test the server end to end.
        use std::io::{Read, Write};
        use std::os::fd::AsFd;
        use std::os::unix::net::UnixStream;
        use wayland_client::protocol::{
            wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager,
            wl_data_offer, wl_data_source, wl_keyboard, wl_registry, wl_seat, wl_shm, wl_shm_pool,
            wl_surface,
        };
        use wayland_client::{
            delegate_noop, event_created_child, Connection, Dispatch, EventQueue, QueueHandle,
        };
        use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

        const TEXT: &str = "text/plain;charset=utf-8";

        #[derive(Default)]
        pub struct State {
            compositor: Option<wl_compositor::WlCompositor>,
            shm: Option<wl_shm::WlShm>,
            wm_base: Option<xdg_wm_base::XdgWmBase>,
            seat: Option<wl_seat::WlSeat>,
            data_manager: Option<wl_data_device_manager::WlDataDeviceManager>,
            enter_serial: u32,
            copied: Vec<u8>,
            offer: Option<wl_data_offer::WlDataOffer>,
            pub frames_done: u32,
        }

        pub struct TestClient {
            queue: EventQueue<State>,
            conn: Connection,
            device: wl_data_device::WlDataDevice,
            surface: wl_surface::WlSurface,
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
                let _toplevel = xdg.get_toplevel(&qh, ());
                surface.commit();
                settle(&conn, &mut queue, &mut state, pump);
                Self {
                    queue,
                    conn,
                    device,
                    surface,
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

            /// Attaches a solid `width` x `height` buffer and asks for a frame callback.
            pub fn draw(&mut self, width: i32, height: i32, xrgb: u32) {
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
                self.surface.attach(Some(&buffer), 0, 0);
                self.surface.damage_buffer(0, 0, width, height);
                self.surface.frame(&qh, ());
                self.surface.commit();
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
                    "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
                    "xdg_wm_base" => state.wm_base = Some(registry.bind(name, 1, qh, ())),
                    "wl_seat" => state.seat = Some(registry.bind(name, 5, qh, ())),
                    "wl_data_device_manager" => {
                        state.data_manager = Some(registry.bind(name, 3, qh, ()));
                    }
                    _ => {}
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
                if let wl_keyboard::Event::Enter { serial, .. } = event {
                    state.enter_serial = serial;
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
        delegate_noop!(State: wl_data_device_manager::WlDataDeviceManager);
        delegate_noop!(State: wl_shm_pool::WlShmPool);
        delegate_noop!(State: ignore wl_shm::WlShm);
        delegate_noop!(State: ignore wl_seat::WlSeat);
        delegate_noop!(State: ignore wl_surface::WlSurface);
        delegate_noop!(State: ignore wl_buffer::WlBuffer);
        delegate_noop!(State: ignore wl_data_offer::WlDataOffer);
        delegate_noop!(State: ignore xdg_wm_base::XdgWmBase);
        delegate_noop!(State: ignore xdg_toplevel::XdgToplevel);
    }

    struct TestServer {
        server: WaylandServer,
        path: std::path::PathBuf,
        events: Vec<WaylandWindowEvent>,
    }

    impl TestServer {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("spheradian-{name}-{}.sock", std::process::id()));
            let socket = ListeningSocket::bind_absolute(path.clone()).expect("bind test socket");
            let server = WaylandServer::with_socket(socket, name.to_string()).expect("test server");
            Self {
                server,
                path,
                events: Vec::new(),
            }
        }

        fn pump(&mut self) {
            let events = self.server.poll_events();
            self.events.extend(events);
        }

        fn connect(&mut self) -> client::TestClient {
            let stream = std::os::unix::net::UnixStream::connect(&self.path).expect("connect");
            client::TestClient::connect(stream, &mut || self.pump())
        }

        fn focus(&mut self, id: Option<u64>, clients: &mut [&mut client::TestClient]) {
            self.server.focus_window(id);
            self.settle(clients);
        }

        fn settle(&mut self, clients: &mut [&mut client::TestClient]) {
            for _ in 0..2 {
                for client in clients.iter_mut() {
                    client.settle(&mut || self.pump());
                }
            }
        }
    }

    #[test]
    fn clipboard_moves_text_between_clients_that_hold_focus() {
        let mut server = TestServer::new("clipboard");
        let mut a = server.connect();
        let mut b = server.connect();

        server.focus(Some(1), &mut [&mut a, &mut b]);
        a.copy("copied in a");
        server.settle(&mut [&mut a, &mut b]);
        assert!(
            !b.has_offer(),
            "an unfocused client must not see the clipboard"
        );

        server.focus(Some(2), &mut [&mut a, &mut b]);
        assert!(b.has_offer(), "the focused client is offered the clipboard");
        let reader = b.request_paste();
        server.settle(&mut [&mut a, &mut b]);
        assert_eq!(client::read_all(reader), "copied in a");
    }

    #[test]
    fn unfocused_client_cannot_replace_the_clipboard() {
        let mut server = TestServer::new("clipboard-focus");
        let mut a = server.connect();
        let mut b = server.connect();

        server.focus(Some(2), &mut [&mut a, &mut b]);
        server.focus(None, &mut [&mut a, &mut b]);
        a.copy("never focused");
        b.copy("lost focus");
        server.settle(&mut [&mut a, &mut b]);
        server.focus(Some(1), &mut [&mut a, &mut b]);
        assert!(!a.has_offer());
    }

    #[test]
    fn clearing_the_clipboard_withdraws_the_offer() {
        let mut server = TestServer::new("clipboard-clear");
        let mut a = server.connect();
        server.focus(Some(1), &mut [&mut a]);
        a.copy("secret");
        server.settle(&mut [&mut a]);
        assert!(a.has_offer());

        server.server.clear_clipboard();
        server.settle(&mut [&mut a]);
        assert!(!a.has_offer());
    }

    #[test]
    fn committed_buffer_reaches_the_renderer_and_frame_callback_is_answered() {
        let mut server = TestServer::new("commit");
        let mut a = server.connect();
        a.draw(4, 2, 0x0011_2233);
        server.settle(&mut [&mut a]);
        std::thread::sleep(FRAME_CALLBACK_INTERVAL);
        server.settle(&mut [&mut a]);

        let committed = server.events.iter().find_map(|event| match event {
            WaylandWindowEvent::Committed {
                width,
                height,
                rgba,
                ..
            } => Some((*width, *height, rgba.clone())),
            _ => None,
        });
        let (width, height, rgba) = committed.expect("the drawn buffer is delivered");
        assert_eq!((width, height), (4, 2));
        assert_eq!(rgba[..3], [0x11, 0x22, 0x33]);
        assert_eq!(a.state.frames_done, 1);
    }
}
