//! Moves and resizes windows of the flat desktop with the mouse.

#[cfg(not(target_arch = "wasm32"))]
use crate::window_frame;
use crate::{PresentationMode, SpheradianRenderer, WindowId};
use spheradian_core::desktop::{Edges, Rect, Size};
#[cfg(not(target_arch = "wasm32"))]
use winit::window::CursorIcon;

/// No window gets smaller than this, so its domain badge can always be read.
pub const MIN_WINDOW: Size = Size {
    width: 240.0,
    height: 100.0,
};

/// A window that follows the pointer while the left button is held.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct WindowDrag {
    window: WindowId,
    edges: Edges,
    /// The window and the pointer, in logical pixels, when the drag began.
    from: Rect,
    pointer: (f32, f32),
    min: Size,
}

/// The cursor that tells which edges of a window move, or that all of it does.
#[cfg(not(target_arch = "wasm32"))]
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

impl SpheradianRenderer {
    /// Starts to move or resize a window. Maximized windows stay where they are.
    pub fn begin_window_drag(&mut self, idx: usize, edges: Edges) {
        let flat = self.presentation_mode == PresentationMode::Planisphere2D;
        if !flat || !self.interaction.left_mouse_down || self.is_maximized(idx) {
            return;
        }
        let Some(entry) = self.windows.get(idx) else {
            return;
        };
        let window = WindowId(entry.win.id as u64);
        let (Some(from), Some(pointer)) = (self.desktop.window(window), self.logical_pointer())
        else {
            return;
        };
        self.interaction.window_drag = Some(WindowDrag {
            window,
            edges,
            from,
            pointer,
            min: self.min_window_size(idx),
        });
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(wayland) = self.wayland.as_mut() {
            wayland.take_pointer();
        }
    }

    /// Starts to move or resize the window whose frame is below the pointer.
    pub fn press_window_frame(&mut self, idx: usize) {
        if let Some(edges) = self.hovered_frame() {
            self.begin_window_drag(idx, edges);
        }
    }

    /// Brings the dragged window to the pointer. Called once per frame, because every new
    /// size makes the client draw.
    pub fn update_window_drag(&mut self) {
        let (Some(drag), Some(pointer)) = (self.interaction.window_drag, self.logical_pointer())
        else {
            return;
        };
        let by = (pointer.0 - drag.pointer.0, pointer.1 - drag.pointer.1);
        let before = self.desktop.window(drag.window);
        self.desktop
            .place(drag.window, drag.from.dragged(drag.edges, by, drag.min));
        if self.desktop.window(drag.window) != before {
            self.sync_presentation_geometry();
        }
    }

    /// Leaves the dragged window where the pointer is.
    pub fn end_window_drag(&mut self) {
        self.update_window_drag();
        self.interaction.window_drag = None;
    }

    /// The cursor that tells what dragging the frame below the pointer does.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn frame_cursor(&self) -> CursorIcon {
        let dragged = self.interaction.window_drag.map(|drag| drag.edges);
        let Some(edges) = dragged.or_else(|| self.hovered_frame()) else {
            return CursorIcon::Default;
        };
        cursor(edges, dragged.is_some())
    }

    /// What dragging the frame below the pointer does, if the pointer is on one.
    fn hovered_frame(&self) -> Option<Edges> {
        let flat = self.presentation_mode == PresentationMode::Planisphere2D;
        let idx = self.interaction.hovered_window.filter(|_| flat)?;
        let frame = self.frame_of(self.windows.get(idx)?);
        let edges = frame.drag_edges(self.interaction.hovered_uv?)?;
        (!self.is_maximized(idx)).then_some(edges)
    }

    fn logical_pointer(&self) -> Option<(f32, f32)> {
        let scale_factor = self.window.scale_factor() as f32;
        let (x, y) = self.interaction.window_cursor_pos?;
        Some((x / scale_factor, y / scale_factor))
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn is_maximized(&self, idx: usize) -> bool {
        let id = self.windows.get(idx).and_then(|entry| entry.wayland_id);
        let wayland = self.wayland.as_ref();
        id.zip(wayland).is_some_and(|(id, wl)| wl.is_maximized(id))
    }

    #[cfg(target_arch = "wasm32")]
    fn is_maximized(&self, _idx: usize) -> bool {
        false
    }

    /// The client's own minimum with the frame around it, as far as the screen has room.
    #[cfg(not(target_arch = "wasm32"))]
    fn min_window_size(&self, idx: usize) -> Size {
        let id = self.windows.get(idx).and_then(|entry| entry.wayland_id);
        let content = id
            .zip(self.wayland.as_ref())
            .map_or((0, 0), |(id, wayland)| wayland.min_size(id));
        let (width, height) = window_frame::framed_size((content.0 as f32, content.1 as f32));
        let area = self.desktop.area();
        Size {
            width: width.min(area.width).max(MIN_WINDOW.width),
            height: height.min(area.height).max(MIN_WINDOW.height),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn min_window_size(&self, _idx: usize) -> Size {
        MIN_WINDOW
    }
}
