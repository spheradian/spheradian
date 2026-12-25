//! The colours of the desktop (ADR-019 §5.6). Only trust domains are coloured.

use smithay::backend::renderer::Color32F;

pub type Rgb = [u8; 3];

pub const BACKGROUND: Rgb = [0x05, 0x08, 0x10];
pub const PLATE: Rgb = [0x14, 0x1B, 0x2D];
pub const INK: Rgb = [0xE8, 0xED, 0xF5];

/// The colour as Smithay takes it.
pub fn solid([r, g, b]: Rgb) -> Color32F {
    let part = |channel| f32::from(channel) / 255.0;
    Color32F::new(part(r), part(g), part(b), 1.0)
}
