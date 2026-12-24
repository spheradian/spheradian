//! Keeps the size of client windows in step with the desktop, and handles its shortcuts.

use crate::wayland::windows::DEFAULT_SIZE;
use crate::{window_frame, PresentationMode, SpheradianRenderer, WindowId};
use winit::keyboard::KeyCode;

impl SpheradianRenderer {
    /// The windows that fill the screen of the flat desktop.
    pub fn maximized_windows(&self) -> Vec<WindowId> {
        let Some(wayland) = self.wayland.as_ref() else {
            return Vec::new();
        };
        self.windows
            .iter()
            .filter(|entry| entry.wayland_id.is_some_and(|id| wayland.is_maximized(id)))
            .map(|entry| WindowId(entry.win.id as u64))
            .collect()
    }

    /// Asks every shown client to draw as many pixels as its window has on the screen. The
    /// sphere scales windows by their distance, so there they keep one size.
    pub fn resize_clients(&mut self) {
        let flat = self.presentation_mode == PresentationMode::Planisphere2D;
        let sizes: Vec<_> = self
            .windows
            .iter()
            .filter_map(|entry| Some((entry.wayland_id?, self.flat_size(entry))))
            .collect();
        let Some(wayland) = self.wayland.as_mut() else {
            return;
        };
        for (id, covered) in sizes {
            if let Some(covered) = covered {
                let (width, height) = window_frame::content_size(covered);
                wayland.resize_window(id, (width.round() as i32, height.round() as i32));
            } else if !flat {
                wayland.resize_window(id, DEFAULT_SIZE);
            }
        }
    }

    /// Closes or maximizes the focused client with `Alt` and a function key. Returns whether
    /// the key was one of these shortcuts. Holding the keys down acts only once.
    pub fn window_shortcut(&mut self, code: KeyCode, is_repeat: bool) -> bool {
        let focused = self.focused_wayland_id();
        let (Some(id), Some(wayland)) = (focused, self.wayland.as_mut()) else {
            return false;
        };
        match code {
            KeyCode::F4 | KeyCode::F10 if is_repeat => {}
            KeyCode::F4 => wayland.close_window(id),
            KeyCode::F10 => wayland.toggle_maximized(id),
            _ => return false,
        }
        true
    }
}
