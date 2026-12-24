//! Planisphere 2D projection and flat card layout (ADR-015).
//!
//! Projects spherical window coordinates `(azimuth, elevation, radius)` onto a flat
//! 2D chart, and puts the windows of the flat desktop in front of the camera.

use crate::desktop::Rect;
use crate::domain::WindowId;
use std::f32::consts::{FRAC_PI_2, PI};

/// Plane of the window in front.
const FRONT_Z: f32 = -12.0;
/// Distance between the planes of two windows.
const PLANE_GAP: f32 = 0.05;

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

impl FlatView {
    /// Puts a window that covers `rect` of the `screen` on its own plane. `order` counts the
    /// windows in front of it. It looks as large as `rect` on every plane.
    pub fn card(&self, id: WindowId, rect: Rect, screen: Rect, order: usize) -> FlatCardRect {
        let z_depth = FRONT_Z - PLANE_GAP * order as f32;
        let height = visible_height(z_depth, self.fov_y);
        let width = height * self.aspect;
        let across = |x: f32| (x / screen.width.max(1.0) - 0.5) * width;
        let up = |y: f32| (0.5 - y / screen.height.max(1.0)) * height;
        FlatCardRect {
            id,
            center_x: across(rect.x + rect.width * 0.5),
            center_y: up(rect.y + rect.height * 0.5),
            width: rect.width / screen.width.max(1.0) * width,
            height: rect.height / screen.height.max(1.0) * height,
            z_depth,
        }
    }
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

    const VIEW: FlatView = FlatView {
        aspect: 1.6,
        fov_y: 70.0 * PI / 180.0,
    };

    const SCREEN: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1280.0,
        height: 800.0,
    };

    #[test]
    fn window_has_its_size_and_place_on_every_plane() {
        let rect = Rect {
            x: 100.0,
            y: 50.0,
            width: 640.0,
            height: 400.0,
        };
        for order in [0, 1, 20] {
            let card = VIEW.card(WindowId(1), rect, SCREEN, order);
            let (width, height) = card.screen_size(SCREEN.height, VIEW.fov_y);
            assert!((width - 640.0).abs() < 0.01 && (height - 400.0).abs() < 0.01);
            let pixels_per_unit = SCREEN.height / visible_height(card.z_depth, VIEW.fov_y);
            let left = 640.0 + card.center_x * pixels_per_unit - width * 0.5;
            let top = 400.0 - card.center_y * pixels_per_unit - height * 0.5;
            assert!((left - 100.0).abs() < 0.01 && (top - 50.0).abs() < 0.01);
        }
    }

    #[test]
    fn first_window_is_in_front_of_the_others() {
        let cards: Vec<_> = (0..3)
            .map(|order| VIEW.card(WindowId(order as u64), SCREEN, SCREEN, order))
            .collect();
        assert_eq!(hit_test_cards(&cards, 0.0, 0.0), Some(WindowId(0)));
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
