//! The strip at the top of every flat window: the badge of its trust domain and its title.
//!
//! Only the text is painted here. The shader adds the colours, so the colour of the domain
//! has one source.

use crate::security::TrustDomain;
use crate::window_frame;
use ab_glyph::{point, Font, FontRef, InvalidFont, ScaleFont};

/// Width of the painted strip in logical pixels. The part that a window has no room for is
/// not shown, so resizing does not paint again.
pub const WIDTH: f32 = 1024.0;
const FONT_SIZE: f32 = 15.0;
/// Space before and after the badge and before the title.
const GAP: f32 = 8.0;
/// The ink, and whether the pixel belongs to the badge.
const BYTES_PER_PIXEL: usize = 2;
const FULL: u8 = 255;

/// How much text covers every pixel, and which pixels belong to the badge.
struct Painting {
    width: usize,
    height: usize,
    /// Two bytes per pixel: how much ink it has, and whether it belongs to the badge.
    pixels: Vec<u8>,
    #[cfg(test)]
    badge_width: usize,
}

impl Painting {
    /// Paints from `left` on, in pixels, and returns where the text ends. Nothing is painted
    /// before `left`, so a title cannot reach the badge.
    fn text(&mut self, font: &FontRef<'_>, text: &str, left: f32, size: f32) -> f32 {
        let scaled = font.as_scaled(size);
        let middle = self.height as f32 / 2.0;
        let baseline = (middle + (scaled.ascent() + scaled.descent()) / 2.0).round();
        let mut x = left;
        let mut previous = None;
        for character in text.chars() {
            let id = font.glyph_id(character);
            x += previous.map_or(0.0, |previous| scaled.kern(previous, id));
            if x >= self.width as f32 {
                break;
            }
            let glyph = id.with_scale_and_position(size, point(x, baseline));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|column, row, ink| {
                    let at_x = bounds.min.x + column as f32;
                    let at_y = bounds.min.y + row as f32;
                    if at_x >= left {
                        self.ink(at_x, at_y, ink);
                    }
                });
            }
            x += scaled.h_advance(id);
            previous = Some(id);
        }
        x
    }

    fn ink(&mut self, x: f32, y: f32, ink: f32) {
        let inside =
            (0.0..self.width as f32).contains(&x) && (0.0..self.height as f32).contains(&y);
        if !inside {
            return;
        }
        let at = (y as usize * self.width + x as usize) * BYTES_PER_PIXEL;
        if let Some(pixel) = self.pixels.get_mut(at) {
            *pixel = pixel.saturating_add((ink * f32::from(FULL)) as u8);
        }
    }
}

/// Paints the badge and the title for a screen with this scale factor.
fn paint(font: &FontRef<'_>, title: &str, domain: TrustDomain, scale: f32) -> Painting {
    let width = (WIDTH * scale).round().max(1.0) as usize;
    let height = (window_frame::TOP * scale).round().max(1.0) as usize;
    let mut painting = Painting {
        width,
        height,
        pixels: vec![0; width * height * BYTES_PER_PIXEL],
        #[cfg(test)]
        badge_width: 0,
    };
    let size = FONT_SIZE * scale;
    let badge = format!("{} {}", domain.motif(), domain.badge_label());
    let end = painting.text(font, &badge, GAP * scale, size) + GAP * scale;
    let badge_width = end.ceil();
    for row in painting.pixels.chunks_exact_mut(width * BYTES_PER_PIXEL) {
        let (pixels, _) = row.as_chunks_mut::<BYTES_PER_PIXEL>();
        for [_, on_badge] in pixels.iter_mut().take(badge_width as usize) {
            *on_badge = FULL;
        }
    }
    painting.text(font, title, badge_width + GAP * scale, size);
    #[cfg(test)]
    {
        painting.badge_width = badge_width as usize;
    }
    painting
}

fn load_font() -> Result<FontRef<'static>, InvalidFont> {
    FontRef::try_from_slice(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))
}

/// Makes the strips of all windows.
pub struct TitleStrips {
    font: FontRef<'static>,
    pub layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// The strip of one window, on the GPU.
pub struct TitleStrip {
    pub bind_group: wgpu::BindGroup,
    title: String,
    domain: TrustDomain,
    scale: f32,
}

impl TitleStrips {
    pub fn new(device: &wgpu::Device) -> Result<Self, InvalidFont> {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = wgpu::BindingType::Texture {
            multisampled: false,
            view_dimension: wgpu::TextureViewDimension::D2,
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
        };
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        Ok(Self {
            font: load_font()?,
            layout: device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Title Strip BindGroupLayout"),
                entries: &[entry(0, texture), entry(1, sampler)],
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Title Strip Sampler"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        })
    }

    pub fn strip(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        title: &str,
        domain: TrustDomain,
        scale: f32,
    ) -> TitleStrip {
        // A larger scale only blurs the text, and keeps the texture below every GPU's limit.
        let painting = paint(&self.font, title, domain, scale.clamp(0.5, 2.0));
        let texture = wgpu::util::DeviceExt::create_texture_with_data(
            device,
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Title Strip"),
                size: wgpu::Extent3d {
                    width: painting.width as u32,
                    height: painting.height as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rg8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &painting.pixels,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Title Strip BindGroup"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        TitleStrip {
            bind_group,
            title: title.to_string(),
            domain,
            scale,
        }
    }
}

impl TitleStrip {
    /// Whether the strip still says the right thing at the right size.
    pub fn shows(&self, title: &str, domain: TrustDomain, scale: f32) -> bool {
        self.title == title && self.domain == domain && self.scale == scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window_drag::MIN_WINDOW;

    const DOMAINS: [TrustDomain; 5] = [
        TrustDomain::DisposableRed,
        TrustDomain::UntrustedNet,
        TrustDomain::IsolatedApp,
        TrustDomain::TrustedWork,
        TrustDomain::CoreVault,
    ];

    fn painted(title: &str, domain: TrustDomain, scale: f32) -> Painting {
        paint(&load_font().expect("the font"), title, domain, scale)
    }

    /// The bytes of the columns on one side of the end of the badge.
    fn part(painting: &Painting, badge: bool) -> Vec<u8> {
        let end = painting.badge_width * BYTES_PER_PIXEL;
        let rows = painting
            .pixels
            .chunks_exact(painting.width * BYTES_PER_PIXEL);
        rows.flat_map(|row| if badge { &row[..end] } else { &row[end..] })
            .copied()
            .collect()
    }

    #[test]
    fn title_never_reaches_the_badge() {
        let plain = part(&painted("", TrustDomain::DisposableRed, 1.0), true);
        // A combining mark and a letter that reach to the left of where they start.
        for title in ["\u{300}\u{338}a", "jjj", &"W".repeat(500)] {
            let badge = part(&painted(title, TrustDomain::DisposableRed, 1.0), true);
            assert!(badge == plain, "{title:?} changed the badge");
        }
    }

    #[test]
    fn title_is_painted_next_to_the_badge() {
        let ink = |title| {
            let bytes = part(&painted(title, TrustDomain::TrustedWork, 1.0), false);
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
                assert!(painted("", *domain, 1.0).pixels != painted("", *other, 1.0).pixels);
            }
        }
    }

    #[test]
    fn smallest_window_has_room_for_every_badge() {
        for domain in DOMAINS {
            let width = painted("", domain, 1.0).badge_width as f32;
            assert!(width <= MIN_WINDOW.width, "{domain} needs {width}");
        }
    }

    #[test]
    fn strip_grows_with_the_scale_of_the_screen() {
        let size = |scale| {
            let painting = painted("foot", TrustDomain::IsolatedApp, scale);
            assert_eq!(
                painting.pixels.len(),
                painting.width * painting.height * BYTES_PER_PIXEL
            );
            (painting.width, painting.height)
        };
        assert_eq!(size(1.0), (1024, 24));
        assert_eq!(size(1.5), (1536, 36));
    }
}
