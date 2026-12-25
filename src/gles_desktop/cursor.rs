//! The cursor: the host's own for the usual shapes, and one drawn here for client images.
//!
//! Smithay does not hand out what winit needs to give the host a new cursor image. It does not
//! tell either that the pointer left, so a drawn cursor then stays where it was last.

use super::hit::Part;
use super::{picture_element, rgba_picture, DesktopElement, GlesDesktop, Picture};
use crate::wayland::cursor::ClientCursor;
use crate::window_drag;
use smithay::backend::renderer::gles::GlesError;
use smithay::utils::{Physical, Point};

#[derive(Default)]
pub struct Cursor {
    shown: ClientCursor,
    /// The picture of a client, and the pixel of it that points.
    drawn: Option<(Picture, Point<i32, Physical>)>,
}

impl GlesDesktop {
    /// Shows what dragging would do here, or the cursor of the client below the pointer.
    pub fn update_cursor(&mut self) {
        let wanted = self.wanted_cursor();
        if self.cursor.shown == wanted {
            return;
        }
        let window = self.backend.window();
        if let ClientCursor::Named(icon) = wanted {
            window.set_cursor(icon);
        }
        window.set_cursor_visible(matches!(wanted, ClientCursor::Named(_)));
        self.cursor.drawn = drawn(&wanted);
        self.cursor.shown = wanted;
        self.changed = true;
    }

    fn wanted_cursor(&self) -> ClientCursor {
        if let Some(drag) = &self.pointer.drag {
            return ClientCursor::Named(window_drag::cursor(drag.edges, true));
        }
        if self.pointer.over.is_some() {
            return self.wayland.cursor().clone();
        }
        match self.below_pointer() {
            Some((_, Part::Edge(edges))) => ClientCursor::Named(window_drag::cursor(edges, false)),
            _ => ClientCursor::default(),
        }
    }

    pub fn draws_cursor(&self) -> bool {
        self.cursor.drawn.is_some()
    }

    /// The cursor of a client that brought its own picture.
    pub fn cursor_element(&mut self) -> Result<Option<DesktopElement>, GlesError> {
        let (Some((picture, hotspot)), Some((x, y))) = (&self.cursor.drawn, self.pointer.at) else {
            return Ok(None);
        };
        let scale = self.backend.scale_factor();
        let pixel = |at: f32| (f64::from(at) * scale).round() as i32;
        let at = Point::from((pixel(x), pixel(y))) - *hotspot;
        picture_element(self.backend.renderer(), picture, at).map(Some)
    }
}

fn drawn(cursor: &ClientCursor) -> Option<(Picture, Point<i32, Physical>)> {
    let ClientCursor::Image { image, hotspot } = cursor else {
        return None;
    };
    let pair = |(x, y)| Some((i32::try_from(x).ok()?, i32::try_from(y).ok()?));
    let size = pair((image.width, image.height))?;
    let picture = rgba_picture(&image.rgba, size.into(), None);
    Some((picture, pair(*hotspot)?.into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wayland::image::Image;

    #[test]
    fn only_client_pictures_are_drawn_here() {
        assert!(drawn(&ClientCursor::default()).is_none());
        assert!(drawn(&ClientCursor::Hidden).is_none());
        let picture = ClientCursor::Image {
            image: Image::transparent(8, 9),
            hotspot: (3, 4),
        };
        let hotspot = drawn(&picture).map(|(_, hotspot)| hotspot);
        assert_eq!(hotspot, Some((3, 4).into()));
    }
}
