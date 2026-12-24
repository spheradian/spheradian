//! A plain RGBA image and the one operation the scene needs: drawing one over another.

/// Tightly packed RGBA with premultiplied alpha, as Wayland clients deliver it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    pub fn transparent(width: u32, height: u32) -> Self {
        let len = width as usize * height as usize * 4;
        Self {
            width,
            height,
            rgba: vec![0; len],
        }
    }

    /// Draws `layer` over this image with its top-left corner at `x`, `y`. Whatever falls
    /// outside this image is cut off.
    pub fn draw_over(&mut self, layer: &Self, x: i32, y: i32) {
        let Some((columns, source_x)) = visible_span(x, layer.width, self.width) else {
            return;
        };
        let Some((rows, source_y)) = visible_span(y, layer.height, self.height) else {
            return;
        };
        for (row, target_y) in rows.enumerate() {
            let source = layer.row(source_y + row, source_x, columns.len());
            let target = self.row_mut(target_y, columns.start, columns.len());
            for (below, above) in target
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(source.as_chunks::<4>().0)
            {
                blend_pixel(below, above);
            }
        }
    }

    fn row(&self, y: usize, x: usize, len: usize) -> &[u8] {
        let start = (y * self.width as usize + x) * 4;
        &self.rgba[start..start + len * 4]
    }

    fn row_mut(&mut self, y: usize, x: usize, len: usize) -> &mut [u8] {
        let start = (y * self.width as usize + x) * 4;
        &mut self.rgba[start..start + len * 4]
    }
}

/// The part of a layer that lies inside the target on one axis: the target range it covers,
/// and where in the layer that range starts.
fn visible_span(offset: i32, layer: u32, target: u32) -> Option<(std::ops::Range<usize>, usize)> {
    let offset = i64::from(offset);
    let start = offset.max(0);
    let end = (offset + i64::from(layer)).min(i64::from(target));
    if start >= end {
        return None;
    }
    let range = usize::try_from(start).ok()?..usize::try_from(end).ok()?;
    Some((range, usize::try_from(start - offset).ok()?))
}

fn blend_pixel(below: &mut [u8; 4], above: &[u8; 4]) {
    let hidden = 255 - u16::from(above[3]);
    for (b, a) in below.iter_mut().zip(above) {
        let kept = (u16::from(*b) * hidden + 127) / 255;
        *b = a.saturating_add(kept as u8);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, pixel: [u8; 4]) -> Image {
        Image {
            width,
            height,
            rgba: pixel.repeat((width * height) as usize),
        }
    }

    fn pixel(image: &Image, x: usize, y: usize) -> &[u8] {
        image.row(y, x, 1)
    }

    #[test]
    fn opaque_layer_replaces_only_what_it_covers() {
        let mut base = solid(4, 4, [10, 20, 30, 255]);
        base.draw_over(&solid(2, 2, [200, 0, 0, 255]), 1, 1);
        assert_eq!(pixel(&base, 0, 0), [10, 20, 30, 255]);
        assert_eq!(pixel(&base, 1, 1), [200, 0, 0, 255]);
        assert_eq!(pixel(&base, 2, 2), [200, 0, 0, 255]);
        assert_eq!(pixel(&base, 3, 3), [10, 20, 30, 255]);
    }

    #[test]
    fn premultiplied_alpha_mixes_with_the_image_below() {
        let mut base = solid(1, 1, [0, 0, 200, 255]);
        base.draw_over(&solid(1, 1, [128, 0, 0, 128]), 0, 0);
        assert_eq!(pixel(&base, 0, 0), [128, 0, 100, 255]);
    }

    #[test]
    fn layer_is_cut_off_at_every_edge() {
        for (x, y) in [(-1, -1), (3, 3), (-1, 3), (3, -1)] {
            let mut base = solid(4, 4, [0, 0, 0, 255]);
            base.draw_over(&solid(2, 2, [255; 4]), x, y);
            let covered = base
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[0] == 255)
                .count();
            assert_eq!(covered, 1, "layer at {x}, {y}");
        }
    }

    #[test]
    fn layer_outside_the_image_changes_nothing() {
        let mut base = solid(2, 2, [1, 2, 3, 255]);
        let before = base.clone();
        for (x, y) in [(2, 0), (0, -5), (i32::MAX, i32::MIN)] {
            base.draw_over(&solid(2, 2, [255; 4]), x, y);
        }
        assert_eq!(base, before);
    }
}
