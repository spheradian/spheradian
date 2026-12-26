//! The trust domains that the badges of windows name, and the limits on the images of clients.

use std::fmt;

/// Largest width and height of an image of a client, in pixels.
pub const MAX_WINDOW_TEXTURE_DIM: u32 = 4096;

/// Largest image of a client, in bytes (64 MiB).
pub const MAX_SURFACE_BUFFER_BYTES: usize = (MAX_WINDOW_TEXTURE_DIM as usize)
    .saturating_mul(MAX_WINDOW_TEXTURE_DIM as usize)
    .saturating_mul(4);

/// Compartmentalized security trust domains modeled after **Qubes OS**.
///
/// Variant order reflects ascending integrity/trust level:
/// `NoIsolation < DisposableRed < UntrustedNet < IsolatedApp < TrustedWork < CoreVault`.
#[allow(dead_code)]
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrustDomain {
    /// Nothing protects the system from this application: it runs outside of a container, as the
    /// user, with their files and the network. Every application does today (ADR-020 §5.2).
    NoIsolation = 0,
    /// Ephemeral disposable quarantine (`[DISP-RED]`): unforgeable crimson red border.
    /// Intended for untrusted inputs; destroyed on exit; prohibited from exporting data to high-trust domains.
    DisposableRed = 1,
    /// Untrusted networked domain (`[UNTRUSTED-NET]`): amber/orange border.
    /// Exposed to external networks (e.g., SELinux/seccomp-confined Trivalent browser).
    UntrustedNet = 2,
    /// Sandboxed application domain (`[ISOLATED-APP]`): sapphire/cyan border.
    /// Air-gapped from direct network access, no automatic thumbnailers, restricted filesystem access.
    IsolatedApp = 3,
    /// Cryptographically verified workspace (`[TRUSTED-WORK]`): Matrix emerald green border.
    TrustedWork = 4,
    /// Core administrative / Vault domain (`[DOM0: VAULT]`): royal violet/purple border.
    /// Strictly air-gapped (zero network access, isolated against clipboard paste from lower-trust domains).
    CoreVault = 5,
}

impl TrustDomain {
    pub const ALL: [Self; 6] = [
        Self::NoIsolation,
        Self::DisposableRed,
        Self::UntrustedNet,
        Self::IsolatedApp,
        Self::TrustedWork,
        Self::CoreVault,
    ];

    /// Unambiguous domain badge displayed by the Trusted Window Manager.
    pub const fn badge_label(self) -> &'static str {
        match self {
            Self::NoIsolation => "NO ISOLATION",
            Self::DisposableRed => "DISP-RED // QUARANTINE",
            Self::UntrustedNet => "UNTRUSTED // NETWORK",
            Self::IsolatedApp => "ISOLATED // SANDBOX",
            Self::TrustedWork => "TRUSTED // VERIFIED",
            Self::CoreVault => "DOM0 // CORE-VAULT",
        }
    }

    /// Shape that tells the domain apart without its colour (`docs/design/15-visual-system.md`).
    pub const fn motif(self) -> char {
        match self {
            Self::NoIsolation => '▽',
            Self::DisposableRed => '▲',
            Self::UntrustedNet => '◆',
            Self::IsolatedApp => '●',
            Self::TrustedWork => '■',
            Self::CoreVault => '★',
        }
    }

    /// Colour of the line around a window, in linear light. The desktop draws it, and no client
    /// can draw there.
    pub const fn border_color_rgb(self) -> [f32; 3] {
        match self {
            // Neutral grey: no protection has no colour. At least 20 ΔE₀₀ from the others.
            Self::NoIsolation => [0.25, 0.28, 0.32],
            Self::DisposableRed => [1.00, 0.16, 0.22], // Crimson Red (Qubes Untrusted / Disposable)
            Self::UntrustedNet => [1.00, 0.68, 0.12],  // Amber / Orange (Qubes Yellow / Orange)
            Self::IsolatedApp => [0.14, 0.78, 1.00],   // Sapphire / Cyan (Qubes App Sandbox)
            Self::TrustedWork => [0.18, 1.00, 0.52],   // Matrix Emerald Green (Trusted)
            Self::CoreVault => [0.76, 0.32, 1.00],     // Royal Violet / Purple (Dom0 / Vault)
        }
    }
}

impl fmt::Display for TrustDomain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.badge_label())
    }
}

/// Bytes of an RGBA surface of this size, or `None` if it is empty or beyond the limits.
/// Sizes that clients choose must pass this before memory is reserved for them.
pub fn surface_buffer_len(width: u32, height: u32) -> Option<usize> {
    let valid = 1..=MAX_WINDOW_TEXTURE_DIM;
    if !valid.contains(&width) || !valid.contains(&height) {
        return None;
    }
    let len = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    (len <= MAX_SURFACE_BUFFER_BYTES).then_some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn images_beyond_the_limits_have_no_length() {
        assert_eq!(surface_buffer_len(64, 64), Some(64 * 64 * 4));
        assert_eq!(
            surface_buffer_len(4096, 4096),
            Some(MAX_SURFACE_BUFFER_BYTES)
        );
        for (width, height) in [(0, 64), (64, 0), (4097, 1), (1, 4097), (u32::MAX, u32::MAX)] {
            assert_eq!(
                surface_buffer_len(width, height),
                None,
                "{width} x {height}"
            );
        }
    }

    #[test]
    fn application_without_isolation_is_trusted_least() {
        let domain = TrustDomain::NoIsolation;
        assert_eq!(domain.badge_label(), "NO ISOLATION");
        assert!(TrustDomain::ALL.into_iter().all(|other| domain <= other));
    }

    #[test]
    fn colour_of_no_isolation_is_a_neutral_grey() {
        let [r, g, b] = TrustDomain::NoIsolation.border_color_rgb();
        assert!(r.max(g).max(b) - r.min(g).min(b) < 0.1);
    }
}
