//! Windows that follow the pointer while a button is held.

use super::frame::framed_size;
use super::GlesDesktop;
use crate::window_drag::MIN_WINDOW;
use spheradian_core::desktop::{Edges, Rect, Size};
use spheradian_core::domain::WindowId;

pub struct Drag {
    pub window: u64,
    pub edges: Edges,
    /// The window and the pointer when the drag began.
    from: Rect,
    pointer: (f32, f32),
    min: Size,
}

impl Drag {
    /// Where the window belongs while the pointer is here.
    fn place(&self, (x, y): (f32, f32), area: Rect) -> Rect {
        let (dx, mut dy) = (x - self.pointer.0, y - self.pointer.1);
        if self.edges.top {
            // The top edge stops at the menu bar. Otherwise the window would grow downwards.
            dy = dy.max(area.y - self.from.y);
        }
        self.from.dragged(self.edges, (dx, dy), self.min)
    }
}

impl GlesDesktop {
    /// Starts to move or resize a window. Maximized windows stay where they are.
    pub fn begin_drag(&mut self, id: u64, edges: Edges) {
        if self.wayland.is_maximized(id) {
            return;
        }
        let window = self.places.window(WindowId(id));
        let (Some(from), Some(pointer)) = (window, self.pointer.at) else {
            return;
        };
        self.wayland.take_pointer();
        self.pointer.drag = Some(Drag {
            window: id,
            edges,
            from,
            pointer,
            min: self.min_window(id),
        });
    }

    /// Brings the dragged window to the pointer. Called once per frame, because every new size
    /// makes the client draw.
    pub fn update_drag(&mut self) {
        let (Some(drag), Some(pointer)) = (&self.pointer.drag, self.pointer.at) else {
            return;
        };
        let place = drag.place(pointer, self.places.area());
        self.places.place(WindowId(drag.window), place);
        self.resize_clients();
    }

    /// Leaves the dragged window where the pointer is. Returns whether there was one.
    pub fn end_drag(&mut self) -> bool {
        self.update_drag();
        self.changed = true;
        self.pointer.drag.take().is_some()
    }

    /// The client's own minimum with the frame around it, as far as the screen has room.
    fn min_window(&self, id: u64) -> Size {
        let (width, height) = self.wayland.min_size(id);
        let (width, height) = framed_size((width as f32, height as f32), !self.hides_strip(id));
        let area = self.places.area();
        Size {
            width: width.min(area.width).max(MIN_WINDOW.width),
            height: height.min(area.height).max(MIN_WINDOW.height),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_edge_stops_at_the_menu_bar_and_the_bottom_stays() {
        let area = Rect {
            x: 0.0,
            y: 28.0,
            width: 1000.0,
            height: 700.0,
        };
        let from = Rect {
            x: 100.0,
            y: 100.0,
            width: 400.0,
            height: 300.0,
        };
        let drag = Drag {
            window: 1,
            edges: Edges {
                top: true,
                ..Edges::default()
            },
            from,
            pointer: (200.0, 98.0),
            min: MIN_WINDOW,
        };
        let expected = |y: f32| Rect {
            y,
            height: 400.0 - y,
            ..from
        };
        assert_eq!(drag.place((250.0, 58.0), area), expected(60.0));
        assert_eq!(drag.place((250.0, 0.0), area), expected(28.0));
    }
}
