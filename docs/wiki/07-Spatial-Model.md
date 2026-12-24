# 07 — Spatial & Mathematical Model

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Authoritative geometric constants, spherical coordinate formulation, curved `16×12` window solid-angle bounds, camera damping & limits, anti-disorientation landmarks, code rain reading shields, and the exact lossless 3D↔2D Planisphere bijection (`ADR-015`).
- **Dependencies:** [02-information-architecture.md](02-Information-Architecture), [12-performance-budget.md](12-Performance-Budget), [`crates/spheradian-core/src/planisphere.rs`](https://github.com/spheradian/spheradian/blob/main/crates/spheradian-core/src/planisphere.rs)
- **Acceptance Criteria:**
  - [x] Every geometric bound matches verified constants in `src/window3d.rs`, `src/camera.rs`, and `crates/spheradian-core`.
  - [x] Mathematical bijection `(azimuth, elevation, radius) <-> FlatCardRect` is deterministic and preserves `100%` window ordering.
  - [x] Anti-disorientation invariants bound camera pitch, radial bounds, and off-FOV recovery time `< 1.0 s`.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Spatial & Mathematical Model.`

---

## 1. Coordinate Systems & Constants (`[FACT]` + `[DECISION]`)

### 1.1 Universe & Galaxy Geometry
- **Universe Outer Radius (`R_universe`):** `95.0 m` (`[FACT]` in `crates/spheradian-core/src/galaxy.rs`), bounded closed space containing `1..=9` galaxies.
- **Galaxy Radius (`R_galaxy`):** `25.0 m` (`[FACT]`). Every window inside galaxy $g$ has coordinates local to $g.\text{center}$:
  - **Azimuth ($\theta$):** Unbounded wrapped horizontal angle $\theta \in (-\pi, \pi]$ rad (`0` rad = canonical galaxy North / frontal center).
  - **Elevation ($\phi$):** Vertical angle clamped to $[-75^\circ, +75^\circ]$ (`[-1.309, +1.309] rad`) so windows never stack uncontrollably at polar singularities (`±90°`).
  - **Radial Depth ($r$):** Strictly clamped (`[FACT]` in `window3d.rs` & `planisphere.rs`) to:
    $$r \in [4.0\,\text{m},\; 24.5\,\text{m}]$$
- **Cartesian Mapping (Right-Handed Y-Up, `-Z` Forward at $\theta=0, \phi=0$):**
  $$x = r \cos(\phi)\sin(\theta),\quad y = r \sin(\phi),\quad z = -r \cos(\phi)\cos(\theta)$$

### 1.2 Curved Window Mesh & Comfort Zone
- **Subdivision (`[FACT]`):** Each `SphericalPatch` in `Sphere3D` uses a `16 × 12` vertex grid conforming to sphere radius $r$.
- **Angular Span & Distance Readability (`[DECISION]`):**
  - Default active work shell sits at **$r_{\text{work}} = 12.0\,\text{m}$**, matching the Planisphere camera distance (`z = -12.0` at `70°` vertical FOV, visible half-height $\approx 8.4\,\text{m}$ `[FACT]` in `planisphere.rs`).
  - Angular width per normal window clamped to $[14^\circ, 68^\circ]$ (`0.24..1.19 rad`) and height clamped to $[10^\circ, 52^\circ]$ so `12 pt` UI text keeps `>= 1.0` texel-to-pixel sampling clarity on `1920×1080` displays at $r \le 14.0\,\text{m}$.

---

## 2. Camera Dynamics, Ergonomics & Anti-Disorientation

- **Default Vertical FOV:** $70^\circ$ (`1.2217 rad`; temporarily widened by at most $+10^\circ$ during Space Warp unless `Reduced Motion` is active, where FOV stays locked at $70^\circ$).
- **Camera Pitch Clamp:** Strict $[-80^\circ, +80^\circ]$ prevent-flip lock (never passes zenith/nadir gimbal lock).
- **Camera Flight Clamp:** When flying manually inside a galaxy (`WASD`/`QE`), camera offset from $g.\text{center}$ clamps inside $r_{\text{cam}} \le R_{\text{galaxy}} - 2.0\,\text{m} = 23.0\,\text{m}$ (unless intentionally warping across galaxy boundary).
- **Damping & Settle Rule:** Exponential critically-damped interpolation with hard snap threshold (`< 0.0005 rad` or `< 0.005 m`) so frames become completely stationary (`0` dirty redraws in `ControlFlow::Wait`) within `<= 280 ms` after any input stops (`ADR-004` "motion settles to stillness").
- **Canonical Snap-to-Grid (`P1-2` `[DECISION]`):**
  - Frontal hemisphere holds **12 canonical snap slots** (`4 columns × 3 elevation bands`: `-22°, 0°, +22°` × `-45°, -15°, +15°, +45°`) at $r = 12.0\,\text{m}$.
  - New windows auto-place into the nearest unoccupied frontal snap slot (minimum angular separation `>= 6°` clear gap between frames) to eliminate overlap ambiguity.

---

## 3. Volumetric Code Rain & Reading Cone Shield (`P2` Guarantee)

- **`[FACT]` (`src/sphere_env.rs`, `src/shader.wgsl`):** Volumetric matrix rain renders only around empty background space:
  1. Clear sphere radius around viewer head origin.
  2. Frontal reading cone along camera gaze.
  3. Per-window angular occlusion shield pushing glyphs away from every `SphericalWindow` angular footprint.
- **`[DECISION]` Strict Legibility Rule:** Code rain defaults to **`Off` on Tier `T0`, Planisphere 2D, and `Reduced Motion`**, optional subtle `Slow` on `medium`/`high` (`M` toggle), and never draws inside a `+4°` margin around any open window frame.

---

## 4. Exact 3D Sphere <-> 2D Planisphere Bijection (`ADR-015`)

```mermaid
flowchart LR
    MODEL["Unified WindowRecord (WindowId, WorkspaceId, az, el, r, TrustDomain)"]
    MODEL -->|"Sphere Presenter (wgpu)"| S3["16x12 Curved Mesh at (r*cos(el)*sin(az), r*sin(el), -r*cos(el)*cos(az))"]
    MODEL -->|"Planisphere Presenter (GLES2/Pixman/wgpu)"| P2["Azimuthal Equidistant Chart + FlatCardRect Grid at z=-12.0"]
    S3 -->|"intersect_ray_uv -> (u,v)"| WL["Exact Client Surface Pixel Coords"]
    P2 -->|"intersect_flat_rect -> (u,v)"| WL
```

### 4.1 Azimuthal Equidistant Chart Formula (`[FACT]` in `planisphere.rs`)
Given window $(\theta, \phi, r)$ and viewer direction $(\psi_0, \phi_0)$:
- Angular separation $c = \arccos(\sin\phi_0\sin\phi + \cos\phi_0\cos\phi\cos(\theta-\psi_0))$, scale factor $k = \begin{cases} 1 & |c| < 10^{-4} \\ c / \sin c & \text{otherwise} \end{cases}$:
  $$x = \frac{k \cos\phi \sin(\theta - \psi_0)}{\pi}, \qquad y = \frac{k (\cos\phi_0 \sin\phi - \sin\phi_0 \cos\phi \cos(\theta - \psi_0))}{\pi}$$
- Depth factor $t_d = \frac{24.5 - \text{clamp}(r, 4.0, 24.5)}{20.5} \in [0, 1]$ yields monotonic card scale $\text{scale} = 0.65 + 0.55 t_d$ and `z_order = t_d` (nearer window renders larger and higher priority).
- **Behind-Viewer Flag:** When $c > \pi / 2$ (`90°`), `behind_viewer = true` surfaces the window along the chart's perimeter with a `"BEHIND"` indicator pill (`CMP-07`).

### 4.2 Flat Desktop (`spheradian_core::desktop` `[FACT]`)
On the flat desktop, each window of the active galaxy keeps its own place and size in logical pixels, and windows may overlap. A new window opens where it covers the least of the others, and the most recently focused one is in front. Each window is drawn on its own plane (`FlatView::card`, from $z = -12.0$ backwards) at its exact size in pixels, while `CMP-06` Mini-Globe retains the full azimuthal equidistant radar view. Neither projection mutates `WindowRecord.(azimuth, elevation, radius)`.

---

## 5. Spatial Recovery Invariants (`< 1 s` Never-Lost Rule)

1. `Alt+Tab` or Search (`Alt+Space`) ALWAYS slews/centers camera directly onto the selected window's $(\theta, \phi)$ if outside central `±35°` cone (`0 ms` jump in Reduced Motion).
2. `Home` (`R` unlocked) ALWAYS resets camera to $(\theta=0, \phi=0, \text{pos}=(0,0,0))$ inside active galaxy within `<= 280 ms`.
3. `CosmicOverview` (`U`) ALWAYS exposes all galaxies and windows simultaneously regardless of current camera pose.
4. Any window dragged beyond $\phi \in [-75^\circ, +75^\circ]$ or $r \in [4.0, 24.5]$ is clamped mathematically at input boundaries — **unreachable off-world coordinates are impossible**.
