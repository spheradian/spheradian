# 13 — Responsive, HiDPI, Multi-Monitor & Input Adaptation Behavior

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Behavior rules across display resolutions (`1024×600` to `4K`/`32:9`), per-output fractional HiDPI scaling, multi-monitor topologies, hotplug safety, input modalities, and window density scaling (`1` to `40+`).
- **Dependencies:** [06-screen-specifications.md](06-screen-specifications.md), [07-spatial-model.md](07-spatial-model.md), [12-performance-budget.md](12-performance-budget.md)
- **Acceptance Criteria:**
  - [x] Minimum resolution `1024×600` retains `100%` usable HUD/Search/Window controls without clipping.
  - [x] Heterogeneous multi-monitor DPI and hotplug detach never drop windows, focus, or pointer coordinate alignment.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Responsive & Adaptive Behavior specification.`

---

## 1. Viewport Breakpoints

| Breakpoint Class | Target Resolutions | `CMP-01` Top Strip | `CMP-06` Mini-Globe | Planisphere Grid Columns | `CMP-02` Polar Dock |
|---|---|---|---|---:|---|
| **Compact** | `1024×600` – `1279×767` (netbooks / small VMs) | `32 px`, hides `(Az, El)` text behind focus tooltip | `160×160 px` corner; hides automatically when maximized window active | `1`–`2` columns (`>= 460 px` min card) | Auto-hidden until `Super+D` or bottom reveal |
| **Standard Desktop** | `1280×720` – `2559×1439` | `36 px` full layout | `220×220 px` bottom-right | `2`–`3` columns | Docked translucent pill (`56 px`) |
| **4K & Ultrawide** | `2560×1440` – `3840×2160` & `32:9` (`5120×1440`) | `36 px` logical (`capped max HUD content width 1920 px` centered or full edges per pref) | `240×240 px` bottom-right | `3`–`4` columns (clamped `total_w <= 22.0 m` in `planisphere.rs`) | Docked (`max 10` pinned icons) |

---

## 2. HiDPI & Fractional Scaling (`1.0x .. 2.5x`)

- **Protocol Contract:** Compositor implements `wl_output::scale` (integer) + `wp_fractional_scale_v1` (precise `120`ths scaling, e.g., `1.25×`, `1.5×`, `1.75×`, `2.0×`) per output.
- **Compositor HUD Crispness:** All shell typography (`Inter`, `JetBrains Mono`) and `CMP-04` Trust Borders rasterize in physical output pixels scaled by active output factor (zero blurry bilinear upscaling).
- **Cursor & Pointer UV Accuracy:** Logical input events scale inversely when projecting NDC rays (`SphereCamera::screen_ray`) and `FlatCardRect` hits (`intersect_flat_rect`), guaranteeing exact click parity at `1.25×` and `2.0×` scaling.

---

## 3. Multi-Monitor Topologies & Hotplug Rules

```mermaid
flowchart LR
    OUT1["Primary Output (e.g. eDP-1 / DP-1)"] -->|"Hosts Primary View"| VIEW1["Active Presentation (Sphere3D or Planisphere2D)"]
    OUT2["Secondary Output (HDMI-1 / DP-2)"] -->|"User Policy"| VIEW2["Planisphere 2D Satellite Grid (Recommended) OR Independent Galaxy Viewport"]
    DETACH["Output Unplug Event"] -->|"Automatic Migration"| MIG["Move Parked Windows to Active Output Reserve Frontal Grid + Emit CMP-12 Toast"]
```

- **Default Secondary Policy:** Assigning the secondary monitor as a **2D Planisphere Satellite** (`ADR-015` advantage: monitors, dashboards, docs stay rock-steady and flat while primary output operates in Sphere or Planisphere) avoids disorienting split-frustum 3D cameras across angled monitors.
- **Heterogeneous DPI Handling:** Client buffers spanning or moving between outputs (`1.0×` external + `2.0×` laptop) receive `wp_fractional_scale_v1::preferred_scale` immediately (`<= 1` frame).
- **Zero-Loss Unplug Invariant:** Unplugging an external display NEVER closes or hides its windows (`ERR-07` check); windows re-seat automatically inside current active galaxy and enter `SpatialUndoStack` if user reconnects within `120 s`.

---

## 4. Window Density Scaling (`1` to `40+` Windows)

| Active Window Count (Per Galaxy) | `Sphere3D` Spatial Layout | `Planisphere2D` Layout (`planisphere.rs`) | Performance Safeguard |
|---|---|---|---|
| `1` Window | Centered `(az=0, el=0, r=12.0 m)`, `52°×36°` comfort frame | Centered `1×1` card (`88%` work area) | Single pass, `0` background clutter |
| `2`–`6` Windows | Canonical frontal `12`-slot grid (`r=12.0 m`, `>= 6°` gap) | Dynamic `ceil(sqrt(n*aspect))` balanced grid | Crisp readable live textures |
| `7`–`16` Windows | Expanding frontal ring + secondary depth shelf (`r=15.0 m`) + `CMP-08` off-FOV indicator | Compact 2D grid (`4` cols max) + MRU highlight; excess folded gracefully into horizontal pager / Mini-Globe | Frustum culling on rear `180°` windows |
| `17`–`40+` Windows | Rear/distant windows (`ang_width < 4°` or rear cone) auto-demote to crisp LOD Trust Cards (`0` client pixel sample until rotated into front `110°` cone) | Displays top `9` MRU cards cleanly in active viewport + `"Show All (N)"` searchable drawer (`Alt+Space` / `Alt+Tab`) | Hard VRAM cap protected; recommends splitting across galaxies via toast |

---

## 5. Input Modality Adaptation

- **Keyboard-Only:** `100%` feature complete; mouse cursor hides silently during continuous typing; `Alt+Tab` / `Alt+Space` / `Ctrl+1..9` / `F2` drive everything.
- **Trackpad / Pointer:** Two-finger trackpad scroll orbits or changes hovered window depth; pinch-zoom adjusts camera radial distance (`WASD` equivalent); `>= 24 px` deadzone protects accidental warp chords (`INT-019`).
- **Game Controller (`ADR-016` M2 Target):** Left stick = camera orbit / chart pan; Right stick = cursor / focus highlight; Triggers (`LT`/`RT`) = window radial depth; `LB`/`RB` = MRU window cycle (`INT-003`/`004`); `Start` = Universal Search; `Select+Y` = `brush` overlay.
- **Touchscreen:** Tap focuses (`intersect_ray_uv`/`intersect_flat_rect`); two-finger pan orbits; UI modal hit targets expand cleanly to `>= 44×44 px`.
