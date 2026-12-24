//! Menus and other popups of client windows.
//!
//! A popup is placed, drawn and hit only inside the window that opened it. Closing a popup
//! also closes the ones opened from it, so every open popup has an open parent.

use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::desktop::utils::bbox_from_surface_tree;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, SurfaceCachedState, XdgPopupSurfaceData,
};

struct OpenPopup {
    surface: PopupSurface,
    parent: WlSurface,
    /// The toplevel surface of the window this popup belongs to.
    window: WlSurface,
    grabs_keyboard: bool,
}

impl OpenPopup {
    fn is(&self, surface: &WlSurface) -> bool {
        self.surface.wl_surface() == surface
    }
}

/// All open popups, each one after its parent.
#[derive(Default)]
pub struct Popups {
    open: Vec<OpenPopup>,
}

impl Popups {
    /// Adds a popup whose parent is the toplevel surface `parent` or an open popup. Any other
    /// parent is refused, which also rules out popups that are each other's parent.
    pub fn open(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        windows: &[WlSurface],
    ) {
        let window = surface.get_parent_surface().and_then(|parent| {
            let window = if windows.contains(&parent) {
                parent.clone()
            } else {
                self.find(&parent)?.window.clone()
            };
            Some((parent, window))
        });
        let Some((parent, window)) = window else {
            surface.send_popup_done();
            return;
        };
        self.open.push(OpenPopup {
            surface: surface.clone(),
            parent,
            window,
            grabs_keyboard: false,
        });
        self.place(&surface, positioner);
    }

    /// Chooses the position of a popup, moving it into its window as far as the client allows.
    pub fn place(&self, surface: &PopupSurface, positioner: PositionerState) {
        let Some(popup) = self.find(surface.wl_surface()) else {
            return;
        };
        let mut room = visible_bounds(&popup.window);
        room.loc -= self.geometry_origin(&popup.window, &popup.parent);
        let geometry = if room.is_empty() {
            positioner.get_geometry()
        } else {
            positioner.get_unconstrained_geometry(room)
        };
        surface.with_pending_state(|state| {
            state.geometry = geometry;
            state.positioner = positioner;
        });
    }

    /// Answers the first commit of a popup, after which its client may draw.
    pub fn configure_new(&self, surface: &WlSurface) {
        let Some(popup) = self.find(surface) else {
            return;
        };
        if !popup.surface.is_initial_configure_sent() {
            if let Err(err) = popup.surface.send_configure() {
                log::warn!("Failed to configure popup: {err}");
            }
        }
    }

    /// Gives the keyboard to a popup.
    pub fn grab_keyboard(&mut self, surface: &WlSurface) {
        if let Some(popup) = self.open.iter_mut().find(|popup| popup.is(surface)) {
            popup.grabs_keyboard = true;
        }
    }

    /// The popup of `window` that holds the keyboard, if any.
    pub fn keyboard_holder(&self, window: &WlSurface) -> Option<WlSurface> {
        self.open
            .iter()
            .rfind(|popup| popup.grabs_keyboard && popup.window == *window)
            .map(|popup| popup.surface.wl_surface().clone())
    }

    /// The toplevel surface of the window that `popup` belongs to.
    pub fn window_of(&self, popup: &WlSurface) -> Option<WlSurface> {
        self.find(popup).map(|popup| popup.window.clone())
    }

    /// Tells the client to close every popup that holds the keyboard, except those of `keep`.
    pub fn dismiss_grabs(&mut self, keep: Option<&WlSurface>) {
        while let Some(popup) = self
            .open
            .iter()
            .find(|popup| popup.grabs_keyboard && Some(&popup.window) != keep)
        {
            let surface = popup.surface.clone();
            self.dismiss(&surface);
        }
    }

    /// Closes a popup and the ones opened from it, and tells their client.
    pub fn dismiss(&mut self, surface: &PopupSurface) {
        for popup in self.take_with_children(surface.wl_surface()).iter().rev() {
            popup.surface.send_popup_done();
        }
    }

    /// Forgets a popup that its client destroyed, and dismisses the ones opened from it.
    pub fn remove(&mut self, surface: &WlSurface) {
        for popup in self.take_with_children(surface).iter().skip(1).rev() {
            popup.surface.send_popup_done();
        }
    }

    /// Forgets the popups of a window that is gone.
    pub fn remove_window(&mut self, window: &WlSurface) {
        self.open.retain(|popup| popup.window != *window);
    }

    /// The popups of `window` from bottom to top, with the position of each surface.
    pub fn of_window(&self, window: &WlSurface) -> Vec<(WlSurface, Point<i32, Logical>)> {
        self.open
            .iter()
            .filter(|popup| popup.window == *window && popup.surface.alive())
            .map(|popup| {
                let surface = popup.surface.wl_surface();
                let margin = window_geometry(surface).unwrap_or_default().loc;
                let origin = self.geometry_origin(window, surface) - margin;
                (surface.clone(), origin)
            })
            .collect()
    }

    fn find(&self, surface: &WlSurface) -> Option<&OpenPopup> {
        self.open.iter().find(|popup| popup.is(surface))
    }

    /// Where the window geometry of `surface` starts, in coordinates of the window's surface.
    fn geometry_origin(&self, window: &WlSurface, surface: &WlSurface) -> Point<i32, Logical> {
        let mut origin = window_geometry(window).unwrap_or_default().loc;
        let mut next = self.find(surface);
        while let Some(popup) = next {
            origin += offset_from_parent(popup.surface.wl_surface());
            next = self.find(&popup.parent);
        }
        origin
    }

    /// Takes a popup and everything opened from it out of the list, the popup itself first.
    fn take_with_children(&mut self, surface: &WlSurface) -> Vec<OpenPopup> {
        let mut taken: Vec<OpenPopup> = Vec::new();
        for popup in std::mem::take(&mut self.open) {
            if popup.is(surface) || taken.iter().any(|parent| parent.is(&popup.parent)) {
                taken.push(popup);
            } else {
                self.open.push(popup);
            }
        }
        taken
    }
}

/// The part of a surface that its client declared as the window, without shadows.
fn window_geometry(surface: &WlSurface) -> Option<Rectangle<i32, Logical>> {
    with_states(surface, |states| {
        let mut state = states.cached_state.get::<SurfaceCachedState>();
        state.current().geometry
    })
}

/// The area of a window that the desktop shows, or `None` if it is just its main surface.
/// Shadows lie outside it, and a title bar in a subsurface may lie above the main surface.
pub fn crop(window: &WlSurface) -> Option<Rectangle<i32, Logical>> {
    let drawn = bbox_from_surface_tree(window, (0, 0));
    let visible = window_geometry(window)?.intersection(drawn)?;
    (visible != surface_bounds(window)).then_some(visible)
}

fn visible_bounds(window: &WlSurface) -> Rectangle<i32, Logical> {
    crop(window).unwrap_or_else(|| surface_bounds(window))
}

fn surface_bounds(surface: &WlSurface) -> Rectangle<i32, Logical> {
    let size = with_renderer_surface_state(surface, |state| state.surface_size()).flatten();
    Rectangle::from_size(size.unwrap_or_default())
}

fn offset_from_parent(popup: &WlSurface) -> Point<i32, Logical> {
    with_states(popup, |states| {
        let data = states.data_map.get::<XdgPopupSurfaceData>()?;
        Some(data.lock().ok()?.current.geometry.loc)
    })
    .unwrap_or_default()
}
