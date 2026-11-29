//! Core domain identifiers, presentation mode, and window lifecycle types.

/// Stable compositor-assigned identifier for a managed window.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(pub u64);

/// Stable identifier for a Wayland client surface.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SurfaceId(pub u64);

/// Identifier for a spatial workspace / galaxy.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkspaceId(pub usize);

/// Active spatial presentation of the Spheradian desktop.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum PresentationMode {
    /// Immersive 360-degree spherical workspace.
    #[default]
    Sphere3D,
    /// Flat 2D Planisphere presentation preserving windows, focus, and workspaces.
    Planisphere2D,
}

impl PresentationMode {
    /// Toggles between 3D Sphere and 2D Planisphere presentations.
    pub const fn toggle(self) -> Self {
        match self {
            Self::Sphere3D => Self::Planisphere2D,
            Self::Planisphere2D => Self::Sphere3D,
        }
    }

    /// Concise human-readable badge label for the active presentation mode.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Sphere3D => "3D SPHERE",
            Self::Planisphere2D => "2D PLANISPHERE",
        }
    }
}

/// Explicit window visibility/lifecycle state (never ambiguous with closed or off-sphere).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub enum WindowLifecycleState {
    #[default]
    Normal,
    Minimized,
    Maximized,
    Hidden,
}

impl WindowLifecycleState {
    /// Returns `true` when the window should be rendered and reachable in the active view.
    pub const fn is_visible(self) -> bool {
        matches!(self, Self::Normal | Self::Maximized)
    }
}

/// GPU-independent snapshot of a window's spatial and workspace state.
#[derive(Clone, Debug, PartialEq)]
pub struct WindowRecord {
    pub id: WindowId,
    pub title: String,
    pub workspace: WorkspaceId,
    pub domain_label: String,
    pub lifecycle: WindowLifecycleState,
    pub azimuth: f32,
    pub elevation: f32,
    pub radius: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presentation_mode_toggles_cleanly() {
        let mode = PresentationMode::Sphere3D;
        assert_eq!(mode.label(), "3D SPHERE");
        let toggled = mode.toggle();
        assert_eq!(toggled, PresentationMode::Planisphere2D);
        assert_eq!(toggled.label(), "2D PLANISPHERE");
        assert_eq!(toggled.toggle(), PresentationMode::Sphere3D);
    }

    #[test]
    fn lifecycle_visibility_distinguishes_hidden_and_minimized() {
        assert!(WindowLifecycleState::Normal.is_visible());
        assert!(WindowLifecycleState::Maximized.is_visible());
        assert!(!WindowLifecycleState::Minimized.is_visible());
        assert!(!WindowLifecycleState::Hidden.is_visible());
    }
}
