//! The bar at the top of the flat desktop: the menu, the current workspace and the local time.

use crate::security::TrustDomain;
use crate::taskbar::item_mark;
use crate::text::{text_width, Painting, UiFont};
use std::ops::Range;

/// Height of the bar in logical pixels.
pub const HEIGHT: f32 = 28.0;
const FONT_SIZE: f32 = 16.0;
/// Space between the text and the ends of the bar.
const GAP: f32 = 12.0;

/// What the bar says, and for which screen it was painted.
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub workspace: String,
    /// The badge of the window with the keyboard, while its own strip may be hidden.
    pub badge: Option<TrustDomain>,
    /// The item that opens the menu.
    pub menu: &'static str,
    pub clock: String,
    /// Width of the screen in pixels.
    pub width: u32,
    pub scale: f32,
}

pub fn paint(font: &UiFont, content: &Content) -> Painting {
    let scale = content.scale;
    let mut painting = Painting::new(content.width as f32, HEIGHT * scale);
    let (size, gap) = (FONT_SIZE * scale, GAP * scale);
    let end = content.width as f32;
    let clock = (end - gap - text_width(font, &content.clock, size)).max(0.0);
    let room = (clock - gap).max(0.0);
    let menu = menu_place(font, content);
    painting.text(font, content.menu, gap..menu.end.min(room), size);
    let after = painting.text(font, &content.workspace, menu.end + gap..room, size);
    if let Some(domain) = content.badge {
        let badge = format!("{} {}", domain.motif(), domain.badge_label());
        let start = after + 2.0 * gap;
        let after = painting.text(font, &badge, start..room, size);
        let columns = start as usize..after.min(room).ceil() as usize;
        painting.mark(columns, 0..painting.height, item_mark(false, Some(domain)));
    }
    painting.text(font, &content.clock, clock..end, size);
    painting
}

/// The columns of the item that opens the menu, with the space around it, in pixels.
pub fn menu_place(font: &UiFont, content: &Content) -> Range<f32> {
    let (size, gap) = (FONT_SIZE * content.scale, GAP * content.scale);
    0.0..text_width(font, content.menu, size) + 2.0 * gap
}

fn clock(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

pub fn local_clock() -> String {
    let now = jiff::ZonedDateTime::now();
    clock(
        now.hour().unsigned_abs().into(),
        now.minute().unsigned_abs().into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;

    fn painted(workspace: &str, clock: &str) -> Painting {
        let content = Content {
            workspace: workspace.to_string(),
            badge: None,
            menu: "",
            clock: clock.to_string(),
            width: 1000,
            scale: 1.0,
        };
        paint(&load_font().expect("the font"), &content)
    }

    #[test]
    fn badge_is_marked_with_its_domain_and_never_reaches_the_clock() {
        let font = load_font().expect("the font");
        let domain = TrustDomain::NoIsolation;
        for width in [120, 1000] {
            let content = Content {
                workspace: "Prime".to_string(),
                badge: Some(domain),
                menu: "Menu",
                clock: "23:59".to_string(),
                width,
                scale: 1.0,
            };
            let clock = text_width(&font, &content.clock, FONT_SIZE);
            let clock = (width as f32 - GAP - clock) as usize;
            let painting = paint(&font, &content);
            let (pixels, _) = painting.pixels.as_chunks::<2>();
            let row = || pixels[..painting.width].iter().map(|[_, mark]| *mark);
            let marked = row().filter(|mark| *mark == item_mark(false, Some(domain)));
            assert_eq!(marked.count() > 0, width == 1000);
            assert!(row().skip(clock).all(|mark| mark == 0));
        }
    }

    #[test]
    fn menu_is_painted_where_it_can_be_pressed() {
        let font = load_font().expect("the font");
        let content = Content {
            workspace: String::new(),
            badge: None,
            menu: "Menu",
            clock: String::new(),
            width: 1000,
            scale: 1.0,
        };
        let place = menu_place(&font, &content);
        assert_eq!(place.start, 0.0, "the corner of the screen is easy to hit");
        let (left, right) = paint(&font, &content).split(place.end as usize);
        let has_ink = |bytes: &[u8]| bytes.iter().any(|byte| *byte > 0);
        assert!(has_ink(&left) && !has_ink(&right));
    }

    #[test]
    fn clock_has_two_digits_for_hours_and_minutes() {
        assert_eq!(clock(7, 5), "07:05");
        assert_eq!(clock(23, 59), "23:59");
    }

    #[test]
    fn workspace_is_on_the_left_and_the_clock_on_the_right() {
        let has_ink = |bytes: &[u8]| bytes.iter().any(|byte| *byte > 0);
        let (left, right) = painted("Prime", "").split(500);
        assert!(has_ink(&left) && !has_ink(&right));
        let (left, right) = painted("", "23:59").split(900);
        assert!(!has_ink(&left) && has_ink(&right));
        let (_, margin) = painted("", "23:59").split(1000 - GAP as usize + 1);
        assert!(!has_ink(&margin), "the clock leaves its margin free");
    }
}
