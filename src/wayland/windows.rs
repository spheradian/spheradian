//! Size, maximizing and closing of client windows.

use super::{ManagedToplevel, WaylandServer, WaylandState, WaylandWindowEvent};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::{
    State, WmCapabilities,
};
use smithay::utils::Size;
use smithay::wayland::shell::xdg::ToplevelSurface;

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
}

impl WaylandServer {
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
