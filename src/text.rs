//! Text that the compositor writes itself, on the strips of windows and on its bars.
//!
//! Only the shape of the text is painted here. The shader adds the colours.

use std::ops::Range;

use ab_glyph::{point, Font, FontRef, InvalidFont, ScaleFont};

/// The ink, and a mark whose meaning depends on where the painting is shown.
const BYTES_PER_PIXEL: usize = 2;
pub const FULL: u8 = 255;

pub type UiFont = FontRef<'static>;

/// The font is a part of the program, so text looks the same on every system.
pub fn load_font() -> Result<UiFont, InvalidFont> {
    FontRef::try_from_slice(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))
}

/// How much text covers every pixel, and which pixels are marked.
pub struct Painting {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

impl Painting {
    /// An empty painting of at least one pixel.
    pub fn new(width: f32, height: f32) -> Self {
        let width = width.round().max(1.0) as usize;
        let height = height.round().max(1.0) as usize;
        Self {
            width,
            height,
            pixels: vec![0; width * height * BYTES_PER_PIXEL],
        }
    }

    /// Writes in the middle of the height, from the start of `room` on, in pixels. Returns
    /// where the text ends. Nothing is painted outside of `room`, so a text cannot reach what
    /// is next to it.
    pub fn text(&mut self, font: &UiFont, text: &str, room: Range<f32>, size: f32) -> f32 {
        let scaled = font.as_scaled(size);
        let middle = self.height as f32 / 2.0;
        let baseline = (middle + (scaled.ascent() + scaled.descent()) / 2.0).round();
        let mut x = room.start;
        let mut previous = None;
        for character in text.chars() {
            let id = font.glyph_id(character);
            x += previous.map_or(0.0, |previous| scaled.kern(previous, id));
            if x >= room.end {
                break;
            }
            let glyph = id.with_scale_and_position(size, point(x, baseline));
            if let Some(outline) = font.outline_glyph(glyph) {
                let bounds = outline.px_bounds();
                outline.draw(|column, row, ink| {
                    let at_x = bounds.min.x + column as f32;
                    let at_y = bounds.min.y + row as f32;
                    if room.contains(&at_x) {
                        self.ink(at_x, at_y, ink);
                    }
                });
            }
            x += scaled.h_advance(id);
            previous = Some(id);
        }
        x
    }

    /// Marks a rectangle of pixels. What the mark means is up to the shader.
    pub fn mark(&mut self, columns: Range<usize>, rows: Range<usize>, value: u8) {
        let lines = self.pixels.chunks_exact_mut(self.width * BYTES_PER_PIXEL);
        for line in lines.take(rows.end).skip(rows.start) {
            let (pixels, _) = line.as_chunks_mut::<BYTES_PER_PIXEL>();
            for [_, mark] in pixels.iter_mut().take(columns.end).skip(columns.start) {
                *mark = value;
            }
        }
    }

    /// The painting as opaque RGBA pixels. `colors` gives the background and the text colour
    /// for the mark of a pixel.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn rgba(&self, colors: impl Fn(u8) -> ([u8; 3], [u8; 3])) -> Vec<u8> {
        let (pixels, _) = self.pixels.as_chunks::<BYTES_PER_PIXEL>();
        let colored = pixels.iter().flat_map(|[ink, mark]| {
            let (background, text) = colors(*mark);
            let mix = |channel: usize| {
                let (from, to) = (u32::from(background[channel]), u32::from(text[channel]));
                let (ink, full) = (u32::from(*ink), u32::from(FULL));
                ((from * (full - ink) + to * ink + full / 2) / full) as u8
            };
            [mix(0), mix(1), mix(2), FULL]
        });
        colored.collect()
    }

    /// The bytes of the columns before and after `column`.
    #[cfg(test)]
    pub fn split(&self, column: usize) -> (Vec<u8>, Vec<u8>) {
        let (mut before, mut after) = (Vec::new(), Vec::new());
        for row in self.pixels.chunks_exact(self.width * BYTES_PER_PIXEL) {
            let (left, right) = row.split_at(column * BYTES_PER_PIXEL);
            before.extend_from_slice(left);
            after.extend_from_slice(right);
        }
        (before, after)
    }

    /// Adds ink to the pixel at this point, if there is one.
    pub fn ink(&mut self, x: f32, y: f32, ink: f32) {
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

/// Width of a text in pixels.
pub fn text_width(font: &UiFont, text: &str, size: f32) -> f32 {
    let scaled = font.as_scaled(size);
    let mut previous = None;
    let advances = text.chars().map(|character| {
        let id = font.glyph_id(character);
        let kern = previous.map_or(0.0, |previous| scaled.kern(previous, id));
        previous = Some(id);
        kern + scaled.h_advance(id)
    });
    advances.sum()
}

/// Brings paintings to the GPU.
pub struct TextPainter {
    pub font: UiFont,
    pub layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl TextPainter {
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
                label: Some("Text BindGroupLayout"),
                entries: &[entry(0, texture), entry(1, sampler)],
            }),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Text Sampler"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        })
    }

    pub fn upload(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        painting: &Painting,
    ) -> wgpu::BindGroup {
        let texture = wgpu::util::DeviceExt::create_texture_with_data(
            device,
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Text"),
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
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &painting.pixels,
        );
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Text BindGroup"),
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
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_mixes_the_colours_of_the_mark_by_the_ink() {
        let painting = Painting {
            width: 4,
            height: 1,
            pixels: vec![0, 0, FULL, 0, 128, 0, FULL, 7],
        };
        let rgba = painting.rgba(|mark| match mark {
            7 => ([0; 3], [1, 2, 3]),
            _ => ([0, 100, 200], [200, 100, 0]),
        });
        let expected = [
            [0, 100, 200, 255],
            [200, 100, 0, 255],
            [100, 100, 100, 255],
            [1, 2, 3, 255],
        ];
        assert_eq!(rgba, expected.concat());
    }
}
