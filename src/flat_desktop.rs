//! Puts the windows of the current workspace on the flat desktop.

use crate::{SpheradianRenderer, WindowId};
use spheradian_core::desktop::Size;
use spheradian_core::planisphere::{FlatCardRect, FlatView};

/// Part of the screen that a new application window takes.
const NEW_WINDOW: (f32, f32) = (0.66, 0.72);
/// Size of the windows of the built-in demo.
const DEMO_WINDOW: Size = Size {
    width: 520.0,
    height: 340.0,
};

impl SpheradianRenderer {
    /// Places new windows, and returns the cards of all shown ones, the front one first.
    pub fn arrange_flat_desktop(&mut self) -> Vec<FlatCardRect> {
        let scale_factor = self.window.scale_factor();
        let screen = self.window.inner_size().to_logical::<f32>(scale_factor);
        self.desktop.set_screen(Size {
            width: screen.width,
            height: screen.height,
        });
        let shown = self
            .windows
            .iter()
            .filter(|entry| entry.win.galaxy == self.current_galaxy);
        let shown: Vec<_> = shown
            .map(|entry| (WindowId(entry.win.id as u64), entry.is_client()))
            .collect();
        let ids: Vec<WindowId> = shown.iter().map(|(id, _)| *id).collect();
        for (id, is_client) in shown {
            let size = if is_client {
                Size {
                    width: screen.width * NEW_WINDOW.0,
                    height: screen.height * NEW_WINDOW.1,
                }
            } else {
                DEMO_WINDOW
            };
            self.desktop.open(id, size, &ids);
        }

        #[cfg(not(target_arch = "wasm32"))]
        let maximized = self.maximized_windows();
        #[cfg(target_arch = "wasm32")]
        let maximized: Vec<WindowId> = Vec::new();
        let view = FlatView {
            aspect: self.camera.aspect,
            fov_y: self.camera.base_fov_y_radians,
        };
        let full = self.desktop.screen();
        let front_first = self.focus_history.ordered_visible(&ids).into_iter();
        front_first
            .enumerate()
            .filter_map(|(order, id)| {
                let rect = if maximized.contains(&id) {
                    full
                } else {
                    self.desktop.window(id)?
                };
                Some(view.card(id, rect, full, order))
            })
            .collect()
    }
}
