# Spheradian & SpheradianOS — Current State Architecture Audit (Phase 0 Baseline)

**Audit Date:** 2026-11-29 (Refreshed for Visual & Architectural Plan Baseline)  
**Repositories Audited:** `spheradian/spheradian` (`main` @ `07695db`) and `spheradian/spheradianos` (PR `#46` @ `e15ea9a`, rebased onto `main` @ `94f9533`)  
**Security Scope Note:** Per `AGENTS.md` and `SECURITY.md`, detailed threat models, vulnerability analyses, exploit proofs-of-concept, and internal hardening notes are maintained exclusively in the private `spheradian/security` repository. This public document records only architectural structure, verified code/configuration facts, public policy baselines, and non-sensitive engineering risks.

---

## 1. Executive Summary & Verified Branch Snapshot

Both repositories are aligned on foundational P0 contracts following the merge of `spheradian` PR `#43` (`07695db`) and the rebase/pinning of `spheradianos` PR `#46` (`e15ea9a`), though core OS-level isolation (M5) and direct hardware presentation (M2 DRM/KMS) remain ahead:

- **`spheradian/spheradian` (`main` @ `07695db`, merged PR `#43` + PR `#44` + Brand Kit `a55587b`):**
  - Cargo workspace comprising the `spheradian` binary crate (`7,966 LOC` across `11` files in `src/`) and the pure, hardware-independent workspace crate `crates/spheradian-core` (`1,075 LOC` across `6` files in `crates/spheradian-core/src/`). Total Rust + WGSL source: `9,041 LOC`.
  - `#![forbid(unsafe_code)]` enforced in both crates, zero runtime `expect()` / `panic!()` / `assert!()` calls in the compositor runtime event loop, and native + `wasm32-unknown-unknown` build targets maintained (BSD CI targets deferred via merged PR `#44`, decision `R-4`).
  - Implements: 3D spherical workspace, galaxies, space warp, Cosmic Overview (`U`), Mini-Globe (`G`), volumetric code rain with reading cone & per-window shield, live **2D Planisphere toggle (`F2`)** preserving windows/focus/workspaces, deterministic MRU **`Alt+Tab` / `Alt+Shift+Tab`**, **Universal Search (`Alt+Space`)**, event-driven idle redraw (`ControlFlow::Wait` / `WaitUntil`), `StartupConfig` (`--mode=`, `--reduced-motion`, `--spawn=`), embedded `smithay 0.7` `WaylandServer` (Pixman SHM `xdg_toplevel`, preserved across GPU `device_lost`), UV-mapped pointer routing (`intersect_ray_uv` + `intersect_flat_rect`), and `SecurityPolicy::pragmatic_hardened()` as default (`XWaylandPolicy::IsolatedPerDomain` per `R-1`, `ExtensionPolicy::OutOfProcessIpcOnly` per `R-2`).
  - Also includes the Brand & Communication Kit (`docs/index.html`, `docs/brand/*.svg`, `docs/brand/*.png`) merged in `a55587b`.
- **`spheradian/spheradianos` (`origin/main` @ `94f9533`; Open PR `#46` `feat/b5-boot-audio-brush-sid` @ `e15ea9a`):**
  - Rebased onto `origin/main` (`94f9533`), standardizing on Debian `sid` (`R-3`) with a `trixie` Plymouth pin (`spheradianos#45`) and digest-pinned `docker.io/library/rust:1.100.0-trixie` container build pinned to `spheradian` `main` SHA `07695db`.
  - Ships zero-prompt GRUB-EFI/ISOLINUX, Plymouth `spheradian` (~18 KiB) & `spheradian-still` boot splashes, `boot-watch` + fault-injection harness, procedural Rust boot audio (`src/audio-synth/`), `brush` shell integration (`ADR-017`), `xwayland` allowance in `scripts/audit_packages.py` (`R-1`), `spheradian-session` launching `cage -s -- /usr/bin/spheradian` with v1 CLI flags (`--spawn=foot`, `--reduced-motion`, `--mode=planisphere`), and ADRs `001`–`007`, `009` (`Accepted`) plus `010`–`012`, `014`–`017` (`Proposed`, with `008` and `013` reserved).

**Key Reality Check (Unchanged):**
- Trust domains remain visual and in-process policy prototypes (`TrustDomain::TrustedWork` is still assigned to real Wayland clients) until Milestone **M5** adds kernel-level sandboxing (`namespaces`, `seccomp`, `cgroups v2`, isolated per-domain XWayland instances).
- `spheradian` still runs inside `winit` (nested under `cage` on SpheradianOS) rather than owning DRM/KMS directly (M2), uses Pixman SHM CPU copies instead of zero-copy DMA-BUF, and displays HUD/search/audit state via host window titles rather than in-compositor GPU typography/widgets.

---

## 2. Repository Inventory (Verified Facts)

### 2.1 `spheradian/spheradian` (`main` @ `07695db`)

- **License & Governance:** `Apache-2.0` (`LICENSE`, `NOTICE`), `TRADEMARKS.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `AGENTS.md`, `deny.toml`, `.coderabbit.yaml`.
- **Workspace Structure:**
  - Root crate `spheradian` (`v0.0.1`, Rust edition `2021`, MSRV `1.88`, `Cargo.lock` committed)
  - Workspace member `crates/spheradian-core` (`v0.0.1`, zero `wgpu`/Wayland/FS/net dependencies; depends solely on `glam 0.34`)
- **Source Modules (`9,041` total LOC across `src/` + `crates/spheradian-core/src/`):**

| File | LOC | Role |
|---|---:|---|
| `src/main.rs` | 4,340 | `winit` event-driven loop (`Wait`/`WaitUntil`), `wgpu` setup & `device_lost` recovery, render passes, input/search/`Alt+Tab` routing, Wayland integration |
| `src/security.rs` | 849 | `TrustDomain`, `XWaylandPolicy`, `ExtensionPolicy`, `SecurityPolicy`, `SecureClipboardVault`, `validate_surface_buffer`, `SecurityAuditReport`, SHA-256 attestation |
| `src/window3d.rs` | 592 | `SphericalWindow`, `SphericalPatch`, curved `16×12` mesh builder, spherical & flat UV ray intersection, `WindowSurfaceProvider` trait |
| `src/wayland.rs` | 575 | Embedded `smithay 0.7` Wayland server (`wl_compositor`, `wl_shm`, `xdg_shell`, `wl_seat`, `wl_output`, `PixmanRenderer`) |
| `src/camera.rs` | 343 | `SphereCamera`, damped yaw/pitch/flight interpolation, `view_proj_matrix`, `screen_ray` |
| `src/sphere_env.rs` | 324 | Geodesic grid, galaxy halo grids, volumetric code rain geometry |
| `src/shader.wgsl` | 299 | Unified WGSL pipeline (grid, glyph rain, curved/flat windows + compositor-drawn trust-domain borders + lockdown blanking; SHA-256 attested) |
| `src/minimap.rs` | 221 | `MiniGlobeHud` bottom-right / expandable 3D mini-globe viewport and picking |
| `src/overview.rs` | 221 | `CosmicOverview` orbit/zoom camera, `pick_galaxy`, `trust_links` constellation graph |
| `src/warp.rs` | 201 | `WarpGesture` left+right mouse chord state machine and `aim_target` |
| `src/galaxy.rs` | 1 | Re-exports `spheradian_core::galaxy` |
| `crates/spheradian-core/src/galaxy.rs` | 356 | `Galaxy`, `demo_universe()`, `ViewContext`, visibility states (`HIDDEN`, `BEACON`, `HALO`, `POPULATED`, `MAPPED`, `DIMMED`) |
| `crates/spheradian-core/src/focus.rs` | 218 | `FocusHistory` deterministic MRU cycling + bounded `SpatialUndoStack` |
| `crates/spheradian-core/src/planisphere.rs` | 204 | Azimuthal equidistant `project_to_planisphere` + `FlatCardRect` + `planisphere_grid_layout` |
| `crates/spheradian-core/src/search.rs` | 190 | `UniversalSearchIndex` case-insensitive deterministic scoring across windows, workspaces, commands, apps |
| `crates/spheradian-core/src/domain.rs` | 94 | `WindowId`, `SurfaceId`, `WorkspaceId`, `PresentationMode`, `WindowLifecycleState`, `WindowRecord` |
| `crates/spheradian-core/src/lib.rs` | 13 | `#![forbid(unsafe_code)]` workspace crate root |

- **Verified Documentation Discrepancy:**
  - `README.md` prose mentions *"four trust domains"* (`CORE-VAULT`, `TRUSTED`, `SANDBOX`, `QUARANTINE`), whereas `src/security.rs` canonically defines **five** ordered `TrustDomain` variants: `DisposableRed < UntrustedNet < IsolatedApp < TrustedWork < CoreVault`. The Visual & Architectural Plan (`docs/design/10`, `11`, `15`) standardizes on the canonical five-domain model from `src/security.rs` and flags `README.md` for alignment.
- **Verified Brand Kit Assets (`docs/index.html`, `docs/brand/`):**
  - Core tokens: canvas `#0B1020`, panel `#141B2D`, hairline `#23304D`, primary text `#E8EDF5`, muted text `#9AA7BD`, cyan accent `#4FD1C5`, focus/action blue `#4C8DFF`, warning amber `#F6C445`, UI font `Inter`, monospace font `JetBrains Mono`.
  - Logo variants: `spheradian-logo.svg`, `spheradian-logo-small.svg`, `spheradian-logo-transparent.svg`, `spheradian-logo-light.svg` (generated via `docs/brand/generate_logo.py`).

### 2.2 `spheradian/spheradianos` (PR `#46` @ `e15ea9a`, rebased onto `main` @ `94f9533`)

- **License & Governance:** `Apache-2.0`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `AGENTS.md`, `pyproject.toml`, `.pre-commit-config.yaml`, `.opengrep/spheradianos-rules.yaml`.
- **Key Subsystems:**
  - `auto/` (`sid` base with `trixie` Plymouth pin hook `0005`, `minbase`, `amd64`), `config/bootloaders/` (zero-prompt GRUB-EFI/ISOLINUX), `config/package-lists/spheradianos-base.list.chroot`, `config/hooks/live/9010-spheradianos-brush-shell.hook.chroot`.
  - `config/includes.chroot/`: `spheradian-session.service` (`spheradian-session.slice`), `spheradian-session` script (passes `--spawn=foot`, `--reduced-motion`, `--mode=planisphere`), `boot-watch`, `test-journal`, Plymouth `spheradian` & `spheradian-still`, `zram-generator.conf`.
  - `src/audio-synth/`: standalone Rust procedural boot audio binary (`spheradian-audio-synth`).
  - `scripts/`: digest-pinned `rust:1.100.0-trixie` container build (`build-spheradian.sh` pinned to `07695db`), `build-brush.sh`, `audit_packages.py` (allows `xwayland` per `R-1`), `boot-test.py`, `boot-budget.py`, `run-qemu.sh`.
  - `docs/adr/`: Accepted `ADR-001`–`007`, `ADR-009`; Proposed `ADR-010`–`012`, `ADR-014`–`017` (`ADR-008` and `ADR-013` reserved).

---

## 3. Map of Responsibilities & Boundary Analysis

| Concern | `spheradian` (Desktop / Shell) | `spheradianos` (OS / Image / Platform) | Remaining Boundary Gap |
|---|---|---|---|
| Scene model, Planisphere math, focus MRU, search | Owned (`crates/spheradian-core`) | — | Must stay decoupled as core grows with region anchors |
| Rendering (`wgpu`), Sphere/Planisphere presenters, Mini-Globe | Owned (`src/*.rs`, `shader.wgsl`) | — | Needs `Presenter` trait + CPU Pixman/GLES2 path (`ADR-015`) + GPU text HUD |
| Wayland server (`smithay 0.7`) & client input routing | Owned (`src/wayland.rs`, `src/main.rs`) | — | Needs `xdg_popup`, resize/maximize, DMA-BUF, DRM/KMS, isolated XWayland (`R-1`) |
| Policy authority, domain borders, vault, SHA-256 attestation | Owned (`src/security.rs`, `shader.wgsl`) | — | Needs split between pure capability policy and Linux `/proc` sysctl probes |
| Command & extension boundary | `ExtensionPolicy::OutOfProcessIpcOnly` | `brush` shell + `ADR-017` `spheradian-shell` design | Needs `spheradian-ipc` socket protocol & `SO_PEERCRED` capability tokens |
| Image build, bootloaders, Plymouth, session launch, QoS slice, audio | Consumes v1 CLI & cmdline flags | Owned (`auto/`, `config/`, `scripts/`, `audio-synth/`) | Needs persisted `/var/lib/spheradian/render-state` handshake (`ADR-009`) and M5 sandbox launcher |

---

## 4. Resolved Architectural Decisions (`R-1` to `R-4`)

1. **`R-1` — XWayland Compatibility (`XWaylandPolicy::IsolatedPerDomain`):** Retain legacy X11 app compatibility via rootless per-domain XWayland instances, strictly prohibited in `CoreVault`. `XWaylandPolicy::Disabled` remains enforced by `SecurityPolicy::maximum_hardened()`.
2. **`R-2` — Pragmatic & Secure Extensibility (`ExtensionPolicy::OutOfProcessIpcOnly`):** Prohibit third-party code inside the compositor address space (`disable_shell_extensions = true` always), while supporting launchers, themes, widgets, and automation out-of-process over capability-gated IPC (`ADR-017`).
3. **`R-3` — Debian `sid` Base for `spheradianos`:** Standardize on Debian `sid` with the `trixie` Plymouth pin (`#45`) and digest-pinned container builds matching `spheradian` `main`.
4. **`R-4` — Defer BSD Targets:** Keep primary focus on Linux, Wayland, and Smithay (already reflected in merged PR `#44`).

---

## 5. Current Architecture Diagrams

### 5.1 System Component Map (Verified Post-P0 State)

```mermaid
flowchart TB
    subgraph OS["spheradianos (PR #46 @ e15ea9a, Debian sid)"]
        direction TB
        BOOT["GRUB-EFI / ISOLINUX (timeout=0)"] --> KERN["Linux Kernel + simpledrm"]
        KERN --> PLY["Plymouth spheradian / spheradian-still + boot-watch"]
        PLY -->|"tty1"| SESS["spheradian-session.service (spheradian-session.slice)"]
        SESS -->|"normal + --spawn=foot"| CAGE["cage -s -- /usr/bin/spheradian"]
        SESS -->|"fallback=1 or exit != 0"| FOOT["cage -s -- /usr/bin/foot"]
        AUDIO["spheradian-audio-synth"] -.->|"PipeWire / ALSA"| SESS
        BRUSH["brush shell hook (ADR-017)"] -.->|"user shell"| SESS
    end

    subgraph DE["spheradian (main @ 07695db)"]
        direction TB
        CORE["crates/spheradian-core (domain, focus, galaxy, planisphere, search)"]
        MAIN["src/main.rs (ControlFlow::Wait, wgpu pipelines, UV input, F2, Alt+Tab, Alt+Space)"]
        WL["src/wayland.rs (Smithay Display, xdg_toplevel, wl_shm, PixmanRenderer)"]
        NAV["camera.rs + minimap.rs + overview.rs + warp.rs + window3d.rs + sphere_env.rs"]
        SEC["src/security.rs (5 TrustDomains, pragmatic_hardened, ClipboardVault, SHA-256)"]
        WGSL["src/shader.wgsl (Grid, Code Rain, Curved/Flat Window + Trust Border)"]

        MAIN --> CORE
        MAIN --> WL
        MAIN --> NAV
        MAIN --> SEC
        MAIN --> WGSL
    end

    CAGE -->|"hosts windowed"| MAIN
    WL -->|"Pixman RGBA + validate_surface_buffer"| MAIN
```

---

## 6. Verified Facts vs. Proposed Decisions vs. Unvalidated Hypotheses

| ID | Classification | Statement | Verification / Next Action |
|---|---|---|---|
| **F1** | **Verified Fact** | `spheradian` `main` (`07695db`) separates pure logic into `crates/spheradian-core` (`1,075 LOC`), compiles natively and for `wasm32`, enforces `unsafe_code = "forbid"`, and passes `61/61` tests (`cargo test --locked`). | Verified via Cargo build, clippy, and test suite. |
| **F2** | **Verified Fact** | Live `F2` Planisphere toggle, MRU `Alt+Tab`, `Alt+Space` search, idle `ControlFlow::Wait`, UV pointer routing, GPU `device_lost` `WaylandServer` preservation, and `XWaylandPolicy::IsolatedPerDomain` + `ExtensionPolicy::OutOfProcessIpcOnly` defaults are merged on `main` (`07695db`). | Verified in `src/main.rs`, `src/security.rs`, and `crates/spheradian-core`. |
| **F3** | **Verified Fact** | `src/security.rs` defines 5 `TrustDomain` variants, while `README.md` prose still mentions 4 domains and `WaylandServer` clients still receive `TrustDomain::TrustedWork`. | Verified by reading `src/security.rs` and `README.md`. |
| **F4** | **Verified Fact** | `spheradianos` PR `#46` (`e15ea9a`) is rebased onto `origin/main` (`94f9533`), uses Debian `sid` + `trixie` Plymouth pin, passes `132/132` unit tests, and pins `spheradian` `07695db`. | Verified via `git log`, `shellcheck`, and `python3 -m unittest`. |
| **D1** | **Proposed Decision** | Reorganize `spheradian` into strict multi-crate boundaries (`core`, `security`, `ipc`, `input`, `compositor`, `render`, `shell`) and publish the 20-document Visual & Architectural Plan (`docs/design/00..19`) before any new feature code is written. | Tracked in `docs/design/18-design-decisions.md` & `19-implementation-contract.md`. |
| **D2** | **Proposed Decision** | Formalize `brush`-backed `spheradian-shell` (`ADR-017`) and out-of-process extensions (`R-2`) over a capability-gated Unix socket (`spheradian-ipc`), with zero third-party code in the compositor process. | Tracked in `docs/design/09`, `10`, `18`, `19`. |
| **H1** | **Unvalidated Hypothesis** | Switching from Pixman SHM copies to DMA-BUF + `ADR-009` render levels keeps 20-window compositing `<= 16.6 ms` (P95) on `ADR-014` reference hardware (`R1`/`R2`/`R3`). | Requires M2 hardware benchmark (see `docs/design/12` & `17`). |
| **H2** | **Unvalidated Hypothesis** | Combining Planisphere 2D (`F2`), `< 1 s` `Home` recenter, and WCAG AA non-color trust borders reduces user spatial disorientation to `0%` in M2 usability testing (`ADR-016` §5.3). | Requires Stage 2 & Stage 3 human usability study (`docs/design/16`). |
| **H3** | **Unvalidated Hypothesis** | Rootless per-domain XWayland startup latency and RAM overhead stay within `ADR-014` Tier `T1` (`2–4 GiB`) limits when isolated to non-`CoreVault` domains. | Requires Stage 3 isolated XWayland benchmark (`docs/design/12` & `16`). |

---

## 7. Next Step: CAD-Grade Design Before Code

All architectural, visual, behavioral, security, accessibility, performance, recovery, and testing decisions are specified in the authoritative `docs/design/` package (`00-design-charter.md` through `19-implementation-contract.md`). No new production code will be implemented until the maintainer reviews and approves `docs/design/`.
