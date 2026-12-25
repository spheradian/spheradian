//! The colours of the desktop (ADR-019 §5.6). Only trust domains are coloured.

use crate::security::TrustDomain;
use smithay::backend::renderer::Color32F;

pub type Rgb = [u8; 3];

pub const BACKGROUND: Rgb = [0x05, 0x08, 0x10];
pub const PLATE: Rgb = [0x14, 0x1B, 0x2D];
/// Background of an active item on the taskbar.
pub const ACTIVE: Rgb = [0x28, 0x32, 0x4A];
pub const ACCENT: Rgb = [0xF4, 0xEF, 0xE4];
pub const INK: Rgb = [0xE8, 0xED, 0xF5];
pub const BADGE_INK: Rgb = [0x0B, 0x10, 0x20];

/// The colour of a trust domain with a part of its light. It is defined in linear light.
pub fn domain(domain: TrustDomain, light: f32) -> Rgb {
    domain.border_color_rgb().map(|part| encode(part * light))
}

/// The sRGB value of a part of the full light.
fn encode(light: f32) -> u8 {
    let light = light.clamp(0.0, 1.0);
    let value = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round() as u8
}

/// The colour as Smithay takes it.
pub fn solid([r, g, b]: Rgb) -> Color32F {
    let part = |channel| f32::from(channel) / 255.0;
    Color32F::new(part(r), part(g), part(b), 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_colours_are_encoded_like_the_wgpu_scene_does() {
        assert_eq!(domain(TrustDomain::UntrustedNet, 1.0), [255, 215, 97]);
        assert_eq!((encode(0.0), encode(0.001), encode(2.0)), (0, 3, 255));
    }
}
