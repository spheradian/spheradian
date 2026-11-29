# 02 — Information Architecture & Spatial Hierarchy

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** 8-layer compositor visual/interaction stack, formal domain entity taxonomy, `< 1 s` global orientation invariants, and navigation hierarchy diagrams.
- **Dependencies:** [01-product-blueprint.md](01-product-blueprint.md), [07-spatial-model.md](07-spatial-model.md)
- **Acceptance Criteria:**
  - [x] Every visual element maps deterministically to exactly one Z-layer (`Z0`–`Z7`) with explicit security drawing authority.
  - [x] Client surfaces can never draw above compositor security/focus layers (`Z3`–`Z7`).
  - [x] Orientation invariants guarantee `< 1.0 s` answer to Location, Open Windows, and Return Path across every non-lockdown screen.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Information Architecture specification.`

---

## 1. Eight-Layer Compositor Z-Stack

Client content lives exclusively at **`Z1`**. All security borders, badges, focus rings, search overlays, lockdown curtains, and recovery controls live in **`Z2`–`Z7`**, drawn and clipped strictly by the trusted compositor (`spheradian-render` + `spheradian-shell`).

| Z-Layer | Name | Owner | Contents | Can Client Occlude? |
|---|---|---|---|---|
| **Z7** | Emergency & Lockdown Curtain | Compositor (`spheradian-security`) | `SCR-14` Lockdown Curtain (`L`), `SCR-16` Emergency Recovery Overlay (`ERR-*`) | **Never** |
| **Z6** | Trusted Security Prompts | Compositor (`spheradian-shell`) | `CMP-10` Runtime Permission Consent Modal, Trusted Input Grab indicator, System Confirmation | **Never** |
| **Z5** | Ephemeral Modal Overlays | Compositor (`spheradian-shell`) | `CMP-03` Universal Search (`Alt+Space`), `Alt+Tab` Task Switcher, `CMP-15` Audit Drawer (`F12`), `CMP-16` Context Menu | **Never** |
| **Z4** | Persistent Orientation & Utility HUD | Compositor (`spheradian-shell`) | `CMP-01` Top Orientation Strip (36 px), `CMP-06` Mini-Globe (`G`), `CMP-02` Polar Dock/Launcher, `CMP-11` Vault Banner, `CMP-12` Toasts | **Never** |
| **Z3** | Compositor Window Chrome & Shields | Compositor (`shader.wgsl` / Planisphere chrome) | Unforgeable Trust-Domain Border (`4–6 px` + pattern + corner glyph), `CMP-05` Window Control Strip, Active Focus Halo, Reading Cone Shield | **Never** |
| **Z2** | Spatial Wayfinding Guides | Compositor (`sphere_env.rs` / Planisphere reticle) | Galaxy Halo Rings, Cosmic Overview Trust-Link Graph Edges, Warp Target Reticle, Snap-Grid Anchor Ticks | **Never** |
| **Z1** | Client Application Surfaces | Wayland (`wl_shm`/`dmabuf`) & Isolated XWayland (`R-1`) | Client `xdg_toplevel` and bounded `xdg_popup` subsurfaces (clipped strictly inside Z3 frame) | Bounded by Z1 stacking |
| **Z0** | Atmospheric Space Canvas | Compositor (`sphere_env.rs`) | `#0B1020` radial space background, geodesic meridians/parallels/equator/polar rings, optional volumetric code rain (always occluded by Reading Cone around Z1) | Always deepest |

---

## 2. Core Entity Taxonomy

```mermaid
flowchart TD
    U["Universe (4*pi sr closed root, R=95m)"] -->|"contains 1..N"| G["Galaxy / Workspace (WorkspaceId, Center Vec3, R=25m)"]
    U -->|"presents via Presenter"| P["PresentationMode: Sphere3D <-> Planisphere2D"]
    G -->|"contains 0..N"| W["Window (WindowId, az, el, r, lifecycle)"]
    W -->|"bound at creation to"| TD["TrustDomain (DisposableRed..CoreVault)"]
    W -->|"renders client"| S["Surface (SurfaceId, SHM/DMABuf, 1..N popups)"]
    W -->|"assigned by policy"| C["CapabilitySet (0..K granted capabilities)"]
    U -->|"hosts supervised"| E["OutOfProcessExtension (R-2 / brush shell)"]
    E -->|"scoped to"| C
```

### Entity Definitions (`[FACT]` + `[DECISION]`)
1. **Universe:** Single root scene containing `1..=9` active Galaxies (soft UI cap of `9` quick-jump slots `Ctrl+1..9`; extensible via Search).
2. **Galaxy (Workspace):** Named thematic/contextual cluster (`WorkspaceId`) with center point, radius `25.0 m`, halo indicator, and local spherical frame $(\theta, \phi, r)$. Canonical anchor names proposed (`P1-2`): `"Development"`, `"Research"`, `"Communication"`, `"Monitoring"`, `"Scratch"` (customizable).
3. **Window (`WindowRecord`):** Managed unit with `WindowId`, title, `WorkspaceId`, canonical `TrustDomain`, `WindowLifecycleState` (`Normal | Minimized | Maximized | Hidden`), and unified coordinates `(azimuth, elevation, radius)` shared by both `Sphere3D` and `Planisphere2D`.
4. **Trust Domain (`TrustDomain`):** Immutable per-window security partition (`DisposableRed < UntrustedNet < IsolatedApp < TrustedWork < CoreVault`) determining visual chrome (`Z3`), clipboard Biba policy, XWayland eligibility (`R-1`), network policy, and M5 container sandbox.
5. **Presentation Mode (`PresentationMode`):** Global non-destructive lens (`Sphere3D` or `Planisphere2D`, plus transient `CosmicOverview` zoom-out) reading the exact same `WindowRecord` vector.

---

## 3. Navigation Hierarchy & Global `< 1 s` Orientation Contract

```mermaid
flowchart LR
    ROOT["Active Workspace (3D Sphere <-> F2 <-> 2D Planisphere)"]
    ROOT -->|"Alt+Space"| SRCH["Universal Search & Command Palette (Z5)"]
    ROOT -->|"Alt+Tab"| SW["MRU Task Switcher Strip (Z5)"]
    ROOT -->|"U"| OV["Cosmic Overview Graph (All Galaxies + Domain Links)"]
    ROOT -->|"G"| MG["Expanded Mini-Globe (3D / 2D Polar Chart)"]
    ROOT -->|"Super+D / Bottom Edge"| DOCK["Polar App Launcher & Domain Picker (Z4)"]
    ROOT -->|"F12"| AUD["Host Security & Policy Audit Drawer (Z5)"]
    ROOT -->|"L"| LOCK["Instant Lockdown Curtain (Z7)"]
    SRCH -->|"Enter"| ROOT
    OV -->|"Click / Enter / Esc"| ROOT
    MG -->|"Click / Esc"| ROOT
    LOCK -->|"Unlock Gesture / Auth"| ROOT
```

### Mandatory `< 1 s` Orientation Answers (`P4`)
Every active state (`SCR-04`, `SCR-05`, `SCR-06`, `SCR-07`) keeps **`CMP-01` Top Orientation Strip** (or high-contrast HUD header) permanently legible unless toggled off explicitly in zen mode (restored immediately on `Alt` tap or `Home`):
1. **"Where am I?"** -> Left zone of `CMP-01`: Active Presentation badge (`3D SPHERE` | `2D PLANISPHERE`) + Active Galaxy pill (`[2/4] Development`) + camera azimuth/elevation compass (`Az +015° | El +04°`).
2. **"What is open?"** -> Center zone of `CMP-01` + `CMP-06` Mini-Globe (`G`): Focused window title + Trust Domain motif badge (`■ TRUSTED // VERIFIED`) + open window counter (`6 open · 1 minimized`) + color/shape blips on Mini-Globe.
3. **"How do I return?"** -> Right zone of `CMP-01`: Explicit return affordance (`[Home/R] Center · [F2] 2D · [Esc] Back`) + directional pointer arrow on Mini-Globe / compass edge whenever user looks `> 60°` away from focused window or sits outside a galaxy halo.
