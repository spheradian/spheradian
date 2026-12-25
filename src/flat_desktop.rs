//! Puts the windows of the current workspace on the flat desktop.

use crate::menu_bar;
use crate::window_frame::Frame;
use crate::{PresentationMode, SpheradianRenderer, WindowId, WindowRenderEntry};
use spheradian_core::desktop::{Rect, Size};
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
        let full = Rect {
            x: 0.0,
            y: 0.0,
            width: screen.width,
            height: screen.height,
        };
        self.desktop.set_area(Rect {
            y: menu_bar::HEIGHT,
            height: (screen.height - menu_bar::HEIGHT).max(0.0),
            ..full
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
        let area = self.desktop.area();
        let front_first = self.focus_history.ordered_visible(&ids).into_iter();
        front_first
            .enumerate()
            .filter_map(|(order, id)| {
                let rect = if maximized.contains(&id) {
                    area
                } else {
                    self.desktop.window(id)?
                };
                Some(view.card(id, rect, full, order))
            })
            .collect()
    }

    /// Draws the bars above the windows.
    pub fn draw_bars(&self, rpass: &mut wgpu::RenderPass<'_>) {
        if let Some(bar) = self.menu_bar.painted() {
            self.bars.draw(rpass, bar, self.menu_bar_place());
        }
    }

    /// Handles a press on a bar, and returns whether there was one below the pointer. The
    /// focus stays where it is.
    pub fn press_bar(&self, point: (f32, f32)) -> bool {
        self.presentation_mode == PresentationMode::Planisphere2D
            && self.menu_bar_place().contains(point)
    }

    /// Width and height of a window in logical pixels, if the flat desktop shows it.
    pub fn flat_size(&self, entry: &WindowRenderEntry) -> Option<(f32, f32)> {
        let id = WindowId(entry.win.id as u64);
        let card = self.planisphere_cards.iter().find(|card| card.id == id)?;
        let scale_factor = self.window.scale_factor();
        let screen = self.window.inner_size().to_logical::<f32>(scale_factor);
        Some(card.screen_size(screen.height, self.camera.base_fov_y_radians))
    }

    /// The frame that the compositor draws around a window now.
    pub fn frame_of(&self, entry: &WindowRenderEntry) -> Frame {
        self.flat_size(entry)
            .map_or(Frame::SPHERE, Frame::of_flat_window)
    }
}
