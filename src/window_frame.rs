//! The coloured frame that the compositor draws around every window.
//!
//! The content of a window lies inside the frame, so neither can cover the other. The shader
//! gets the measures of every frame from here.

use crate::title_strip;
use spheradian_core::desktop::Edges;

/// Thickness of the left, right and bottom frame on the flat desktop, in logical pixels.
pub const EDGE: f32 = 4.0;
/// Thickness of the top frame there, which carries the domain badge and the title.
pub const TOP: f32 = 24.0;
/// How many times the thickness of the frame a corner reaches along each side. Dragging the
/// frame there resizes both sides at once.
const CORNER: f32 = 6.0;

/// Thickness of the frame of one window, as parts of the window's width and height.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Frame {
    side: f32,
    top: f32,
    bottom: f32,
    /// Width of the window as a part of the painted title strip. Zero without a title.
    strip: f32,
}

impl Frame {
    /// The frame on the sphere, which scales windows by their distance.
    pub const SPHERE: Self = Self {
        side: 0.014,
        top: 0.024,
        bottom: 0.014,
        strip: 0.0,
    };

    /// The frame of a window that covers `width` x `height` logical pixels of the flat
    /// desktop. At least half of a tiny window stays free for its content.
    pub fn of_flat_window((width, height): (f32, f32)) -> Self {
        let (width, height) = (width.max(4.0 * EDGE), height.max(2.0 * (TOP + EDGE)));
        Self {
            side: EDGE / width,
            top: TOP / height,
            bottom: EDGE / height,
            strip: width / title_strip::WIDTH,
        }
    }

    /// The measures in the order in which the shader reads them.
    pub fn uniform(self) -> [f32; 4] {
        [self.side, self.top, self.bottom, self.strip]
    }

    /// What dragging the frame at this point does, or `None` on the content. The top frame
    /// moves the window, and the others resize it.
    pub fn drag_edges(self, (u, v): (f32, f32)) -> Option<Edges> {
        if self.content_point((u, v)).is_some() {
            return None;
        }
        if v < self.top {
            return Some(Edges::default());
        }
        let on_side = !(self.side..=1.0 - self.side).contains(&u);
        let on_bottom = v > 1.0 - self.bottom;
        let (corner_width, corner_height) = (CORNER * self.side, CORNER * self.bottom);
        Some(Edges {
            left: u < self.side || (on_bottom && u < corner_width),
            right: u > 1.0 - self.side || (on_bottom && u > 1.0 - corner_width),
            top: false,
            bottom: on_bottom || (on_side && v > 1.0 - corner_height),
        })
    }

    /// Where a point of the window lies on its content, from `0.0` to `1.0` on both axes.
    /// `None` on the frame, which belongs to the compositor.
    pub fn content_point(self, (u, v): (f32, f32)) -> Option<(f32, f32)> {
        let x = (u - self.side) / (1.0 - 2.0 * self.side);
        let y = (v - self.top) / (1.0 - self.top - self.bottom);
        let inside = |at: f32| (0.0..=1.0).contains(&at);
        (inside(x) && inside(y)).then_some((x, y))
    }
}

/// Size of the content of a flat window that covers `width` x `height` with its frame.
#[cfg(not(target_arch = "wasm32"))]
pub fn content_size((width, height): (f32, f32)) -> (f32, f32) {
    let left = |size: f32, frame: f32| (size - frame).max(1.0);
    (left(width, 2.0 * EDGE), left(height, TOP + EDGE))
}

/// Size of a flat window whose content has this size. Undoes [`content_size`].
#[cfg(not(target_arch = "wasm32"))]
pub fn framed_size((width, height): (f32, f32)) -> (f32, f32) {
    (width + 2.0 * EDGE, height + TOP + EDGE)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A window of 1000 x 500 pixels.
    fn frame() -> Frame {
        Frame::of_flat_window((1000.0, 500.0))
    }

    /// The part of that window at this pixel.
    fn at(x: f32, y: f32) -> (f32, f32) {
        (x / 1000.0, y / 500.0)
    }

    #[test]
    fn frame_moves_the_window_at_the_top_and_resizes_it_elsewhere() {
        let edges = |left, right, bottom| {
            Some(Edges {
                left,
                right,
                top: false,
                bottom,
            })
        };
        assert_eq!(frame().drag_edges(at(500.0, 250.0)), None);
        assert_eq!(
            frame().drag_edges(at(500.0, 20.0)),
            edges(false, false, false)
        );
        assert_eq!(
            frame().drag_edges(at(2.0, 250.0)),
            edges(true, false, false)
        );
        assert_eq!(
            frame().drag_edges(at(998.0, 250.0)),
            edges(false, true, false)
        );
        assert_eq!(
            frame().drag_edges(at(500.0, 498.0)),
            edges(false, false, true)
        );
        assert_eq!(
            frame().drag_edges(at(980.0, 498.0)),
            edges(false, true, true)
        );
        assert_eq!(frame().drag_edges(at(2.0, 480.0)), edges(true, false, true));
    }

    #[test]
    fn frame_has_the_same_thickness_on_every_window() {
        for size in [(160.0, 100.0), (640.0, 480.0), (3840.0, 2160.0)] {
            let [side, top, bottom, _] = Frame::of_flat_window(size).uniform();
            assert!((side * size.0 - EDGE).abs() < 1e-3, "{size:?}");
            assert!((top * size.1 - TOP).abs() < 1e-3, "{size:?}");
            assert!((bottom * size.1 - EDGE).abs() < 1e-3, "{size:?}");
        }
    }

    #[test]
    fn tiny_window_still_shows_its_content() {
        for size in [(0.0, 0.0), (5.0, 5.0)] {
            let point = Frame::of_flat_window(size).content_point((0.5, 0.6));
            assert!(point.is_some(), "{size:?}");
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn content_is_smaller_than_its_window_by_the_frame() {
        assert_eq!(content_size((1000.0, 500.0)), (992.0, 472.0));
        assert_eq!(framed_size((992.0, 472.0)), (1000.0, 500.0));
        assert_eq!(content_size((2.0, 2.0)), (1.0, 1.0));
    }

    fn assert_near(actual: Option<(f32, f32)>, expected: (f32, f32)) {
        let (x, y) = actual.expect("a point of the content");
        assert!((x - expected.0).abs() < 1e-3, "{x} is not {}", expected.0);
        assert!((y - expected.1).abs() < 1e-3, "{y} is not {}", expected.1);
    }

    #[test]
    fn content_fills_the_space_inside_the_frame() {
        assert_near(frame().content_point(at(4.01, 24.01)), (0.0, 0.0));
        assert_near(frame().content_point(at(995.99, 495.99)), (1.0, 1.0));
        assert_near(frame().content_point(at(500.0, 260.0)), (0.5, 0.5));
        assert_near(Frame::SPHERE.content_point((0.5, 0.505)), (0.5, 0.5));
    }

    #[test]
    fn frame_is_not_part_of_the_content() {
        for (x, y) in [(3.0, 250.0), (997.0, 250.0), (500.0, 23.0), (500.0, 497.0)] {
            assert_eq!(frame().content_point(at(x, y)), None, "{x}, {y}");
        }
        assert_eq!(Frame::SPHERE.content_point((0.013, 0.5)), None);
    }
}
