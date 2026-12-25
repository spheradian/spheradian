//! The bar at the top of the flat desktop: the current workspace and the local time.

use crate::bar::BarPlace;
use crate::security::TrustDomain;
use crate::taskbar::item_mark;
use crate::text::{text_width, Painting, UiFont};
use crate::{PresentationMode, SpheradianRenderer};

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
    let clock = end - gap - text_width(font, &content.clock, size);
    let free = (clock - gap).max(0.0);
    let after = painting.text(font, &content.workspace, gap..free, size);
    if let Some(domain) = content.badge {
        let badge = format!("{} {}", domain.motif(), domain.badge_label());
        let start = after + 2.0 * gap;
        let after = painting.text(font, &badge, start..free, size);
        let columns = start as usize..after.min(free).ceil() as usize;
        painting.mark(columns, 0..painting.height, item_mark(false, Some(domain)));
    }
    painting.text(font, &content.clock, clock.max(0.0)..end, size);
    painting
}

fn clock(hour: u32, minute: u32) -> String {
    format!("{hour:02}:{minute:02}")
}

#[cfg(not(target_arch = "wasm32"))]
pub fn local_clock() -> String {
    let now = jiff::ZonedDateTime::now();
    clock(
        now.hour().unsigned_abs().into(),
        now.minute().unsigned_abs().into(),
    )
}

#[cfg(target_arch = "wasm32")]
pub fn local_clock() -> String {
    let now = js_sys::Date::new_0();
    clock(now.get_hours(), now.get_minutes())
}

/// What the bar shows now, if it was painted already.
#[derive(Default)]
pub struct MenuBar {
    shown: Option<(Content, wgpu::BindGroup)>,
}

impl MenuBar {
    pub fn painted(&self) -> Option<&wgpu::BindGroup> {
        self.shown.as_ref().map(|(_, bind_group)| bind_group)
    }
}

impl SpheradianRenderer {
    pub fn menu_bar_place(&self) -> BarPlace {
        BarPlace {
            top: 0.0,
            width: self.config.width as f32,
            height: (HEIGHT * self.window.scale_factor() as f32).round(),
        }
    }

    fn menu_bar_content(&self) -> Content {
        let workspace = self.galaxies.get(self.current_galaxy);
        Content {
            workspace: workspace.map_or_else(String::new, |galaxy| galaxy.name.clone()),
            badge: None,
            clock: local_clock(),
            width: self.config.width,
            scale: self.window.scale_factor() as f32,
        }
    }

    /// Whether the bar is on the screen and the minute has changed.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn menu_bar_is_late(&self) -> bool {
        let shown = self.menu_bar.shown.as_ref();
        self.presentation_mode == PresentationMode::Planisphere2D
            && shown.is_some_and(|(content, _)| content.clock != local_clock())
    }

    /// Paints the bar again if it no longer says the right thing.
    pub fn refresh_menu_bar(&mut self) {
        if self.presentation_mode != PresentationMode::Planisphere2D {
            return;
        }
        let content = self.menu_bar_content();
        let shown = self.menu_bar.shown.as_ref();
        if shown.is_some_and(|(shown, _)| *shown == content) {
            return;
        }
        let painting = paint(&self.text_painter.font, &content);
        let bind_group = self
            .text_painter
            .upload(&self.device, &self.queue, &painting);
        self.menu_bar.shown = Some((content, bind_group));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;

    fn painted(workspace: &str, clock: &str) -> Painting {
        let content = Content {
            workspace: workspace.to_string(),
            badge: None,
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
                clock: "23:59".to_string(),
                width,
                scale: 1.0,
            };
            let painting = paint(&font, &content);
            let (pixels, _) = painting.pixels.as_chunks::<2>();
            let row = || pixels[..painting.width].iter().map(|[_, mark]| *mark);
            let marked = row().filter(|mark| *mark == item_mark(false, Some(domain)));
            assert_eq!(marked.count() > 0, width == 1000);
            let clock = text_width(&font, &content.clock, FONT_SIZE) + 2.0 * GAP;
            let clock = (width as f32 - clock).ceil() as usize;
            assert!(row().skip(clock).all(|mark| mark == 0));
        }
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
