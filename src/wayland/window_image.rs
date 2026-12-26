//! What a window shows, as one image, so that tests can look at its pixels without a GPU.

use super::flatten::{flatten, surface_layers};
use super::image::Image;
use super::popups::crop;
use super::WaylandServer;
use smithay::utils::{Logical, Point};

impl WaylandServer {
    /// The window with its menus, cut like [`Self::window_elements`] cuts it. `None` before
    /// the client drew something.
    pub fn window_image(&mut self, id: u64) -> Option<Image> {
        let root = self.state.surface_by_id(id)?;
        let crop = crop(&root);
        let shown_from = crop.unwrap_or_default().loc;
        let mut layers = surface_layers(&root, Point::<i32, Logical>::default() - shown_from);
        for (popup, origin) in self.state.popups.of_window(&root) {
            layers.extend(surface_layers(&popup, origin - shown_from));
        }
        let size = crop.map(|crop| crop.size);
        flatten(self.state.pixman.as_mut()?, &root, size, &layers)
    }
}
