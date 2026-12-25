//! The buttons at the right end of a title strip.

use crate::text::Painting;
use std::ops::Range;

/// Width of one button in logical pixels.
const WIDTH: f32 = 32.0;
/// Half the width of a symbol, and half the thickness of its lines.
const SYMBOL: f32 = 4.5;
const PEN: f32 = 0.6;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Button {
    Maximize,
    Close,
}

/// From left to right.
const BUTTONS: [Button; 2] = [Button::Maximize, Button::Close];

/// The columns that all buttons take in a strip of this width, in pixels.
pub fn columns(width: usize, scale: f32) -> Range<usize> {
    let all = BUTTONS.len() * button_width(scale);
    width.saturating_sub(all)..width
}

fn button_width(scale: f32) -> usize {
    (WIDTH * scale).round() as usize
}

/// The button at this distance from the right end of the strip, in logical pixels.
pub fn at(from_right: f32) -> Option<Button> {
    let button = (from_right.max(0.0) / WIDTH) as usize;
    BUTTONS.into_iter().rev().nth(button)
}

impl Button {
    /// Distance of a point from the lines of the symbol, whose middle is at zero.
    fn distance(self, x: f32, y: f32) -> f32 {
        let (x, y) = (x.abs(), y.abs());
        match self {
            Self::Maximize => (x.max(y) - SYMBOL).abs(),
            Self::Close => {
                let along = ((x + y) / 2.0).min(SYMBOL);
                (x - along).hypot(y - along)
            }
        }
    }
}

/// Paints the symbols of the buttons in `columns`.
pub fn paint(painting: &mut Painting, columns: Range<usize>, scale: f32) {
    let width = button_width(scale);
    let middle = painting.height as f32 / 2.0;
    for (button, start) in BUTTONS.into_iter().zip(columns.step_by(width.max(1))) {
        let center = start as f32 + width as f32 / 2.0;
        for column in start..start + width {
            for row in 0..painting.height {
                let (x, y) = (column as f32 + 0.5, row as f32 + 0.5);
                let distance = button.distance((x - center) / scale, (y - middle) / scale);
                let ink = ((PEN - distance) * scale + 0.5).clamp(0.0, 1.0);
                painting.ink(column as f32, row as f32, ink);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(painting: &Painting, x: usize, y: usize) -> u8 {
        painting.pixels[(y * painting.width + x) * 2]
    }

    #[test]
    fn symbols_are_a_square_and_a_cross() {
        let mut painting = Painting::new(200.0, 24.0);
        let place = columns(200, 1.0);
        assert_eq!(place, 136..200);
        paint(&mut painting, place, 1.0);
        let (square, cross) = (152, 184);
        assert_eq!(ink(&painting, square, 12), 0);
        assert!(ink(&painting, square + 4, 12) > 100);
        assert!(ink(&painting, cross, 12) > 100);
        assert_eq!(ink(&painting, cross + 4, 12), 0);
        assert!(ink(&painting, cross + 3, 15) > 100);
    }

    #[test]
    fn nothing_is_painted_outside_of_the_buttons() {
        for scale in [1.0, 1.5, 2.0] {
            let mut painting = Painting::new(400.0 * scale, 24.0 * scale);
            let place = columns(painting.width, scale);
            paint(&mut painting, place.clone(), scale);
            let (left, _) = painting.split(place.start);
            assert!(left.iter().all(|byte| *byte == 0));
        }
    }
}
