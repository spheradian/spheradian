//! The cursor that the client below the pointer asks for.

use super::flatten::{flatten, surface_layers, LayerKey};
use super::image::Image;
use smithay::backend::renderer::pixman::PixmanRenderer;
use smithay::input::pointer::{CursorImageStatus, CursorImageSurfaceData};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::winit::window::CursorIcon;
use smithay::utils::{Logical, Point};
use smithay::wayland::compositor::with_states;

/// Largest width and height of a cursor image (ADR-019 §7). A larger one could imitate parts
/// of the interface.
const MAX_CURSOR_SIZE: u32 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientCursor {
    Named(CursorIcon),
    /// `hotspot` is the pixel of the image that points, and always lies inside it.
    Image {
        image: Image,
        hotspot: (u32, u32),
    },
    Hidden,
}

impl Default for ClientCursor {
    fn default() -> Self {
        Self::Named(CursorIcon::Default)
    }
}

/// Follows the cursor a client asked for, which may still draw or animate its image.
pub struct CursorState {
    requested: CursorImageStatus,
    drawn: Option<(Vec<LayerKey>, Point<i32, Logical>)>,
    current: ClientCursor,
}

impl Default for CursorState {
    fn default() -> Self {
        Self {
            requested: CursorImageStatus::default_named(),
            drawn: None,
            current: ClientCursor::default(),
        }
    }
}

impl CursorState {
    pub fn request(&mut self, requested: CursorImageStatus) {
        self.requested = requested;
        self.drawn = None;
    }

    pub fn current(&self) -> &ClientCursor {
        &self.current
    }

    /// The surface a client draws the cursor on, if it does.
    pub fn surface(&self) -> Option<&WlSurface> {
        match &self.requested {
            CursorImageStatus::Surface(surface) if surface.is_alive() => Some(surface),
            _ => None,
        }
    }

    /// Brings the current cursor up to date with what the client asked for and drew.
    pub fn update(&mut self, renderer: &mut PixmanRenderer) {
        let surface = match &self.requested {
            CursorImageStatus::Named(icon) => {
                self.current = ClientCursor::Named(*icon);
                return;
            }
            CursorImageStatus::Hidden => {
                self.current = ClientCursor::Hidden;
                return;
            }
            CursorImageStatus::Surface(surface) => surface,
        };
        if !surface.is_alive() {
            self.request(CursorImageStatus::default_named());
            self.current = ClientCursor::default();
            return;
        }
        let layers = surface_layers(surface, Point::default());
        let keys = layers.iter().map(|layer| layer.key.clone()).collect();
        let drawn = Some((keys, hotspot(surface)));
        if self.drawn == drawn {
            return;
        }
        self.current = flatten(renderer, surface, None, &layers)
            .and_then(|image| image_cursor(image, hotspot(surface)))
            .unwrap_or_default();
        self.drawn = drawn;
    }
}

fn hotspot(surface: &WlSurface) -> Point<i32, Logical> {
    with_states(surface, |states| {
        let data = states.data_map.get::<CursorImageSurfaceData>()?;
        Some(data.lock().ok()?.hotspot)
    })
    .unwrap_or_default()
}

fn image_cursor(image: Image, hotspot: Point<i32, Logical>) -> Option<ClientCursor> {
    if image.width > MAX_CURSOR_SIZE || image.height > MAX_CURSOR_SIZE {
        return None;
    }
    let inside = |at: i32, size: u32| u32::try_from(at).unwrap_or(0).min(size.saturating_sub(1));
    let hotspot = (
        inside(hotspot.x, image.width),
        inside(hotspot.y, image.height),
    );
    Some(ClientCursor::Image { image, hotspot })
}
