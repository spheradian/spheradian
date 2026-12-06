# 15 — Visual System & Authoritative Design Tokens

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Canonical design tokens synchronized with `docs/index.html`, `docs/brand/`, and `src/security.rs`: palette, typography (`Inter` + `JetBrains Mono`), 4/8 px spacing & radii, 5-domain borders/motifs, motion curves, audio cues (`ADR-005`), and Light / High-Contrast variants.
- **Dependencies:** [`docs/index.html`](https://github.com/spheradian/spheradian/blob/main/docs/index.html), [`docs/brand/README.md`](https://github.com/spheradian/spheradian/blob/main/docs/brand/README.md), [`src/security.rs`](https://github.com/spheradian/spheradian/blob/main/src/security.rs), [11-accessibility-specification.md](11-Accessibility-Specification)
- **Acceptance Criteria:**
  - [x] Color, font, and brand logo values match verified `docs/index.html`, `docs/brand/`, and `src/security.rs` values identically.
  - [x] Includes machine-readable JSON token block for `spheradian-shell` and Planisphere/Web builds.
  - [x] Defines explicit Light and High-Contrast theme mappings.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Visual System & Design Tokens specification.`

---

## 1. Brand Identity & Palette (`[FACT]` Synchronized)

- **Logo Assets (`docs/brand/`):** `spheradian-logo-transparent.svg` (dark HUD/curtain), `spheradian-logo-light.svg` (light surfaces), `spheradian-logo-small.svg` (`<= 64 px` icons/tray).
- **Surface Hierarchy (`docs/index.html` CSS Tokens):**
  - `bg.canvas`: `#0B1020` (Deep Night Space; zenith gradient glow `#162447 -> #0B1020`)
  - `bg.panel`: `#141B2D` (Compositor HUD & Modals; `92%` alpha on 3D `Z4` strips, `100%` solid on `Z5`/`Z6` modals)
  - `bg.panel.elevated`: `#16284C` (Selected Search row / Active button fill)
  - `border.hairline`: `#23304D` (`1 px` divider & inactive border)
  - `text.primary`: `#E8EDF5` (`~14.7:1` on `#141B2D`)
  - `text.muted`: `#9AA7BD` (`~6.8:1` on `#141B2D`)
  - `accent.primary`: `#4FD1C5` (Spheradian Teal/Cyan — active selection & reticle)
  - `accent.focus`: `#4C8DFF` (Orbital Blue — keyboard focus rings & warp halo lock)
  - `status.warn`: `#F6C445` (Amber — consent modal border, degraded banner)

## 2. Trust Domain Visual Matrix (`src/security.rs` Exact Mapping)

| Token Name | Linear Float (`shader.wgsl`) | Hex (`sRGB`) | Corner Motif | Stroke Pattern | Badge Background / Text |
|---|---|---|---|---|---|
| `domain.disposable_red` | `[1.00, 0.16, 0.22]` | `#FF2938` | `▲` | Double-dashed (`8/4 px`) | `#0B1020` bg / `#E8EDF5` text |
| `domain.untrusted_net` | `[1.00, 0.68, 0.12]` | `#FFAD1F` | `◆` | Diagonal notch ticks | `#0B1020` bg / `#E8EDF5` text |
| `domain.isolated_app` | `[0.14, 0.78, 1.00]` | `#24C7FF` | `●` | Dotted (`3/3 px`) | `#0B1020` bg / `#E8EDF5` text |
| `domain.trusted_work` | `[0.18, 1.00, 0.52]` | `#2EFF85` | `■` | Continuous solid (`4–6 px`) | `#0B1020` bg / `#E8EDF5` text |
| `domain.core_vault` | `[0.76, 0.32, 1.00]` | `#C252FF` | `★` | Double-line + L-corner brackets | `#0B1020` bg / `#E8EDF5` text |

## 3. Typography, Spacing & Elevation Scale

- **UI Sans (`Inter`, system sans fallback):**
  - `type.title`: `20 px / 1.2 / 600` (Onboarding / Modal titles)
  - `type.body`: `14 px / 1.5 / 400` (Modal body, descriptions)
  - `type.hud`: `13 px / 1.3 / 500` (`CMP-01`, Window titles, Dock labels)
- **Technical Monospace (`JetBrains Mono`, `ui-monospace` fallback):**
  - `type.mono.badge`: `11 px / 1.2 / 600` (uppercase tracking `0.08em`: `[TRUSTED // VERIFIED]`, `3D SPHERE`)
  - `type.mono.code`: `13 px / 1.5 / 400` (Coordinates `Az+012 El+03`, Search input, Audit Drawer, `brush` console)
- **Spacing Unit (`4 px` base):** `4, 8, 12, 16, 20, 24, 32, 48 px`. Standard modal padding: `16 px` (`20 px` consent dialog).
- **Border Radii:** `6 px` (pills/buttons/window header chips), `8 px` (window frame outer corner in 2D), `10–12 px` (`CMP-03`/`06`/`10` panels), `999 px` (badges/switches).

## 4. Motion Language & Audio Cues (`ADR-004` + `ADR-005`)

- **Motion Curve:** Fast-out, smooth settle (`cubic-bezier(0.16, 1.0, 0.3, 1.0)`), strictly capped:
  - Micro-feedback (focus ring, banner): `<= 80 ms`
  - Modal / Drawer / Mini-Globe expand: `<= 140–200 ms`
  - Camera slew / `Home` / `F2` transition: `<= 280 ms` (`<= 350 ms` max on Warp)
  - **Reduced Motion (`spheradian.motion=reduced`):** `0 ms` spatial snaps; `<= 80 ms` subtle opacity cross-fades only; `0` FOV changes; `0` background glyph rain.
- **Audio Cues (`src/audio-synth/` Optional):** Non-intrusive soft sine arrival chime on boot (`Ignite -> Wake`) and optional subtle click on Biba block (`#FF2938`), expanded into the full procedural console-grade UI soundscape (`SND-001`–`SND-016`) in [20-sound-design.md](20-Sound-Design). Completely muteable via Settings (`SCR-13`) and ignored silently if PipeWire absent (`ERR-09`).

## 5. Theme Variants (`Dark Default`, `Light`, `High-Contrast`)

| Token Role | Dark (Default) | Light Variant (Accessibility Option) | High-Contrast (`HC`) |
|---|---|---|---|
| `bg.canvas` | `#0B1020` | `#EDF2F8` | `#000000` |
| `bg.panel` | `#141B2D` | `#FFFFFF` | `#000000` |
| `border.hairline` | `#23304D` | `#B8C7DC` | `#FFFFFF` (`2 px` solid) |
| `text.primary` | `#E8EDF5` | `#0B1020` | `#FFFFFF` |
| `text.muted` | `#9AA7BD` | `#3B4A62` | `#E8EDF5` |
| `accent.primary` | `#4FD1C5` | `#0E7C74` (WCAG AA on `#FFFFFF`) | `#00FFFF` |

## 6. Authoritative Machine-Readable Tokens (JSON)

```json
{
  "version": "1.0.0",
  "palette": {
    "bgCanvas": "#0B1020",
    "bgPanel": "#141B2D",
    "bgElevated": "#16284C",
    "line": "#23304D",
    "textPrimary": "#E8EDF5",
    "textMuted": "#9AA7BD",
    "accentCyan": "#4FD1C5",
    "accentBlue": "#4C8DFF",
    "warnAmber": "#F6C445"
  },
  "trustDomains": {
    "DisposableRed": { "hex": "#FF2938", "rgb": [1.00, 0.16, 0.22], "motif": "▲", "stroke": "double-dashed" },
    "UntrustedNet":  { "hex": "#FFAD1F", "rgb": [1.00, 0.68, 0.12], "motif": "◆", "stroke": "hatched" },
    "IsolatedApp":   { "hex": "#24C7FF", "rgb": [0.14, 0.78, 1.00], "motif": "●", "stroke": "dotted" },
    "TrustedWork":   { "hex": "#2EFF85", "rgb": [0.18, 1.00, 0.52], "motif": "■", "stroke": "solid" },
    "CoreVault":     { "hex": "#C252FF", "rgb": [0.76, 0.32, 1.00], "motif": "★", "stroke": "double-notched" }
  },
  "motionMs": { "micro": 80, "modal": 140, "cameraSettle": 280, "warpMax": 350, "reducedCrossfade": 80 }
}
```
