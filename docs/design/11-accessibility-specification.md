# 11 — Accessibility Specification (WCAG 2.1 / 2.2 AA+)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Quantitative contrast ratios, 100% keyboard operation, focus visibility, colorblind-safe non-color Trust Domain encoding, Reduced Motion, vestibular protection, AT-SPI2 screen-reader contracts, and DPI text scaling (`100%..250%`).
- **Dependencies:** [05-ui-component-library.md](05-ui-component-library.md), [15-visual-system.md](15-visual-system.md), [13-responsive-and-adaptive-behavior.md](13-responsive-and-adaptive-behavior.md)
- **Acceptance Criteria:**
  - [x] All Brand Kit shell text/control pairs pass WCAG 2.1 AA contrast (`>= 4.5:1` text, `>= 3.0:1` UI components).
  - [x] Every Trust Domain is uniquely identifiable with zero color vision (shape + border stroke + badge label).
  - [x] `spheradian.motion=reduced` disables all spatial parallax/flight/rain animations cleanly.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Accessibility Specification.`

---

## 1. Color Contrast Compliance (Brand Kit Verified)

*(Luminance ratios derived from canonical `#0B1020`, `#141B2D`, `#E8EDF5`, `#9AA7BD`, `#4FD1C5`, `#4C8DFF`, `#F6C445` in `docs/index.html` and `TrustDomain::border_color_rgb` in `src/security.rs`.)*

| Foreground | Background | Approximate Contrast | Minimum Standard | Result |
|---|---|---:|---:|---|
| Primary Text `#E8EDF5` | Panel `#141B2D` | `~14.7 : 1` | `4.5 : 1` (Text) | **AAA Pass** |
| Primary Text `#E8EDF5` | Space `#0B1020` | `~16.2 : 1` | `4.5 : 1` (Text) | **AAA Pass** |
| Muted Text `#9AA7BD` | Panel `#141B2D` | `~6.8 : 1` | `4.5 : 1` (Normal Text) | **AA+ Pass** |
| Accent Cyan `#4FD1C5` | Panel `#141B2D` | `~9.6 : 1` | `3.0 : 1` (UI) / `4.5 : 1` | **AAA Pass** |
| Warning `#F6C445` | Panel `#141B2D` | `~10.8 : 1` | `4.5 : 1` | **AAA Pass** |
| High-Contrast Text `#FFFFFF` | Pure Black `#000000` | `21.0 : 1` | `7.0 : 1` | **AAA Pass (HC Mode)** |

**Text on Trust Badges:** Never place white `#E8EDF5` text directly onto bright `#2EFF85` (`TrustedWork`) or `#FFAD1F` (`UntrustedNet`) background fills! Trust Badges ALWAYS render on dark `#0B1020`/`#141B2D` chip backgrounds with colored glyph + colored `2 px` border + `#E8EDF5` monospace text (`>= 14.7:1` contrast).

---

## 2. Zero-Colorblindness Failure: Non-Color Trust Domain Encoding

To remain 100% distinguishable under **Protanopia**, **Deuteranopia**, **Tritanopia**, and **Achromatopsia**, every `CMP-04` Trust Border encodes domain via **four redundant channels** (`Color + Border Pattern + Corner Geometric Motif + Text Badge`):

| Trust Domain | Color (`#hex`) | Border Pattern (`Z3` Shader / 2D) | Corner Motif (Top-Left `16×16 px`) | Short Prefix Badge |
|---|---|---|---|---|
| `NoIsolation` | `#899099` | None | Hollow Triangle `▽` | `[NO ISOLATION]` |
| `DisposableRed` | `#FF2938` | `Double-dashed (8 px dash / 4 px gap)` | Solid Triangle `▲` | `[DISP-RED]` |
| `UntrustedNet` | `#FFAD1F` | `Diagonal hatch / notch ticks` | Solid Diamond `◆` | `[UNTRUSTED]` |
| `IsolatedApp` | `#24C7FF` | `Dotted (3 px dot / 3 px gap)` | Solid Circle `●` | `[ISOLATED]` |
| `TrustedWork` | `#2EFF85` | `Continuous solid frame (4–6 px)` | Solid Square `■` | `[TRUSTED]` |
| `CoreVault` | `#C252FF` | `Double-line frame + corner L-brackets` | 5-Point Star `★` | `[DOM0-VAULT]` |

---

## 3. 100% Keyboard & Alternative Input Parity (`P3`)

- **No Mouse-Only Action:** `Space Warp`, `Cosmic Overview`, `Mini-Globe`, moving/resizing windows, changing radial depth, Clipboard Vault, Lockdown, Security Audit, and Permission Toggles all have direct keyboard chords (`04-interaction-specification.md`).
- **Focus Ring Contract:** Every interactive compositor element (`CMP-01..18`) MUST render an unmistakable **`2 px` outer `#4C8DFF` + `1 px` inner `#E8EDF5`** focus ring with `>= 2 px` offset when navigated by keyboard. Focus indicators are NEVER suppressed via `outline: none`.
- **Target Sizing:** Pointer/touch controls in `CMP-01`, `CMP-02`, `CMP-05`, `CMP-10` observe `>= 28×24 px` compact header / **`>= 44×44 px` standard interactive hit area** in Dock, Launcher, and Modals.

---

## 4. Vestibular Safety & Reduced Motion (`spheradian.motion=reduced`)

`[DECISION]` Triggered by kernel arg `spheradian.motion=reduced`, `StartupConfig::reduced_motion`, `profile.toml`, or `Settings`:
1. **Planisphere 2D Recommendation:** First-run onboarding (`SCR-03`) recommends `Planisphere2D` when `reduced_motion == true`; toggling `F2` stays instantaneous (`<= 80 ms` subtle opacity cross-fade or `0 ms` snap).
2. **Zero Camera Swoops / FOV Warps:** All `Home`, `Alt+Tab`, `Mini-Globe` click, `Ctrl+1..9`, and drag snaps settle in `<= 16.6 ms` (`0 ms` camera flight velocity, `0°` FOV change).
3. **Code Rain Disabled:** Volumetric glyph rain (`M`) is forced `Off` (`0` moving background elements).

---

## 5. Assistive Technology (`AT-SPI2`) & Text Scaling

- **AT-SPI2 Bridge (`M3`):** `spheradian-shell` exposes a structured accessible tree over session D-Bus (`org.a11y.atspi`) for compositor overlays (`CMP-01..18`), window switcher lists, Trust Domain change announcements, and Biba Clipboard denial alerts.
- **UI & Font Scaling:** Shell chrome scales cleanly from **`100%` to `250%`** independently or synced with Wayland `wp_fractional_scale_v1`:
  - At `>= 150%` scaling on `<= 1280 px` widths, `CMP-01` hides azimuth/elevation coordinates behind a hover/focus tooltip and prioritizes `[Mode] [Galaxy] [Active Title] [Home] [Lock]`.
  - No shell text clips or overlaps adjacent pills up to `200%` scale.
