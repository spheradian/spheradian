//! Shows the cursor a client asked for on the host window.

use crate::wayland::cursor::ClientCursor;
use crate::wayland::image::Image;
use winit::event_loop::ActiveEventLoop;
use winit::platform::x11::ActiveEventLoopExtX11;
use winit::window::{CursorIcon, CustomCursor, CustomCursorSource, Window};

pub fn show(event_loop: &ActiveEventLoop, window: &Window, cursor: &ClientCursor) {
    window.set_cursor_visible(*cursor != ClientCursor::Hidden);
    match cursor {
        ClientCursor::Hidden => {}
        ClientCursor::Named(icon) => window.set_cursor(*icon),
        ClientCursor::Image { image, hotspot } => match host_image(event_loop, image, *hotspot) {
            Some(source) => window.set_cursor(event_loop.create_custom_cursor(source)),
            None => window.set_cursor(CursorIcon::Default),
        },
    }
}

fn host_image(
    event_loop: &ActiveEventLoop,
    image: &Image,
    hotspot: (u32, u32),
) -> Option<CustomCursorSource> {
    let width = u16::try_from(image.width).ok()?;
    let height = u16::try_from(image.height).ok()?;
    let hotspot_x = u16::try_from(hotspot.0).ok()?;
    let hotspot_y = u16::try_from(hotspot.1).ok()?;
    // winit 0.30 documents straight alpha, but its X11 backend hands the bytes to Xcursor, which
    // expects premultiplied ones, unchanged.
    let rgba = if event_loop.is_x11() {
        image.rgba.clone()
    } else {
        straight_alpha(&image.rgba)
    };
    CustomCursor::from_rgba(rgba, width, height, hotspot_x, hotspot_y).ok()
}

/// Clients premultiply colours with alpha. This undoes it.
fn straight_alpha(premultiplied: &[u8]) -> Vec<u8> {
    let mut rgba = premultiplied.to_vec();
    for [red, green, blue, alpha] in rgba.as_chunks_mut::<4>().0 {
        if *alpha == 0 {
            continue;
        }
        for channel in [red, green, blue] {
            let value = (u16::from(*channel) * 255 + u16::from(*alpha) / 2) / u16::from(*alpha);
            *channel = value.min(255) as u8;
        }
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_separated_from_alpha() {
        let premultiplied = [128, 64, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0];
        let expected = [255, 128, 0, 128, 10, 20, 30, 255, 0, 0, 0, 0];
        assert_eq!(straight_alpha(&premultiplied), expected);
    }

    #[test]
    fn colour_brighter_than_its_alpha_does_not_overflow() {
        assert_eq!(straight_alpha(&[255, 0, 0, 1]), [255, 0, 0, 1]);
    }
}
