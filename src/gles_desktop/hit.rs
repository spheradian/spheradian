//! Which part of a window lies at a point.

use super::buttons::{self, Button};
use super::frame::content_place;
use spheradian_core::desktop::Rect;

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Part {
    /// The client's part, and the point as seen from its corner.
    Content((f32, f32)),
    Button(Button),
    /// The title strip and the line around the window.
    Frame,
}

/// What a point of this window belongs to. `None` if the point lies outside. All measures are
/// logical pixels.
pub fn part(window: Rect, has_buttons: bool, (x, y): (f32, f32)) -> Option<Part> {
    if !contains(window, (x, y)) {
        return None;
    }
    let content = content_place(window);
    if contains(content, (x, y)) {
        return Some(Part::Content((x - content.x, y - content.y)));
    }
    let on_strip = y < content.y;
    let button = buttons::at(content.x + content.width - x).filter(|_| on_strip && has_buttons);
    Some(button.map_or(Part::Frame, Part::Button))
}

fn contains(place: Rect, (x, y): (f32, f32)) -> bool {
    (place.x..place.x + place.width).contains(&x) && (place.y..place.y + place.height).contains(&y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect {
        x: 100.0,
        y: 50.0,
        width: 400.0,
        height: 300.0,
    };

    #[test]
    fn content_starts_below_the_strip_and_inside_the_line() {
        let at = |x, y| part(WINDOW, true, (x, y));
        assert_eq!(at(101.0, 75.0), Some(Part::Content((0.0, 0.0))));
        assert_eq!(at(111.0, 95.0), Some(Part::Content((10.0, 20.0))));
        assert_eq!(at(200.0, 74.0), Some(Part::Frame));
        assert_eq!(at(100.5, 200.0), Some(Part::Frame));
        assert_eq!(at(99.0, 200.0), None);
        assert_eq!(at(500.0, 200.0), None);
    }

    #[test]
    fn buttons_are_at_the_right_end_of_the_strip() {
        let at = |x, y| part(WINDOW, true, (x, y));
        assert_eq!(at(498.0, 51.0), Some(Part::Button(Button::Close)));
        assert_eq!(at(470.0, 60.0), Some(Part::Button(Button::Close)));
        assert_eq!(at(460.0, 60.0), Some(Part::Button(Button::Maximize)));
        assert_eq!(at(430.0, 60.0), Some(Part::Frame));
        assert_eq!(part(WINDOW, false, (490.0, 60.0)), Some(Part::Frame));
    }
}
