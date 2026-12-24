//! Flattens the surfaces of one window into the single image the renderer shows.
//!
//! The result always has the size of the window itself, so nothing a client draws can reach
//! beyond its window and cover the trust border or another window.

use super::image::Image;
use crate::security::validate_surface_buffer;
use smithay::backend::allocator::Fourcc as DrmFourcc;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::backend::renderer::utils::{Buffer, CommitCounter, RendererSurfaceStateUserData};
use smithay::backend::renderer::{ExportMem, ImportMemWl, Texture};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Buffer as BufferCoords, Logical, Point, Rectangle, Size};
use smithay::wayland::compositor::{with_surface_tree_upward, SurfaceData, TraversalAction};

/// What identifies a drawn surface. If no key of a window changed, neither did its image.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerKey {
    surface: WlSurface,
    commit: CommitCounter,
    location: Point<i32, Logical>,
}

pub struct Layer {
    pub key: LayerKey,
    buffer: Buffer,
}

/// The visible surfaces of the tree below `root`, from the farthest to the nearest.
pub fn surface_layers(root: &WlSurface, origin: Point<i32, Logical>) -> Vec<Layer> {
    let mut layers = Vec::new();
    with_surface_tree_upward(
        root,
        origin,
        |_, states, parent| match surface_location(states, *parent) {
            Some(location) => TraversalAction::DoChildren(location),
            None => TraversalAction::SkipChildren,
        },
        |surface, states, parent| layers.extend(layer(surface, states, *parent)),
        |_, _, _| true,
    );
    layers
}

/// Where a surface with content sits, or `None` while it shows nothing.
fn surface_location(
    states: &SurfaceData,
    parent: Point<i32, Logical>,
) -> Option<Point<i32, Logical>> {
    let data = states.data_map.get::<RendererSurfaceStateUserData>()?;
    let view = data.lock().ok()?.view()?;
    Some(parent + view.offset)
}

fn layer(surface: &WlSurface, states: &SurfaceData, parent: Point<i32, Logical>) -> Option<Layer> {
    let location = surface_location(states, parent)?;
    let data = states.data_map.get::<RendererSurfaceStateUserData>()?;
    let state = data.lock().ok()?;
    Some(Layer {
        key: LayerKey {
            surface: surface.clone(),
            commit: state.current_commit(),
            location,
        },
        buffer: state.buffer()?.clone(),
    })
}

/// Draws all `layers` into an image of the size of `root`, or of `crop` if that is smaller.
pub fn flatten(
    renderer: &mut PixmanRenderer,
    root: &WlSurface,
    crop: Option<Size<i32, Logical>>,
    layers: &[Layer],
) -> Option<Image> {
    let window = layers.iter().find(|layer| layer.key.surface == *root)?;
    let base = read_pixels(renderer, &window.buffer)?;
    if layers.len() == 1 && crop.is_none() {
        return Some(base);
    }
    let (width, height) = match crop {
        Some(size) => (
            u32::try_from(size.w).ok()?.min(base.width),
            u32::try_from(size.h).ok()?.min(base.height),
        ),
        None => (base.width, base.height),
    };
    let mut image = Image::transparent(width, height);
    for layer in layers {
        let Point { x, y, .. } = layer.key.location;
        if layer.key.surface == *root {
            image.draw_over(&base, x, y);
        } else if let Some(pixels) = read_pixels(renderer, &layer.buffer) {
            image.draw_over(&pixels, x, y);
        }
    }
    Some(image)
}

fn read_pixels(renderer: &mut PixmanRenderer, buffer: &Buffer) -> Option<Image> {
    let texture = renderer.import_shm_buffer(buffer, None, &[]).ok()?;
    let size = texture.size();
    let width = u32::try_from(size.w).ok()?;
    let height = u32::try_from(size.h).ok()?;
    let region = Rectangle::<i32, BufferCoords>::from_size(size);
    let mapping = renderer
        .copy_texture(&texture, region, DrmFourcc::Abgr8888)
        .ok()?;
    let bytes = renderer.map_texture(&mapping).ok()?;
    let len = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    let rgba = bytes.get(..len)?.to_vec();
    validate_surface_buffer(width, height, &rgba).ok()?;
    Some(Image {
        width,
        height,
        rgba,
    })
}
