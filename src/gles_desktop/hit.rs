//! Which part of a window lies at a point. All measures are logical pixels.

use super::buttons::{self, Button};
use super::frame::{Layout, LINE};
use spheradian_core::desktop::{Edges, Rect};

/// How far outside of a window its edges can still be grabbed. The line alone is too fine.
const GRAB: f32 = 6.0;
/// How far a corner reaches along both of its edges. Dragging it moves both at once.
const CORNER: f32 = 16.0;

#[derive(Copy, Clone)]
pub struct Target {
    pub layout: Layout,
    pub has_buttons: bool,
    pub resizable: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Part {
    /// The client's part, and the point as seen from its corner.
    Content((f32, f32)),
    Button(Button),
    /// The title strip, and the line around a window that cannot be resized.
    Frame,
    /// The line around the window and a bit more, and the edges that move from there.
    Edge(Edges),
}

impl Target {
    /// What this point of the window belongs to. `None` if the window does not reach it.
    pub fn part(&self, (x, y): (f32, f32)) -> Option<Part> {
        let Layout {
            outer,
            content,
            strip,
        } = self.layout;
        if strip.is_some_and(|strip| contains(strip, (x, y))) {
            let from_right = content.x + content.width - x;
            let button = buttons::at(from_right).filter(|_| self.has_buttons);
            return Some(button.map_or(Part::Frame, Part::Button));
        }
        if contains(content, (x, y)) {
            return Some(Part::Content((x - content.x, y - content.y)));
        }
        if self.resizable {
            let reached = contains(grown(outer, GRAB), (x, y));
            return reached.then(|| Part::Edge(self.edges((x, y))));
        }
        contains(outer, (x, y)).then_some(Part::Frame)
    }

    /// The edges at a point on the line or outside of it.
    fn edges(&self, (x, y): (f32, f32)) -> Edges {
        let inside = grown(self.layout.outer, -LINE);
        let corners = grown(self.layout.outer, -CORNER);
        let beside = |at: f32, start: f32, length: f32| (at < start, at >= start + length);
        let on_side = beside(x, inside.x, inside.width) != (false, false);
        let on_end = beside(y, inside.y, inside.height) != (false, false);
        // The last bit of every edge belongs to the corner.
        let columns = if on_end { corners } else { inside };
        let rows = if on_side { corners } else { inside };
        let (left, right) = beside(x, columns.x, columns.width);
        let (top, bottom) = beside(y, rows.y, rows.height);
        Edges {
            left,
            right,
            top,
            bottom,
        }
    }
}

/// The rectangle with this much more on every side.
fn grown(place: Rect, by: f32) -> Rect {
    Rect {
        x: place.x - by,
        y: place.y - by,
        width: place.width + 2.0 * by,
        height: place.height + 2.0 * by,
    }
}

pub fn contains(place: Rect, (x, y): (f32, f32)) -> bool {
    (place.x..place.x + place.width).contains(&x) && (place.y..place.y + place.height).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::super::frame::StripPlace;
    use super::*;

    /// From 100, 50 to 500, 350.
    const PLACE: Rect = Rect {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 300.0,
    };

    fn window(strip: StripPlace) -> Target {
        Target {
            layout: Layout::new(PLACE, strip),
            has_buttons: true,
            resizable: true,
        }
    }

    #[test]
    fn strip_that_appears_above_takes_no_point_from_the_content() {
        let (hidden, above) = (window(StripPlace::Hidden), window(StripPlace::Above));
        assert_eq!(hidden.part((200.0, 40.0)), None);
        assert_eq!(above.part((200.0, 40.0)), Some(Part::Frame));
        assert_eq!(above.part((490.0, 40.0)), Some(Part::Button(Button::Close)));
        for target in [hidden, above] {
            let content = Part::Content((99.0, 0.0));
            assert_eq!(target.part((200.0, 51.0)), Some(content));
        }
        assert!(matches!(above.part((200.0, 22.0)), Some(Part::Edge(edges)) if edges.top));
    }

    #[test]
    fn strip_over_the_content_gets_the_points_that_it_covers() {
        let over = window(StripPlace::Over);
        assert_eq!(over.part((200.0, 60.0)), Some(Part::Frame));
        assert_eq!(over.part((200.0, 75.0)), Some(Part::Content((99.0, 24.0))));
    }

    #[test]
    fn content_starts_below_the_strip_and_inside_the_line() {
        let at = |x, y| window(StripPlace::Inside).part((x, y));
        assert_eq!(at(101.0, 75.0), Some(Part::Content((0.0, 0.0))));
        assert_eq!(at(111.0, 95.0), Some(Part::Content((10.0, 20.0))));
        assert_eq!(at(200.0, 74.0), Some(Part::Frame));
    }

    #[test]
    fn buttons_are_at_the_right_end_of_the_strip() {
        let at = |x, y| window(StripPlace::Inside).part((x, y));
        assert_eq!(at(498.0, 51.0), Some(Part::Button(Button::Close)));
        assert_eq!(at(470.0, 60.0), Some(Part::Button(Button::Close)));
        assert_eq!(at(460.0, 60.0), Some(Part::Button(Button::Maximize)));
        assert_eq!(at(430.0, 60.0), Some(Part::Frame));
        let without = Target {
            has_buttons: false,
            ..window(StripPlace::Inside)
        };
        assert_eq!(without.part((490.0, 60.0)), Some(Part::Frame));
    }

    #[test]
    fn edges_can_be_grabbed_on_the_line_and_a_bit_outside() {
        let edges = |x, y| match window(StripPlace::Inside).part((x, y)) {
            Some(Part::Edge(edges)) => Some((edges.left, edges.right, edges.top, edges.bottom)),
            _ => None,
        };
        for x in [94.0, 100.5] {
            assert_eq!(edges(x, 200.0), Some((true, false, false, false)));
        }
        for x in [499.5, 505.0] {
            assert_eq!(edges(x, 200.0), Some((false, true, false, false)));
        }
        assert_eq!(edges(300.0, 46.0), Some((false, false, true, false)));
        assert_eq!(edges(300.0, 354.0), Some((false, false, false, true)));
        assert_eq!(edges(490.0, 354.0), Some((false, true, false, true)));
        assert_eq!(edges(504.0, 340.0), Some((false, true, false, true)));
        assert_eq!(edges(95.0, 60.0), Some((true, false, true, false)));
        for outside in [(93.0, 200.0), (506.0, 200.0), (300.0, 356.0)] {
            assert_eq!(
                window(StripPlace::Inside).part(outside),
                None,
                "{outside:?}"
            );
        }
    }

    #[test]
    fn maximized_window_has_no_edges_to_grab() {
        let maximized = Target {
            resizable: false,
            ..window(StripPlace::Inside)
        };
        assert_eq!(maximized.part((100.5, 200.0)), Some(Part::Frame));
        assert_eq!(maximized.part((97.0, 200.0)), None);
    }
}
