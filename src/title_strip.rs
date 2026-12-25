//! The strip at the top of every flat window: the badge of its trust domain and its title.
//!
//! Only the text is painted here. The shader adds the colours, so the colour of the domain
//! has one source.

use crate::security::TrustDomain;
use crate::text::{Painting, TextPainter, UiFont, FULL};
use crate::window_frame;

/// Width of the painted strip in logical pixels. The part that a window has no room for is
/// not shown, so resizing does not paint again.
pub const WIDTH: f32 = 1024.0;
const FONT_SIZE: f32 = 15.0;
/// Space before and after the badge and before the title.
const GAP: f32 = 8.0;

/// Height of a painted strip in pixels.
#[cfg(not(target_arch = "wasm32"))]
pub fn height(scale: f32) -> u32 {
    (window_frame::TOP * scale).round().max(1.0) as u32
}

/// Paints the badge and the title into a strip of `width` pixels, for a screen with this scale
/// factor. The title ends where the last `reserved` pixels start. Also returns the width of the badge, whose pixels are marked.
pub fn paint(
    font: &UiFont,
    title: &str,
    domain: TrustDomain,
    (width, reserved): (f32, f32),
    scale: f32,
) -> (Painting, usize) {
    let mut painting = Painting::new(width, window_frame::TOP * scale);
    let (size, gap) = (FONT_SIZE * scale, GAP * scale);
    let badge = format!("{} {}", domain.motif(), domain.badge_label());
    let end = painting.width as f32;
    let badge_width = (painting.text(font, &badge, gap..end, size) + gap).ceil();
    painting.mark(0..badge_width as usize, 0..painting.height, FULL);
    painting.text(font, title, badge_width + gap..end - reserved, size);
    (painting, badge_width as usize)
}

/// The strip of one window, on the GPU.
pub struct TitleStrip {
    pub bind_group: wgpu::BindGroup,
    title: String,
    domain: TrustDomain,
    scale: f32,
}

impl TitleStrip {
    pub fn new(
        painter: &TextPainter,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        title: &str,
        domain: TrustDomain,
        scale: f32,
    ) -> Self {
        // A larger scale only blurs the text, and keeps the texture below every GPU's limit.
        let sharp = scale.clamp(0.5, 2.0);
        let (painting, _) = paint(&painter.font, title, domain, (WIDTH * sharp, 0.0), sharp);
        Self {
            bind_group: painter.upload(device, queue, &painting),
            title: title.to_string(),
            domain,
            scale,
        }
    }

    /// Whether the strip still says the right thing at the right size.
    pub fn shows(&self, title: &str, domain: TrustDomain, scale: f32) -> bool {
        self.title == title && self.domain == domain && self.scale == scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;
    use crate::window_drag::MIN_WINDOW;
    use ab_glyph::Font;

    const DOMAINS: [TrustDomain; 5] = [
        TrustDomain::DisposableRed,
        TrustDomain::UntrustedNet,
        TrustDomain::IsolatedApp,
        TrustDomain::TrustedWork,
        TrustDomain::CoreVault,
    ];

    fn painted(title: &str, domain: TrustDomain, scale: f32) -> (Painting, usize) {
        let font = load_font().expect("the font");
        paint(&font, title, domain, (WIDTH * scale, 0.0), scale)
    }

    #[test]
    fn title_never_reaches_the_badge() {
        let badge_of = |title| {
            let (painting, badge) = painted(title, TrustDomain::DisposableRed, 1.0);
            painting.split(badge).0
        };
        let plain = badge_of("");
        // A combining mark and a letter that reach to the left of where they start.
        for title in ["\u{300}\u{338}a", "jjj", &"W".repeat(500)] {
            assert!(badge_of(title) == plain, "{title:?} changed the badge");
        }
    }

    #[test]
    fn title_is_painted_next_to_the_badge() {
        let ink = |title| {
            let (painting, badge) = painted(title, TrustDomain::TrustedWork, 1.0);
            let (_, bytes) = painting.split(badge);
            bytes.iter().map(|byte| u32::from(*byte)).sum::<u32>()
        };
        assert_eq!(ink(""), 0);
        assert!(ink("foot") > 0);
        assert!(ink("foot foot") > ink("foot"));
    }

    #[test]
    fn badges_differ_without_their_colours() {
        let font = load_font().expect("the font");
        for (index, domain) in DOMAINS.iter().enumerate() {
            assert_ne!(font.glyph_id(domain.motif()).0, 0, "{domain} has no glyph");
            for other in &DOMAINS[index + 1..] {
                assert_ne!(domain.motif(), other.motif());
                assert!(painted("", *domain, 1.0).0.pixels != painted("", *other, 1.0).0.pixels);
            }
        }
    }

    #[test]
    fn smallest_window_has_room_for_every_badge() {
        for domain in DOMAINS {
            let width = painted("", domain, 1.0).1 as f32;
            assert!(width <= MIN_WINDOW.width, "{domain} needs {width}");
        }
    }

    #[test]
    fn strip_grows_with_the_scale_of_the_screen() {
        let size = |scale| {
            let (painting, _) = painted("foot", TrustDomain::IsolatedApp, scale);
            (painting.width, painting.height)
        };
        assert_eq!(size(1.0), (1024, 24));
        assert_eq!(size(1.5), (1536, 36));
    }
}
