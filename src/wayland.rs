use crate::security::validate_surface_buffer;
use smithay::backend::allocator::Fourcc as DrmFourcc;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::backend::renderer::{ExportMem, ImportMemWl, Texture};
use smithay::delegate_compositor;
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
use smithay::reexports::wayland_server::{Display, ListeningSocket};
use smithay::utils::{
    Buffer as BufferCoords, Point, Rectangle, Serial, Size, Transform, SERIAL_COUNTER,
};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    with_states, BufferAssignment, CompositorClientState, CompositorHandler, CompositorState,
    SurfaceAttributes,
};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
    XdgToplevelSurfaceData,
};
use smithay::wayland::shm::{ShmHandler, ShmState};
use std::sync::{Arc, OnceLock};
use winit::keyboard::KeyCode;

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
    #[allow(dead_code)]
    output_state: OutputManagerState,
    #[allow(dead_code)]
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

        let Some(id) = self.surface_id(surface) else {
            return;
        };

        let mut title = String::from("Wayland Window");
        let mut extracted: Option<(u32, u32, Vec<u8>)> = None;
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

            let mut attrs = states.cached_state.get::<SurfaceAttributes>();
            let current = attrs.current();
            if let Some(BufferAssignment::NewBuffer(buffer)) = &current.buffer {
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

delegate_compositor!(WaylandState);
delegate_shm!(WaylandState);
delegate_xdg_shell!(WaylandState);
delegate_seat!(WaylandState);
delegate_output!(WaylandState);

pub struct WaylandServer {
    display: Display<WaylandState>,
    socket: ListeningSocket,
    socket_name: String,
    state: WaylandState,
    time_ms: u32,
}

impl WaylandServer {
    pub fn start() -> Result<Self, String> {
        let mut display = Display::<WaylandState>::new()
            .map_err(|e| format!("failed to create Wayland display: {e}"))?;
        let socket = ListeningSocket::bind_auto("wayland", 1..32)
            .map_err(|e| format!("failed to bind Wayland socket: {e}"))?;
        let socket_name = socket
            .socket_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| "invalid Wayland socket name".to_string())?
            .to_string();
        let state = WaylandState::new(&mut display);
        log::info!("Spheradian Wayland compositor listening on {socket_name}");
        Ok(Self {
            display,
            socket,
            socket_name,
            state,
            time_ms: 1,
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
        if let Err(err) = self.display.flush_clients() {
            log::warn!("Wayland flush error: {err}");
        }
        std::mem::take(&mut self.state.pending_events)
    }

    fn next_time(&mut self) -> u32 {
        self.time_ms = self.time_ms.wrapping_add(16);
        self.time_ms
    }

    pub fn focus_window(&mut self, id: Option<u64>) {
        let surface = id.and_then(|wid| self.state.surface_by_id(wid));
        let serial = SERIAL_COUNTER.next_serial();
        if let Some(kb) = self.state.keyboard.clone() {
            kb.set_focus(&mut self.state, surface, serial);
        }
    }

    pub fn send_pointer_motion(&mut self, id: u64, x_px: f64, y_px: f64) {
        let Some(surface) = self.state.surface_by_id(id) else {
            return;
        };
        let time = self.next_time();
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
        let time = self.next_time();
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
        let time = self.next_time();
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
}
