//! Who draws the title bar of a window: its client or the desktop.
//!
//! Clients that leave it to the desktop have one bar instead of two. A client may insist on its
//! own, for example because its bar also holds buttons and tabs.

use super::{WaylandServer, WaylandState};
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode;
use smithay::reexports::wayland_protocols_misc::server_decoration::server::{
    org_kde_kwin_server_decoration::{Mode as KdeMode, OrgKdeKwinServerDecoration},
    org_kde_kwin_server_decoration_manager::Mode as KdeDefaultMode,
};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{DisplayHandle, WEnum};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::kde::decoration::{KdeDecorationHandler, KdeDecorationState};
use smithay::wayland::shell::xdg::decoration::{XdgDecorationHandler, XdgDecorationState};
use smithay::wayland::shell::xdg::ToplevelSurface;
use smithay::{delegate_kde_decoration, delegate_xdg_decoration};
use std::cell::Cell;

/// Whether the desktop can draw title bars with buttons.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TitleBars {
    /// Every client draws its own.
    Clients,
    /// The desktop draws them for all clients that agree.
    Desktop,
}

/// Kept with a surface whose client leaves the title bar to the desktop.
#[derive(Default)]
struct LeftToDesktop(Cell<bool>);

fn leave_to_desktop(surface: &WlSurface, left: bool) {
    with_states(surface, |states| {
        states.data_map.insert_if_missing(LeftToDesktop::default);
        if let Some(state) = states.data_map.get::<LeftToDesktop>() {
            state.0.set(left);
        }
    });
}

/// Offers the desktop's title bars in both protocols that clients know.
pub fn offer(display: &DisplayHandle, title_bars: TitleBars) -> KdeDecorationState {
    let offered = title_bars == TitleBars::Desktop;
    // The global lives as long as the display. Nothing has to be asked of its state.
    XdgDecorationState::new_with_filter::<WaylandState, _>(display, move |_| offered);
    let default = KdeDefaultMode::Server;
    KdeDecorationState::new_with_filter::<WaylandState, _>(display, default, move |_| offered)
}

fn set_mode(toplevel: &ToplevelSurface, mode: Mode) {
    leave_to_desktop(toplevel.wl_surface(), mode == Mode::ServerSide);
    toplevel.with_pending_state(|state| state.decoration_mode = Some(mode));
    // The protocol wants an answer even if nothing changed.
    toplevel.send_configure();
}

impl XdgDecorationHandler for WaylandState {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        set_mode(&toplevel, Mode::ServerSide);
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: Mode) {
        set_mode(&toplevel, mode);
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        set_mode(&toplevel, Mode::ServerSide);
    }
}

impl KdeDecorationHandler for WaylandState {
    fn kde_decoration_state(&self) -> &KdeDecorationState {
        &self.kde_decoration_state
    }

    fn request_mode(
        &mut self,
        surface: &WlSurface,
        decoration: &OrgKdeKwinServerDecoration,
        mode: WEnum<KdeMode>,
    ) {
        if let WEnum::Value(mode) = mode {
            leave_to_desktop(surface, mode == KdeMode::Server);
            decoration.mode(mode);
        }
    }

    fn release(&mut self, _decoration: &OrgKdeKwinServerDecoration, surface: &WlSurface) {
        leave_to_desktop(surface, false);
    }
}

delegate_xdg_decoration!(WaylandState);
delegate_kde_decoration!(WaylandState);

impl WaylandServer {
    /// Whether a window relies on the desktop for its title and its buttons.
    pub fn needs_title_bar(&self, id: u64) -> bool {
        self.state.surface_by_id(id).is_some_and(|surface| {
            with_states(&surface, |states| {
                let state = states.data_map.get::<LeftToDesktop>();
                state.is_some_and(|state| state.0.get())
            })
        })
    }
}
