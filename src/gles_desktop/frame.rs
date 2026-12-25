//! The fine line around a window, and the glow outside of it.

use super::colors::{self, Rgb};
use crate::security::TrustDomain;
use crate::window_frame::TOP;
use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Size};
use spheradian_core::desktop::Rect;

/// Thickness of the line in logical pixels.
pub const LINE: f32 = 1.0;
/// How far the glow reaches, in logical pixels, and how strong it is next to the line.
const REACH: f32 = 14.0;
const STRENGTH: f32 = 0.26;
/// Light of the line around a window without the keyboard.
const DIMMED_LINE: f32 = 0.3;
/// Width of the middle of the glow's picture. The pixel in its middle is stretched along the
/// sides, and the ones next to it keep the corners from blending into them.
const MIDDLE: i32 = 3;

/// Where the title strip of a window is.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StripPlace {
    /// In a row of its own, inside of the window.
    Inside,
    /// Nowhere. The content has all the room.
    Hidden,
    /// Around the top of the window, which grows by the strip. The content stays as it is.
    Above,
    /// On the content, for windows without free room above them.
    Over,
}

/// The parts of a window. The line lies around all of them.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Layout {
    /// The window with its line.
    pub outer: Rect,
    /// The part that the client draws.
    pub content: Rect,
    /// Lies on the content where both overlap.
    pub strip: Option<Rect>,
}

impl Layout {
    pub fn new(window: Rect, strip: StripPlace) -> Self {
        let left = |size: f32, frame: f32| (size - frame).max(1.0);
        let row = if strip == StripPlace::Inside {
            TOP
        } else {
            0.0
        };
        let content = Rect {
            x: window.x + LINE,
            y: window.y + LINE + row,
            width: left(window.width, 2.0 * LINE),
            height: left(window.height, 2.0 * LINE + row),
        };
        let above = if strip == StripPlace::Above { TOP } else { 0.0 };
        let outer = Rect {
            y: window.y - above,
            height: window.height + above,
            ..window
        };
        let strip = (strip != StripPlace::Hidden).then_some(Rect {
            y: outer.y + LINE,
            height: TOP,
            ..content
        });
        Self {
            outer,
            content,
            strip,
        }
    }
}

/// Size of a window whose content has this size, with or without a row for the strip.
pub fn framed_size((width, height): (f32, f32), has_row: bool) -> (f32, f32) {
    let row = if has_row { TOP } else { 0.0 };
    (width + 2.0 * LINE, height + 2.0 * LINE + row)
}

pub fn line_color(domain: TrustDomain, focused: bool) -> Rgb {
    colors::domain(domain, if focused { 1.0 } else { DIMMED_LINE })
}

/// The glow of a window. It is one small picture for windows of every size: its corners are
/// shown as they are, and its sides are stretched.
#[derive(Clone, Debug, PartialEq)]
pub struct Glow {
    pub domain: TrustDomain,
    pub scale: f32,
}

/// A part of the glow's picture, and where it is shown.
pub struct Part {
    pub source: Rectangle<f64, Logical>,
    pub place: Rectangle<i32, Physical>,
}

impl Glow {
    fn reach(&self) -> i32 {
        (REACH * self.scale).round().max(1.0) as i32
    }

    pub fn size(&self) -> Size<i32, Buffer> {
        let side = 2 * self.reach() + MIDDLE;
        (side, side).into()
    }

    /// The picture as RGBA pixels. Smithay wants the colours multiplied by the alpha.
    pub fn pixels(&self) -> Vec<u8> {
        let (reach, side) = (self.reach(), self.size().w);
        let color = colors::domain(self.domain, 1.0);
        // How far a pixel is from the window, along one axis.
        let away = |at: i32| (reach - at).max(at - (reach + MIDDLE - 1)).max(0) as f32;
        let pixel = |x: i32, y: i32| {
            let distance = away(x).hypot(away(y)) / (reach + 1) as f32;
            let alpha = STRENGTH * (1.0 - distance).max(0.0).powi(2);
            let part = |channel: u8| (f32::from(channel) * alpha).round() as u8;
            let [r, g, b] = color;
            [part(r), part(g), part(b), part(255)]
        };
        (0..side)
            .flat_map(|y| (0..side).flat_map(move |x| pixel(x, y)))
            .collect()
    }

    /// The four corners and the four sides around a window. None of them lies on it.
    pub fn parts(&self, window: Rectangle<i32, Physical>) -> Vec<Part> {
        let reach = self.reach();
        // Where the parts start and how long they are: in the picture, and on the screen.
        let axis = |start: i32, length: i32| {
            [
                ((0, reach), (start - reach, reach)),
                ((reach + MIDDLE / 2, 1), (start, length)),
                ((reach + MIDDLE, reach), (start + length, reach)),
            ]
        };
        let columns = axis(window.loc.x, window.size.w);
        let rows = axis(window.loc.y, window.size.h);
        let mut parts = Vec::new();
        for (row, (from_y, to_y)) in rows.into_iter().enumerate() {
            for (column, (from_x, to_x)) in columns.into_iter().enumerate() {
                if (row, column) == (1, 1) {
                    continue;
                }
                let source = Rectangle::<i32, Logical>::new(
                    Point::from((from_x.0, from_y.0)),
                    Size::from((from_x.1, from_y.1)),
                );
                let place = Rectangle::new((to_x.0, to_y.0).into(), (to_x.1, to_y.1).into());
                parts.push(Part {
                    source: source.to_f64(),
                    place,
                });
            }
        }
        parts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Rect = Rect {
        x: 10.0,
        y: 40.0,
        width: 300.0,
        height: 200.0,
    };

    fn glow(scale: f32) -> Glow {
        Glow {
            domain: TrustDomain::UntrustedNet,
            scale,
        }
    }

    fn alpha(glow: &Glow, x: i32, y: i32) -> u8 {
        glow.pixels()[((y * glow.size().w + x) * 4 + 3) as usize]
    }

    #[test]
    fn line_and_strip_are_all_that_surrounds_the_content() {
        let layout = Layout::new(WINDOW, StripPlace::Inside);
        let content = layout.content;
        assert_eq!((content.x, content.y), (11.0, 65.0));
        assert_eq!((content.width, content.height), (298.0, 174.0));
        assert_eq!(framed_size((298.0, 174.0), true), (300.0, 200.0));
        assert_eq!(layout.outer, WINDOW);
        let strip = layout.strip.expect("a strip");
        assert_eq!((strip.y, strip.y + strip.height), (41.0, content.y));
    }

    #[test]
    fn hidden_strip_leaves_its_row_to_the_content() {
        let layout = Layout::new(WINDOW, StripPlace::Hidden);
        let content = layout.content;
        assert_eq!((content.y, content.height), (41.0, 198.0));
        assert_eq!(framed_size((298.0, 198.0), false), (300.0, 200.0));
        assert_eq!((layout.outer, layout.strip), (WINDOW, None));
    }

    #[test]
    fn strip_that_appears_never_moves_or_resizes_the_content() {
        let hidden = Layout::new(WINDOW, StripPlace::Hidden);
        let above = Layout::new(WINDOW, StripPlace::Above);
        let over = Layout::new(WINDOW, StripPlace::Over);
        assert_eq!(
            (above.content, over.content),
            (hidden.content, hidden.content)
        );
        let bottom = |place: Rect| place.y + place.height;
        assert_eq!(above.strip.map(bottom), Some(hidden.content.y));
        assert_eq!((above.outer.y, bottom(above.outer)), (16.0, bottom(WINDOW)));
        assert_eq!(over.strip.map(|strip| strip.y), Some(hidden.content.y));
        assert_eq!(over.outer, WINDOW);
    }

    #[test]
    fn glow_surrounds_the_window_and_never_lies_on_it() {
        let window = Rectangle::<i32, Physical>::new((50, 60).into(), (200, 100).into());
        for scale in [1.0, 1.25, 2.0] {
            let glow = glow(scale);
            let reach = glow.reach();
            let parts = glow.parts(window);
            assert_eq!(parts.len(), 8);
            assert!(parts.iter().all(|part| !part.place.overlaps(window)));
            let area = |at: Rectangle<i32, Physical>| at.size.w * at.size.h;
            let covered: i32 = parts.iter().map(|part| area(part.place)).sum();
            let around = (200 + 2 * reach) * (100 + 2 * reach);
            assert_eq!(covered, around - area(window));
        }
    }

    #[test]
    fn glow_fades_away_from_the_window() {
        let glow = glow(1.0);
        let middle = glow.reach() + 1;
        let fade: Vec<_> = (0..glow.reach()).map(|y| alpha(&glow, middle, y)).collect();
        assert!(fade.is_sorted());
        assert!(fade[0] <= 1 && fade[13] > 40 && fade[13] < 80, "{fade:?}");
        assert_eq!(alpha(&glow, 0, 0), 0);
    }

    #[test]
    fn glow_colours_are_never_brighter_than_their_alpha() {
        let pixels = glow(1.0).pixels();
        let (pixels, _) = pixels.as_chunks::<4>();
        assert!(pixels.iter().all(|[r, g, b, a]| r.max(g).max(b) <= a));
    }

    #[test]
    fn window_with_the_keyboard_has_the_brighter_line() {
        let domain = TrustDomain::UntrustedNet;
        let (bright, dim) = (line_color(domain, true), line_color(domain, false));
        assert!(bright.iter().zip(dim).all(|(bright, dim)| *bright > dim));
    }
}
