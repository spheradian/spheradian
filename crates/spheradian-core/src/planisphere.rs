//! Planisphere 2D projection and flat card layout (ADR-015).
//!
//! Projects spherical window coordinates `(azimuth, elevation, radius)` onto a flat
//! 2D chart and provides an overlap-free grid layout for productive 2D fallback/work.

use crate::domain::WindowId;
use std::f32::consts::{FRAC_PI_2, PI};

/// Plane of the window grid.
const GRID_Z: f32 = -12.0;
/// Plane of the focused window, slightly nearer than the grid.
const FOCUSED_Z: f32 = -11.7;
/// Distance between maximized windows that wait behind the grid.
const MAXIMIZED_GAP: f32 = 0.3;

/// Result of projecting a 3D spherical coordinate onto a 2D Planisphere chart.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlanispherePoint {
    /// Horizontal offset normalized roughly to `[-1.0, 1.0]` across the hemisphere.
    pub x: f32,
    /// Vertical offset normalized roughly to `[-1.0, 1.0]` across the hemisphere.
    pub y: f32,
    /// Relative visual scale derived monotonically from radial depth `radius`.
    pub scale: f32,
    /// Monotonic front-to-back ordering value (larger means closer to viewer).
    pub z_order: f32,
    /// `true` when the point lies in the hemisphere behind the viewer (`> 90 deg`).
    pub behind_viewer: bool,
}

/// Azimuthal equidistant projection centered on `(viewer_yaw, viewer_pitch)`.
pub fn project_to_planisphere(
    azimuth: f32,
    elevation: f32,
    radius: f32,
    viewer_yaw: f32,
    viewer_pitch: f32,
) -> PlanispherePoint {
    let (sin_p0, cos_p0) = viewer_pitch.sin_cos();
    let (sin_p, cos_p) = elevation.sin_cos();
    let d_lambda = azimuth - viewer_yaw;
    let (sin_dl, cos_dl) = d_lambda.sin_cos();

    let cos_c = (sin_p0 * sin_p + cos_p0 * cos_p * cos_dl).clamp(-1.0, 1.0);
    let c = cos_c.acos();
    let k = if c.abs() < 1e-4 { 1.0 } else { c / c.sin() };

    let x = k * cos_p * sin_dl / PI;
    let y = k * (cos_p0 * sin_p - sin_p0 * cos_p * cos_dl) / PI;

    let clamped_r = radius.clamp(4.0, 24.5);
    let depth_t = (24.5 - clamped_r) / (24.5 - 4.0);
    let scale = 0.65 + 0.55 * depth_t;

    PlanispherePoint {
        x,
        y,
        scale,
        z_order: depth_t,
        behind_viewer: c > FRAC_PI_2,
    }
}

/// Flat 2D window rectangle positioned in galaxy-local space (`z_depth` along `-Z`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FlatCardRect {
    pub id: WindowId,
    pub center_x: f32,
    pub center_y: f32,
    pub width: f32,
    pub height: f32,
    /// Signed Z offset from galaxy origin (negative in front of camera; nearer = less negative).
    pub z_depth: f32,
}

impl FlatCardRect {
    /// Returns `true` when `(x, y)` lies inside this rectangle.
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (x - self.center_x).abs() <= self.width * 0.5
            && (y - self.center_y).abs() <= self.height * 0.5
    }

    /// Width and height on a screen of `screen_height` pixels, seen by a camera at the origin
    /// with the vertical field of view `fov_y` (radians).
    pub fn screen_size(&self, screen_height: f32, fov_y: f32) -> (f32, f32) {
        let pixels_per_unit = screen_height / visible_height(self.z_depth, fov_y);
        (self.width * pixels_per_unit, self.height * pixels_per_unit)
    }
}

/// Height of everything a camera at the origin sees on the plane at `z_depth`.
fn visible_height(z_depth: f32, fov_y: f32) -> f32 {
    2.0 * z_depth.abs() * (fov_y * 0.5).tan()
}

/// The camera that looks at the flat desktop from the origin.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct FlatView {
    /// Screen width divided by its height.
    pub aspect: f32,
    /// Vertical field of view in radians.
    pub fov_y: f32,
}

/// Lays out the windows of the flat desktop. The ones in `maximized` fill the screen, and the
/// others share the grid. A maximized window without focus stays behind the grid, so the other
/// windows remain in reach.
pub fn flat_desktop_layout(
    window_ids: &[WindowId],
    maximized: &[WindowId],
    focused: Option<WindowId>,
    view: FlatView,
) -> Vec<FlatCardRect> {
    let (filling, tiled): (Vec<_>, Vec<_>) =
        window_ids.iter().partition(|id| maximized.contains(id));
    let mut cards = planisphere_grid_layout(&tiled, focused, view.aspect);
    cards.extend(filling.into_iter().enumerate().map(|(idx, id)| {
        let z_depth = if Some(id) == focused {
            FOCUSED_Z
        } else {
            GRID_Z - MAXIMIZED_GAP * (idx + 1) as f32
        };
        let height = visible_height(z_depth, view.fov_y);
        FlatCardRect {
            id,
            center_x: 0.0,
            center_y: 0.0,
            width: height * view.aspect,
            height,
            z_depth,
        }
    }));
    cards
}

/// Computes an overlap-free 2D Planisphere grid layout for `window_ids`.
///
/// The layout fits comfortably inside the camera's forward frustum at `z = -12.0`
/// and pulls `focused` slightly forward (`z = -11.7`) for unmistakable focus clarity.
pub fn planisphere_grid_layout(
    window_ids: &[WindowId],
    focused: Option<WindowId>,
    aspect: f32,
) -> Vec<FlatCardRect> {
    let count = window_ids.len();
    if count == 0 {
        return Vec::new();
    }

    let safe_aspect = aspect.clamp(0.5, 3.0);
    let cols = ((count as f32 * safe_aspect).sqrt().ceil() as usize).clamp(1, count);
    let rows = count.div_ceil(cols);

    // At distance 12.0 with 70 deg vertical FOV, visible half-height is ~8.4 m.
    let total_w = (14.4 * (safe_aspect / 1.6).clamp(0.75, 1.35)).min(22.0);
    let total_h = 11.4_f32;
    let gap = 0.45_f32;

    let cell_w = ((total_w - gap * (cols.saturating_sub(1) as f32)) / cols as f32).max(1.2);
    let cell_h = ((total_h - gap * (rows.saturating_sub(1) as f32)) / rows as f32).max(0.9);
    // Keep card aspect ratio reasonable so windows remain readable up to 20+ cards.
    let card_w = cell_w.min(cell_h * 1.75);
    let card_h = cell_h.min(card_w / 1.35);

    let span_x = (cols.saturating_sub(1) as f32) * (card_w + gap);
    let span_y = (rows.saturating_sub(1) as f32) * (card_h + gap);

    window_ids
        .iter()
        .enumerate()
        .map(|(idx, &id)| {
            let row = idx / cols;
            let col = idx % cols;
            let center_x = -span_x * 0.5 + (col as f32) * (card_w + gap);
            let center_y = span_y * 0.5 - (row as f32) * (card_h + gap);
            let z_depth = if Some(id) == focused {
                FOCUSED_Z
            } else {
                GRID_Z
            };
            FlatCardRect {
                id,
                center_x,
                center_y,
                width: card_w,
                height: card_h,
                z_depth,
            }
        })
        .collect()
}

/// Returns the topmost (`max z_depth`) card containing `(x, y)`.
pub fn hit_test_cards(cards: &[FlatCardRect], x: f32, y: f32) -> Option<WindowId> {
    cards
        .iter()
        .filter(|card| card.contains(x, y))
        .max_by(|a, b| a.z_depth.total_cmp(&b.z_depth))
        .map(|card| card.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planisphere_projection_centers_viewer_and_scales_depth_monotonically() {
        let center = project_to_planisphere(0.0, 0.0, 12.0, 0.0, 0.0);
        assert!(center.x.abs() < 1e-5);
        assert!(center.y.abs() < 1e-5);
        assert!(!center.behind_viewer);

        let near = project_to_planisphere(0.2, 0.1, 6.0, 0.0, 0.0);
        let far = project_to_planisphere(0.2, 0.1, 20.0, 0.0, 0.0);
        assert!(near.scale > far.scale);
        assert!(near.z_order > far.z_order);

        let behind = project_to_planisphere(PI, 0.0, 12.0, 0.0, 0.0);
        assert!(behind.behind_viewer);
    }

    #[test]
    fn grid_layout_never_overlaps_up_to_twenty_windows() {
        for count in [1_usize, 4, 9, 20] {
            let ids: Vec<WindowId> = (1..=count as u64).map(WindowId).collect();
            let cards = planisphere_grid_layout(&ids, Some(WindowId(1)), 16.0 / 9.0);
            assert_eq!(cards.len(), count);
            for i in 0..cards.len() {
                for j in (i + 1)..cards.len() {
                    let dx = (cards[i].center_x - cards[j].center_x).abs();
                    let dy = (cards[i].center_y - cards[j].center_y).abs();
                    let min_dx = (cards[i].width + cards[j].width) * 0.5;
                    let min_dy = (cards[i].height + cards[j].height) * 0.5;
                    assert!(
                        dx >= min_dx - 1e-4 || dy >= min_dy - 1e-4,
                        "cards {i} and {j} overlap for count={count}"
                    );
                }
            }
        }
    }

    const VIEW: FlatView = FlatView {
        aspect: 1.6,
        fov_y: 70.0 * PI / 180.0,
    };

    fn card(cards: &[FlatCardRect], id: WindowId) -> &FlatCardRect {
        let card = cards.iter().find(|card| card.id == id);
        card.expect("the window has a card")
    }

    #[test]
    fn maximized_window_fills_the_screen_in_front_of_the_grid() {
        let ids = [WindowId(1), WindowId(2), WindowId(3)];
        let cards = flat_desktop_layout(&ids, &[WindowId(2)], Some(WindowId(2)), VIEW);
        assert_eq!(cards.len(), 3);
        let maximized = card(&cards, WindowId(2));
        let (width, height) = maximized.screen_size(800.0, VIEW.fov_y);
        assert!((width - 1280.0).abs() < 0.1 && (height - 800.0).abs() < 0.1);
        assert_eq!(hit_test_cards(&cards, 0.0, 0.0), Some(WindowId(2)));
    }

    #[test]
    fn maximized_windows_without_focus_wait_behind_the_grid() {
        let ids = [WindowId(1), WindowId(2), WindowId(3)];
        let maximized = [WindowId(2), WindowId(3)];
        let cards = flat_desktop_layout(&ids, &maximized, Some(WindowId(1)), VIEW);
        assert_eq!(hit_test_cards(&cards, 0.0, 0.0), Some(WindowId(1)));
        let (nearer, farther) = (card(&cards, WindowId(2)), card(&cards, WindowId(3)));
        assert!(nearer.z_depth < GRID_Z && farther.z_depth < nearer.z_depth);
    }

    #[test]
    fn hit_test_picks_nearest_overlapping_card() {
        let cards = vec![
            FlatCardRect {
                id: WindowId(1),
                center_x: 0.0,
                center_y: 0.0,
                width: 4.0,
                height: 3.0,
                z_depth: -12.0,
            },
            FlatCardRect {
                id: WindowId(2),
                center_x: 0.5,
                center_y: 0.0,
                width: 4.0,
                height: 3.0,
                z_depth: -11.7,
            },
        ];
        assert_eq!(hit_test_cards(&cards, 0.2, 0.0), Some(WindowId(2)));
        assert_eq!(hit_test_cards(&cards, -1.8, 0.0), Some(WindowId(1)));
        assert_eq!(hit_test_cards(&cards, 10.0, 10.0), None);
    }
}
