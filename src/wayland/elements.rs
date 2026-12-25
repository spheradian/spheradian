//! The surfaces of a window, ready to be drawn by Smithay without a copy on the CPU.
//!
//! Every surface is cut at the edges of its window, so nothing a client draws can reach the
//! frame, the bars or another window.

use super::popups::crop;
use super::{toplevel_title, WaylandServer};
use smithay::backend::renderer::element::surface::{
    render_elements_from_surface_tree, WaylandSurfaceRenderElement,
};
use smithay::backend::renderer::element::utils::{CropRenderElement, RescaleRenderElement};
use smithay::backend::renderer::element::{Element, Kind};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::utils::{Logical, Physical, Point, Rectangle, Scale};

type Surface = WaylandSurfaceRenderElement<GlesRenderer>;
type Cut<E> = CropRenderElement<RescaleRenderElement<E>>;
pub type ClientElement = Cut<Surface>;

impl WaylandServer {
    /// The title of a window, made safe to show next to its badge.
    pub fn title(&self, id: u64) -> Option<String> {
        let surface = self.state.surface_by_id(id)?;
        Some(toplevel_title(&surface))
    }

    /// The pictures of a window and its menus, the front one first. `room` is the place of
    /// the content on the screen, and everything outside of it is cut off.
    pub fn window_elements(
        &self,
        renderer: &mut GlesRenderer,
        id: u64,
        room: Rectangle<i32, Physical>,
        scale: f64,
    ) -> Vec<ClientElement> {
        let Some(window) = self.state.surface_by_id(id) else {
            return Vec::new();
        };
        // Leaves out the shadow around the window, which would push it away from the frame.
        let shown_from = crop(&window).unwrap_or_default().loc;
        let popups = self.state.popups.of_window(&window).into_iter().rev();
        let mut elements = Vec::new();
        for (surface, origin) in popups.chain([(window, Point::<i32, Logical>::default())]) {
            // Placed at a scale of one first, and then scaled away from the corner of `room`.
            let at = room.loc + (origin - shown_from).to_physical(1);
            let surfaces: Vec<Surface> = render_elements_from_surface_tree(
                renderer,
                &surface,
                at,
                1.0,
                1.0,
                Kind::Unspecified,
            );
            let cut = surfaces
                .into_iter()
                .filter_map(|surface| cut(surface, room, scale));
            elements.extend(cut);
        }
        elements
    }
}

/// Scales an element away from the corner of `room`, and leaves only what lies in `room`.
fn cut<E: Element>(element: E, room: Rectangle<i32, Physical>, scale: f64) -> Option<Cut<E>> {
    let scaled = RescaleRenderElement::from_element(element, room.loc, Scale::from(scale));
    CropRenderElement::from_element(scaled, 1.0, room)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::backend::renderer::element::solid::SolidColorRenderElement;
    use smithay::backend::renderer::element::Id;
    use smithay::backend::renderer::utils::CommitCounter;

    fn shown(x: i32, y: i32, size: (i32, i32), scale: f64) -> Option<Rectangle<i32, Physical>> {
        let place = Rectangle::new((x, y).into(), size.into());
        let commit = CommitCounter::default();
        let color = [1.0; 4];
        let element =
            SolidColorRenderElement::new(Id::new(), place, commit, color, Kind::Unspecified);
        let room = Rectangle::new((100, 200).into(), (300, 150).into());
        cut(element, room, scale).map(|element| element.geometry(1.0.into()))
    }

    #[test]
    fn clients_draw_only_inside_their_window() {
        let room = Rectangle::new((100, 200).into(), (300, 150).into());
        for scale in [1.0, 1.5, 2.0] {
            assert_eq!(shown(-500, -500, (5000, 5000), scale), Some(room));
        }
        // A subsurface that lies on the title of its window.
        assert_eq!(shown(100, 176, (300, 24), 1.0), None);
        let partly = Rectangle::new((100, 200).into(), (50, 6).into());
        assert_eq!(shown(100, 176, (50, 30), 1.0), Some(partly));
    }

    #[test]
    fn surfaces_grow_away_from_the_corner_of_their_window() {
        let expected = Rectangle::new((120, 240).into(), (60, 40).into());
        assert_eq!(shown(110, 220, (30, 20), 2.0), Some(expected));
    }
}
