//! The coloured frame that the compositor draws around every window.
//!
//! The content of a window lies inside the frame, so neither can cover the other. The shader
//! draws the frame with the same measures (`FRAME_EDGE` and `FRAME_TOP` in `shader.wgsl`).

use spheradian_core::desktop::Edges;

/// Thickness of the left, right and bottom frame, as a part of the window's size.
const FRAME_EDGE: f32 = 0.014;
/// Thickness of the top frame, which carries the trust seal.
const FRAME_TOP: f32 = 0.024;

/// Part of a side, from each corner, where dragging the frame resizes both sides at once.
const CORNER: f32 = 0.05;

/// What dragging the frame at this point does, or `None` on the content. The top frame moves
/// the window, and the others resize it.
pub fn drag_edges((u, v): (f32, f32)) -> Option<Edges> {
    if content_point((u, v)).is_some() {
        return None;
    }
    if v < FRAME_TOP {
        return Some(Edges::default());
    }
    let on_side = !(FRAME_EDGE..=1.0 - FRAME_EDGE).contains(&u);
    let on_bottom = v > 1.0 - FRAME_EDGE;
    Some(Edges {
        left: u < FRAME_EDGE || (on_bottom && u < CORNER),
        right: u > 1.0 - FRAME_EDGE || (on_bottom && u > 1.0 - CORNER),
        top: false,
        bottom: on_bottom || (on_side && v > 1.0 - CORNER),
    })
}

/// Where a point of the window lies on its content, from `0.0` to `1.0` on both axes.
/// `None` on the frame, which belongs to the compositor.
pub fn content_point((u, v): (f32, f32)) -> Option<(f32, f32)> {
    let x = (u - FRAME_EDGE) / (1.0 - 2.0 * FRAME_EDGE);
    let y = (v - FRAME_TOP) / (1.0 - FRAME_TOP - FRAME_EDGE);
    let inside = |at: f32| (0.0..=1.0).contains(&at);
    (inside(x) && inside(y)).then_some((x, y))
}

/// Size of the content of a window that covers `width` x `height` with its frame.
#[cfg(not(target_arch = "wasm32"))]
pub fn content_size((width, height): (f32, f32)) -> (f32, f32) {
    (
        width * (1.0 - 2.0 * FRAME_EDGE),
        height * (1.0 - FRAME_TOP - FRAME_EDGE),
    )
}

/// Size of a window whose content has this size. Undoes [`content_size`].
#[cfg(not(target_arch = "wasm32"))]
pub fn framed_size((width, height): (f32, f32)) -> (f32, f32) {
    let (inner_width, inner_height) = content_size((1.0, 1.0));
    (width / inner_width, height / inner_height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_moves_the_window_at_the_top_and_resizes_it_elsewhere() {
        let edges = |left, right, bottom| {
            Some(Edges {
                left,
                right,
                top: false,
                bottom,
            })
        };
        assert_eq!(drag_edges((0.5, 0.5)), None);
        assert_eq!(drag_edges((0.5, 0.01)), edges(false, false, false));
        assert_eq!(drag_edges((0.005, 0.5)), edges(true, false, false));
        assert_eq!(drag_edges((0.995, 0.5)), edges(false, true, false));
        assert_eq!(drag_edges((0.5, 0.995)), edges(false, false, true));
        assert_eq!(drag_edges((0.97, 0.995)), edges(false, true, true));
        assert_eq!(drag_edges((0.005, 0.97)), edges(true, false, true));
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn content_is_smaller_than_its_window_by_the_frame() {
        let (width, height) = content_size((1000.0, 500.0));
        assert!((width - 972.0).abs() < 1e-3);
        assert!((height - 481.0).abs() < 1e-3);
    }

    fn assert_near(actual: Option<(f32, f32)>, expected: (f32, f32)) {
        let (x, y) = actual.expect("a point of the content");
        assert!((x - expected.0).abs() < 1e-3, "{x} is not {}", expected.0);
        assert!((y - expected.1).abs() < 1e-3, "{y} is not {}", expected.1);
    }

    #[test]
    fn content_fills_the_space_inside_the_frame() {
        assert_near(content_point((0.0141, 0.0241)), (0.0, 0.0));
        assert_near(content_point((0.9859, 0.9859)), (1.0, 1.0));
        assert_near(content_point((0.5, 0.505)), (0.5, 0.5));
    }

    #[test]
    fn frame_is_not_part_of_the_content() {
        for point in [(0.013, 0.5), (0.987, 0.5), (0.5, 0.023), (0.5, 0.987)] {
            assert_eq!(content_point(point), None, "{point:?}");
        }
    }

    #[test]
    fn shader_draws_the_frame_with_the_same_measures() {
        let shader = include_str!("shader.wgsl");
        for (name, value) in [("FRAME_EDGE", FRAME_EDGE), ("FRAME_TOP", FRAME_TOP)] {
            let line = format!("const {name}: f32 = {value};");
            assert!(shader.contains(&line), "shader.wgsl lacks `{line}`");
        }
    }
}
