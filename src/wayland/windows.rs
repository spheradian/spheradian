//! Size, maximizing and closing of client windows.

use super::{ManagedToplevel, WaylandServer, WaylandState, WaylandWindowEvent};
use smithay::input::pointer::MotionEvent;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::{
    ResizeEdge, State, WmCapabilities,
};
use smithay::reexports::wayland_server::Resource;
use smithay::utils::{Serial, Size, SERIAL_COUNTER};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::{SurfaceCachedState, ToplevelSurface};
use spheradian_core::desktop::Edges;

/// Size of a window in the sphere, and of every window until it gets another one.
pub const DEFAULT_SIZE: (i32, i32) = (900, 600);

/// What clients may ask of the desktop. They can hide the buttons for anything else.
pub const CAPABILITIES: [WmCapabilities; 1] = [WmCapabilities::Maximize];

/// Makes clients leave out their shadows and rounded corners, because the compositor draws
/// the frame.
const FRAMED: [State; 4] = [
    State::TiledLeft,
    State::TiledRight,
    State::TiledTop,
    State::TiledBottom,
];

/// Tells a new window its first size and states.
pub fn configure_new(surface: &ToplevelSurface) {
    surface.with_pending_state(|state| {
        state.states.set(State::Activated);
        for side in FRAMED {
            state.states.set(side);
        }
        state.size = Some(Size::from(DEFAULT_SIZE));
    });
    surface.send_configure();
}

impl WaylandState {
    fn window(&self, id: u64) -> Option<&ManagedToplevel> {
        self.toplevels.iter().find(|window| window.id == id)
    }

    /// Maximizes or restores a window. The client hears of it at once, and of its new size
    /// when the desktop has arranged the windows.
    pub(super) fn set_maximized(&mut self, surface: &ToplevelSurface, maximized: bool) {
        let Some(window) = self.toplevels.iter_mut().find(|w| w.surface == *surface) else {
            return;
        };
        window.maximized = maximized;
        surface.with_pending_state(|state| {
            if maximized {
                state.states.set(State::Maximized);
            } else {
                state.states.unset(State::Maximized);
            }
        });
        // The protocol wants an answer even if nothing changed.
        surface.send_configure();
        self.pending_events.push(WaylandWindowEvent::Rearranged);
    }

    /// Passes on that a client wants its window to follow the pointer. It may ask for this
    /// only while the button is held that was pressed over one of its own surfaces.
    pub(super) fn request_drag(&mut self, surface: &ToplevelSurface, serial: Serial, edges: Edges) {
        let pressed_on = self
            .pointer
            .grab_start_data()
            .and_then(|start| start.focus)
            .map(|(pressed, _)| pressed);
        let is_own_press = self.pointer.has_grab(serial)
            && pressed_on
                .is_some_and(|pressed| pressed.id().same_client_as(&surface.wl_surface().id()));
        let window = self.toplevels.iter().find(|w| w.surface == *surface);
        if let Some(window) = window.filter(|_| is_own_press) {
            let id = window.id;
            self.pending_events
                .push(WaylandWindowEvent::DragRequested { id, edges });
        }
    }
}

/// The edges that the protocol names. An unknown value names none.
pub fn edges(edge: ResizeEdge) -> Edges {
    use ResizeEdge::{Bottom, BottomLeft, BottomRight, Left, Right, Top, TopLeft, TopRight};
    Edges {
        left: matches!(edge, Left | TopLeft | BottomLeft),
        right: matches!(edge, Right | TopRight | BottomRight),
        top: matches!(edge, Top | TopLeft | TopRight),
        bottom: matches!(edge, Bottom | BottomLeft | BottomRight),
    }
}

impl WaylandServer {
    /// Takes the pointer away from the clients, while the desktop moves or resizes a window.
    /// They do not see the release of a button that is still held.
    pub fn take_pointer(&mut self) {
        self.held_buttons.clear();
        let time = self.now_ms();
        let pointer = self.state.pointer.clone();
        pointer.unset_grab(&mut self.state, SERIAL_COUNTER.next_serial(), time);
        let event = MotionEvent {
            location: pointer.current_location(),
            serial: SERIAL_COUNTER.next_serial(),
            time,
        };
        pointer.motion(&mut self.state, None, &event);
        pointer.frame(&mut self.state);
    }

    /// The smallest size at which a window can draw itself, as its client says.
    pub fn min_size(&self, id: u64) -> (i32, i32) {
        let Some(surface) = self.state.surface_by_id(id) else {
            return (0, 0);
        };
        with_states(&surface, |states| {
            let mut state = states.cached_state.get::<SurfaceCachedState>();
            state.current().min_size.into()
        })
    }

    /// Asks a window to draw itself with this size.
    pub fn resize_window(&mut self, id: u64, size: (i32, i32)) {
        if let Some(window) = self.state.window(id) {
            window.surface.with_pending_state(|state| {
                state.size = Some(Size::from((size.0.max(1), size.1.max(1))));
            });
            window.surface.send_pending_configure();
        }
    }

    /// Asks a window to close. Its client may first ask the person to save their work.
    pub fn close_window(&mut self, id: u64) {
        if let Some(window) = self.state.window(id) {
            window.surface.send_close();
        }
    }

    pub fn is_maximized(&self, id: u64) -> bool {
        self.state.window(id).is_some_and(|window| window.maximized)
    }

    pub fn toggle_maximized(&mut self, id: u64) {
        if let Some(window) = self.state.window(id) {
            let (surface, maximized) = (window.surface.clone(), window.maximized);
            self.state.set_maximized(&surface, !maximized);
        }
    }
}
