//! What moving and resizing a window with the mouse looks like, and how small it can get.

use smithay::reexports::winit::window::CursorIcon;
use spheradian_core::desktop::{Edges, Size};

/// No window gets smaller than this, so its domain badge can always be read.
pub const MIN_WINDOW: Size = Size {
    width: 240.0,
    height: 100.0,
};

/// The cursor that tells which edges of a window move, or that all of it does.
pub fn cursor(edges: Edges, dragged: bool) -> CursorIcon {
    match (edges.left, edges.right, edges.top, edges.bottom) {
        (true, _, _, true) | (_, true, true, _) => CursorIcon::NeswResize,
        (true, _, true, _) | (_, true, _, true) => CursorIcon::NwseResize,
        (true, ..) | (_, true, ..) => CursorIcon::EwResize,
        (_, _, true, _) | (.., true) => CursorIcon::NsResize,
        _ if dragged => CursorIcon::Grabbing,
        _ => CursorIcon::Default,
    }
}
