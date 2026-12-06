# 06 — Screen Specifications (`SCR-01` .. `SCR-16`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Full specifications and structural wireframes for all 16 SpheradianOS / Spheradian screens (`SCR-01`..`SCR-16`), covering regions, component inventories, responsive breakpoints, keyboard traversal order, and strict 2D↔3D parity.
- **Dependencies:** [05-ui-component-library.md](05-ui-component-library.md), [13-responsive-and-adaptive-behavior.md](13-responsive-and-adaptive-behavior.md)
- **Acceptance Criteria:**
  - [x] Every screen defines ASCII wireframe, primary/secondary hierarchy, component list, responsive behavior (`1024×600` vs `1920×1080`+), keyboard Tab/navigation order, and recovery exit path.
  - [x] Every 3D screen (`SCR-04`) has an exact functional 2D peer (`SCR-05`) with zero lost features.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 16-Screen Specification.`

---

## Screen Inventory

| ID | Screen Name | Presentation / Z | Parent / Entry | Exit / Recovery |
|---|---|---|---|---|
| `SCR-01` | Boot & Plymouth Handoff | DRM / Plymouth -> Compositor | Cold boot | `SCR-02`, `SCR-04`/`05`, `SCR-16` |
| `SCR-02` | Login / Session Unlock | `Z7` (Greeter) | `SCR-01` (installed M4+) | `SCR-04`/`05`, `SCR-16` |
| `SCR-03` | First-Run Mode & A11y Onboarding | `Z5` modal over empty workspace | First login (`no profile.toml`) | `Esc` skips cleanly to `SCR-04`/`05` |
| `SCR-04` | **Active Spherical Workspace (3D Sphere)** | `Sphere3D` (`Z0`–`Z4`) | Default on `T1`/`T2` GPU | `F2` -> `SCR-05`; `U` -> `SCR-06`; `L` -> `SCR-14` |
| `SCR-05` | **Active Planisphere Workspace (2D Grid/Chart)** | `Planisphere2D` (`Z0`–`Z4`) | `F2` / `T0` hardware / user pref | `F2` -> `SCR-04`; `U` -> `SCR-06`; `L` -> `SCR-14` |
| `SCR-06` | Cosmic Overview (Universe Graph) | `Z2`–`Z4` | `U` / `Super+U` | `Esc` / `U` / click -> `SCR-04`/`05` |
| `SCR-07` | Expanded Mini-Globe Modal | `Z4` centered (`min(70vw,70vh)`) | `G` / `RMB` on `CMP-06` | `Esc` / `G` / click coord |
| `SCR-08` | Universal Search & Command Overlay | `Z5` centered (`580 px`) | `Alt+Space` / `Super+/` | `Esc` / `Enter` |
| `SCR-09` | Polar App Launcher & Domain Catalog | `Z5` full-grid launcher (`720 px`) | `Super+D` / `All Apps` | `Esc` / `Enter` |
| `SCR-10` | Trust Domain & Permission Manager | `Z5` centered (`780×560 px`) | `Super+P` / Search `permissions` | `Esc` |
| `SCR-11` | Runtime Permission Consent Dialog | `Z6` centered (`460 px`) | Capability interception | `Esc` (`Deny`) / `Allow` |
| `SCR-12` | Host Security & Policy Audit Drawer | `Z5` right (`440 px`) | `F12` | `Esc` / `F12` |
| `SCR-13` | Settings, Display, Motion & Render Level | `Z5` centered (`720×520 px`) | Search `settings` / `CMP-01` | `Esc` |
| `SCR-14` | Lockdown Screen | `Z7` fullscreen | `L` / `Super+L` | `L` (demo) / Passphrase (M4+) |
| `SCR-15` | Safe-Mode / GPU Degraded Workspace | `SCR-05` + persistent amber banner | `ERR-01` / `ERR-02` fallback | Dismiss banner / Reset GPU state |
| `SCR-16` | Emergency Recovery Console | `Z7` monochrome / TTY fallback | Double compositor fault (`ERR-12`) | Fix/Reset -> reboot or `brush` shell |

---

## Key Screen Specifications & Structural Wireframes

### `SCR-01` Boot & Plymouth Handoff & `SCR-02` Login / Unlock
- **Purpose:** Continuity from Plymouth (`Ignite -> Gather -> Wake`) into compositor without black flashes (B4) and zero unprompted kernel boot delays (`ADR-002`).
- **Regions:** Centered `#0B1020` radial gradient canvas (`100%`), Spheradian mark (`96×96 px`), optional greeter card (`360 px`: User label, Passphrase input, Presentation selector `[Sphere 3D | Planisphere 2D]`, `[Reduced Motion]` checkbox, `[Unlock]` + `[Power Menu]`).
- **Keyboard Order:** `Passphrase -> Presentation Toggle -> Reduced Motion -> Unlock -> Power`.

### `SCR-04` Active Spherical Workspace (3D Sphere)
```text
+----------------------------------------------------------------------------------+
| [3D SPHERE v] [1: Development] Az+012 El+03 | ■ TRUSTED: Terminal  (5 open) | [?] [F12] [L] | <- CMP-01 (36px)
+----------------------------------------------------------------------------------+
|                                                                                  |
|     . - ~ - . (Azimuthal Grid & Equator Horizon at Z2, optional Code Rain Z0)    |
|                                                                                  |
|   +---[▲ DISP-RED]---+        +===★ DOM0 // VAULT ===+      +---[◆ UNTRUSTED]--+ |
|   | sandbox-curl   x |        | vault-keys      _ + x|      | Firefox Docs _+x | |
|   | [Z1 Client Surf] |        | [Z1 Trusted Client]  |      | [Z1 Client Surf] | |
|   +------------------+        +======================+      +------------------+ |
|                                                                                  |
|                                                             +------------------+ |
|            [  ● Isolated  |  ■ Dev Terminal  |  Apps... ]   |  Mini-Globe (G)  | |
|            <------------ CMP-02 Polar Dock ------------->   |   (220x220 px)   | |
|                                                             +------------------+ |
+----------------------------------------------------------------------------------+
```
- **Visual Hierarchy:** (1) Focused `Z3` Trust Border + crisp centered window; (2) `CMP-01` Top Orientation Strip (`<= 36 px`); (3) Adjacent peripheral curved windows; (4) `CMP-06` Mini-Globe (`220×220 px`); (5) `CMP-02` Polar Dock (auto-recedes or minimal pill).
- **Responsive (`1024×600`):** `CMP-01` shrinks to `32 px`, `CMP-06` shrinks to `160×160 px`, `CMP-02` hides until `Super+D` or bottom hover.
- **Keyboard Order:** `Alt+Tab` (MRU windows), `Alt+Space` (Search), `F6` (cycle `Z1 -> CMP-01 -> CMP-06 -> CMP-02`).

### `SCR-05` Active Planisphere Workspace (2D Peer of `SCR-04`)
```text
+----------------------------------------------------------------------------------+
| [2D PLANISPHERE v] [1: Development] Flat Grid | ■ TRUSTED: Editor (5 open) | [F2] [F12] [L] | <- CMP-01 (36px)
+----------------------------------------------------------------------------------+
|                                                                                  |
|  +--------[■ TRUSTED // VERIFIED]--------+  +--------[◆ UNTRUSTED // NET]------+ |
|  | Editor — main.rs              [_ + x] |  | Browser — Issue #22      [_ + x] | |
|  | (Crisp 1:1 flat Z1 client surface;    |  | (Axis-aligned flat card, zero    | |
|  |  no curvature distortion)             |  |  sphere warp or shader blur)     | |
|  +---------------------------------------+  +----------------------------------+ |
|                                                                                  |
|  +--------[● ISOLATED // SANDBOX]--------+  +--[CMP-06 Azimuthal 2D Chart (G)]-+ |
|  | Notes (X11 · ISOLATED)        [_ + x] |  |    (N) *focused  ·behind         | |
|  +---------------------------------------+  +----------------------------------+ |
+----------------------------------------------------------------------------------+
```
- **Parity Guarantee (`ADR-015`):** Shares **100%** of `WindowRecord` entries, `TrustDomain` borders, `CMP-01`, `CMP-06` (drawn via 2D lattice/azimuthal chart), `Alt+Tab`, `Alt+Space`, clipboard vault, and `Ctrl+1..9` galaxies with zero state loss across `F2`.
- **Responsive (`1024×600`):** Switches from `2×2` grid to focused `1`-up maximized workspace + compact `CMP-01` window switcher tabs (`<= 2` cols).

### `SCR-06` Cosmic Overview (`U`)
- **Regions:** Full viewport universe view (`#0B1020`) showing all active galaxies (`Dev`, `Research`, `Comms`, `Mon`), domain-colored connecting edges (`TrustedWork` green links, `IsolatedApp` cyan links), and top breadcrumb (`[Cosmic Overview] — Tab/Click galaxy to dive, Drag window to move, Esc to return`).
- **2D Equivalent (`Planisphere`):** Equirectangular multi-galaxy map grid (`4` columns × `N` rows) displaying identical domain links and drag/keyboard target affordances.

### `SCR-07` Expanded Mini-Globe Modal (`G`)
- **Regions:** `min(70vw, 70vh)` centered panel showing high-precision interactive sphere / azimuthal star-chart with coordinate grid every `30°`, clickable window pills, and sidebar list of current-galaxy windows sorted by solid angle. `Enter`/`LMB` dives camera directly; `Esc`/`G` closes.

### `SCR-08` Universal Search Overlay (`Alt+Space`)
```text
+----------------------------------------------------------+
| > _                      [@win  #gal  >cmd  !app] [Esc]  |  <- 48px JetBrains Mono
+----------------------------------------------------------+
| > ■ Terminal (rust-build)       TRUSTED   [Dev Galaxy]   |  <- 44px Selected (#16284C)
|   ◆ Firefox (Wayland Docs)      UNTRUSTED [Research]     |
|   # Galaxy 2: Research          3 windows                |
|   > Toggle Planisphere 2D       F2                       |
|   ! Launch foot (IsolatedApp)   Shift+Enter to choose DM |
+----------------------------------------------------------+
| Enter: Focus/Run   Shift+Enter: Pick Domain   Up/Dn: Nav |
+----------------------------------------------------------+
```

### `SCR-09` Polar App Launcher & Domain Catalog (`Super+D`)
- **Regions:** `720×480 px` modal over workspace: Left rail (`180 px`: 5 `TrustDomain` buckets with badges & rules — XWayland badge visibly struck out under `CoreVault`); Right grid (`540 px`: installed `.desktop` & CLI apps with `Wayland` / `X11` tags). Keyboard: `Left/Right` switches category/domain, `Arrows` selects app, `Enter` launches cleanly.

### `SCR-10` Trust Domain & Permission Manager (`Super+P`)
- **Regions:** Split `780×560 px` window: Left table (`260 px`: Running Apps + Out-of-Process Extensions + XWayland domain daemons); Right table (`520 px`: Toggle switches for the 10 capabilities from `09-data-and-permissions.md`, last audit timestamp, `[Kill Domain Process]` / `[Revoke All]`). Zero manual config file editing required.

### `SCR-11` Runtime Permission Consent Dialog (`CMP-10`)
- **Regions:** Centered `460 px` `Z6` modal over darkened scrim. Focus locked exclusively to modal until resolved (`[Deny (Esc)]` focused initially).

### `SCR-12` Host Security & Policy Audit Drawer (`F12`)
- **Regions:** Right `440 px` drawer (overlays `Z5`, full-height below `CMP-01`) presenting Kernel Probes (`ptrace_scope`, `kptr_restrict`, `dmesg_restrict`), Memory Hardening, Shader SHA-256 Digest Status, Active `SecurityPolicy` Flags (`XWaylandPolicy::IsolatedPerDomain`, `ExtensionPolicy::OutOfProcessIpcOnly`), and `[Copy Redacted Report]`.

### `SCR-13` Settings (Presentation, Motion, Performance, Accessibility & Audio)
- **Regions:** Centered `720×520 px` panel with 4 tabs (`Display & Mode`, `Accessibility, Motion & Audio`, `Performance Level ADR-009`, `Domains & Privacy`): allows toggling default `Sphere3D`/`Planisphere2D`, `Reduced Motion`, `High Contrast`, UI Scale (`100%..250%`), UI Sound Effects (`Enabled` / `Security Alerts Only` / `Muted`, `0%..100%` volume, Spatial Panning per [20-sound-design.md](20-sound-design.md)), Render Level (`Auto | Low | Medium | High | Planisphere`), and resetting persisted GPU crash downgrade cap.

### `SCR-14` Lockdown Screen (`L`)
- **Regions:** `100%` `#0B1020` curtain (`Z7`), centered shield + vault-wipe confirmation + passphrase input (M4+) / `Press L` (demo). All client surfaces strictly zeroed in GPU memory/output.

### `SCR-15` Safe-Mode / GPU Degraded Banner Workspace
- **Regions:** Standard `SCR-05` Planisphere 2D plus sticky `36 px` amber warning strip directly beneath `CMP-01`: `"⚠ Safe Mode (Planisphere 2D / Pixman): GPU reset recovered — N windows preserved  [Retry GPU Next Boot] [Details]"`.

### `SCR-16` Emergency Recovery Console
- **Regions:** High-contrast `640 px` diagnostic panel (`Z7` or TTY/KMS framebuffer) shown only on repeated compositor fault: fault ID (`ERR-*`), option to launch `foot` + `brush` recovery shell, option to reset `render-state.json`, and option to view last scrubbed journal lines.
