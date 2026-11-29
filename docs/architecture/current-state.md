# Spheradian & SpheradianOS — Current State Architecture Audit (Phase 0)

**Audit Date:** 2026-11-29  
**Repositories Audited:** `spheradian/spheradian` and `spheradian/spheradianos`  
**Security Scope Note:** Per `AGENTS.md` and `SECURITY.md`, detailed threat models, vulnerability analyses, exploit proofs-of-concept, and internal hardening notes are maintained exclusively in the private `spheradian/security` repository. This public document records only architectural structure, verified code/configuration facts, public policy baselines, and non-sensitive engineering risks.

---

## 1. Executive Summary & Branch State Snapshot

Both repositories are actively evolving and currently have **divergent feature branches** open alongside their `main` branches. Any architectural alignment or implementation plan must distinguish between what is merged on `main` and what exists in open pull requests:

- **`spheradian/spheradian`**
  - **`main` (`ada4b84` locally; `origin/main` updated to `fe134ad` via merged PR `#44`):** Single-process `wgpu` + `winit` spherical 3D desktop prototype (`v0.0.1`), running against built-in demo window surfaces. Compiles natively (Linux primary; PR `#44` dropped BSD CI jobs to focus on Linux) and for `wasm32-unknown-unknown` (browser demo). `unsafe_code = "forbid"` at the crate level.
  - **Open PR #43 (`feat/smithay-wayland-compositor`, `15cfc5c`, checked out locally):** Embeds a `smithay 0.7` Wayland compositor server (`src/wayland.rs`, 567 LOC) inside the `winit`/`wgpu` renderer, enabling real `xdg_toplevel` Wayland clients via Pixman SHM import and basic keyboard/pointer forwarding. Brings `src/` to **7,022 LOC** across 11 files (`src/main.rs` is 3,366 LOC). All **44/44** unit tests pass (`cargo test --locked`).
- **`spheradian/spheradianos`**
  - **`origin/main` (`94f9533`):** Debian `trixie` (`minbase`, `amd64`) `live-build` ISO recipe with zero-prompt GRUB-EFI/ISOLINUX, Plymouth `spheradian` (~18 KiB) and `spheradian-still` boot splashes, `boot-watch` + fault-injection harness, `cage` + `seatd` + `foot` fallback session (`spheradian-session`), container-built `spheradian` binary pinned to `c60b694` (`docker.io/library/rust:1.100.0-trixie`), accepted ADRs `001`–`007` and `009`, and proposed ADRs `010`–`012` and `014`–`017`.
  - **Open PR #46 (`feat/b5-boot-audio-brush-sid`, `9d98315`, checked out locally):** Branched prior to PRs `#20`–`#43` on `origin/main`. Switches `auto/config` to Debian `sid` with a `trixie` Plymouth APT pin (addressing issue `#45`), adds procedural boot audio (`src/audio-synth`, PipeWire/WirePlumber/ALSA packages), adds `brush` shell integration (`scripts/build-brush.sh`, `config/hooks/live/9010-spheradianos-brush-shell.hook.chroot`), sets `SPHERADIAN_AUTO_SPAWN=1` in `spheradian-session`, and reverts `scripts/build-spheradian.sh` to host `cargo` pinned to `ada4b84`. All **74/74** Python unit tests pass (`python3 -m unittest discover -s tests -v`).

**Key Reality Check:** Neither repository yet enforces OS-level process/domain isolation (scheduled for Milestone **M5**), neither provides a functional 2D spatial presentation (Planisphere, proposed in `ADR-015`, is unimplemented; fallback today is `cage -- /usr/bin/foot`), and `spheradian` still runs inside `winit` (and inside `cage` on SpheradianOS) rather than owning DRM/KMS directly.

---

## 2. Repository Inventory

### 2.1 `spheradian/spheradian`

- **License & Governance:** `Apache-2.0` (`LICENSE`, `NOTICE`), `TRADEMARKS.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `AGENTS.md`, `deny.toml`, `.coderabbit.yaml`.
- **Crate Structure:** Single binary crate (`spheradian`, `v0.0.1`, Rust edition `2021`, MSRV `1.88`, `Cargo.lock` committed).
- **Source Modules (`src/` — 7,022 total lines on PR #43):**

| File | LOC | Role |
|---|---:|---|
| `src/main.rs` | 3,366 | `winit` event loop (`ControlFlow::Poll`), `wgpu` setup/recovery, render passes, input handling, Wayland event integration (PR #43), demo setup |
| `src/security.rs` | 738 | `TrustDomain`, `SecurityPolicy`, `SecureClipboardVault`, `validate_surface_buffer`, `SecurityAuditReport`, pure-Rust SHA-256 attestation |
| `src/wayland.rs` | 567 | *(PR #43 only)* Embedded `smithay 0.7` Wayland server (`wl_compositor`, `wl_shm`, `xdg_shell`, `wl_seat`, `wl_output`, `PixmanRenderer`) |
| `src/window3d.rs` | 445 | `SphericalWindow`, `SphericalPatch`, curved `16x12` mesh builder, ray intersection, `WindowSurfaceProvider` trait, demo RGBA generator |
| `src/galaxy.rs` | 356 | `Galaxy`, `demo_universe()`, `ViewContext`, visibility states (`HIDDEN`, `BEACON`, `HALO`, `POPULATED`, `MAPPED`, `DIMMED`) |
| `src/sphere_env.rs` | 324 | Geodesic grid, galaxy halo grids, and procedural volumetric code rain geometry |
| `src/camera.rs` | 319 | `SphereCamera`, damped yaw/pitch/flight interpolation, `view_proj_matrix`, `screen_ray` |
| `src/shader.wgsl` | 299 | Unified WGSL pipeline (grid, glyph rain, curved window + compositor-drawn trust-domain borders + lockdown blanking) |
| `src/overview.rs` | 221 | `CosmicOverview` orbit/zoom camera, `pick_galaxy`, `trust_links` constellation graph |
| `src/warp.rs` | 201 | `WarpGesture` left+right mouse chord state machine and `aim_target` |
| `src/minimap.rs` | 186 | `MiniGlobeHud` bottom-right / expandable 3D mini-globe viewport and picking |

- **Direct Dependencies (`Cargo.toml`):**
  - Cross-platform: `bytemuck 1.21` (`derive`), `glam 0.34`, `log 0.4`, `wgpu 30.0`, `winit 0.30`.
  - Non-`wasm32`: `env_logger 0.11`, `pollster 1.0`, `smithay 0.7` (`default-features = false`, `features = ["wayland_frontend", "renderer_pixman"]` — added in PR #43).
  - `wasm32`: `console_error_panic_hook 0.1`, `console_log 1.0`, `wasm-bindgen 0.2`, `wasm-bindgen-futures 0.4`, `web-sys 0.3`, `web-time 1.1`, `wgpu 30.0` (`webgl`).
- **Compiler & Profile Hardening (`Cargo.toml` & `src/main.rs`):**
  - `[lints.rust]`: `unsafe_code = "forbid"`.
  - `[lints.clippy]`: denies `unwrap_used`, `exit`, `print_stdout`, `print_stderr`, `todo`, `unimplemented`, `infinite_loop`, `await_holding_lock`, `mem_forget`, `lossy_float_literal`, `large_stack_arrays`, `fn_to_numeric_cast_any`, `dbg_macro`, etc.
  - `[profile.dev]` / `[profile.release]`: `overflow-checks = true`, `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`.
- **Build, Docs & CI:**
  - `scripts/build-web.sh` builds `docs/demo/pkg/` (`wasm32-unknown-unknown` + `wasm-bindgen`).
  - `.github/workflows/ci.yml`: `cargo fmt --all --check`, `cargo clippy --all-targets --locked -- -D warnings`, `cargo test --locked` (Rust `stable` and `1.88`), `cargo audit`, `cargo deny check` (`deny.toml`), BSD cross-checks (`x86_64-unknown-freebsd`, `x86_64-unknown-netbsd`, non-blocking `x86_64-unknown-openbsd` nightly), and `wasm32` clippy check.
  - Additional workflows: `codeql.yml`, `dependency-review.yml`, `scorecard.yml`, `zizmor.yml`, `add-to-project.yml`.

### 2.2 `spheradian/spheradianos`

- **License & Governance:** `Apache-2.0` (`LICENSE`), `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, `AGENTS.md`, `pyproject.toml`, `.pre-commit-config.yaml`, `.opengrep/spheradianos-rules.yaml`.
- **Directory Structure:**
  - `auto/`: `config`, `build`, `clean` (`live-build` configuration; `trixie` on `origin/main`, `sid` on PR #46).
  - `config/bootloaders/`: `grub-pc/` and `isolinux/` zero-prompt templates and theme art.
  - `config/package-lists/spheradianos-base.list.chroot`: curated package manifest with mandatory one-line justification comments above every package.
  - `config/hooks/live/`: SquashFS trim hook (`9000`), GRUB font subsetting (`9100`, `origin/main`), Plymouth `trixie` pin (`0005`, PR #46), `brush` default-shell hook (`9010`, PR #46).
  - `config/includes.chroot/`: systemd units (`spheradian-session.service`, `spheradian-session.slice`, `spheradianos-boot-watch.service`, `getty@tty1` drop-ins, test fault-injection units), `usr/lib/spheradianos/` runtime scripts (`spheradian-session`, `boot-watch`, `boot-timing`, `test-journal`), Plymouth themes (`spheradian`, `spheradian-still`), `initramfs-tools` hooks/scripts, `zram-generator.conf`, `etc/profile.d/spheradianos-boot-report.sh`.
  - `src/audio-synth/` *(PR #46 only)*: standalone Rust binary `spheradian-audio-synth` (`v0.1.0`, zero external dependencies) generating procedural PCM arrival audio.
  - `scripts/`: `build.sh`, `build-in-container.sh`, `build-spheradian.sh`, `build-brush.sh` *(PR #46)*, `boot-test.py`, `boot_timeline.py`, `gen-boot-assets.py`, `render-boot-preview.py`, `audit_packages.py`, `boot-budget.py`, `size-report.sh`, `run-qemu.sh`, `post-public-setup.sh`, `subset-grub-font.py`.
  - `tests/`: 74 `unittest` checks covering timeline math, splash generation, boot watch/fault handling, distro config, package audit, and boot audio (PR #46).
  - `docs/`: `ARCHITECTURE.md`, `BOOT-EXPERIENCE.md`, `DISTRO-DESIGN.md`, `ENGINEERING-PLAN.md`, `ORGANIZATION.md`, `PRODUCT-VISION.md`, `REFERENCES.md`, `architecture/` (`index.html`, `.excalidraw`), and `adr/` (ADR-001 through ADR-017, with ADR-008 and ADR-013 reserved).
- **CI Workflows:**
  - `.github/workflows/ci.yml`: `shellcheck`, `shfmt -d`, `ruff` (lint + format), `python3 -m unittest discover -s tests -v`, `actionlint`, `zizmor`, `opengrep`, `gitleaks`.
  - `.github/workflows/image-boot.yml`: builds `spheradian` in container (`trixie` on `origin/main`), builds ISO in Debian container, enforces M1 budgets (`<= 500 MiB` ISO, `<= 420` packages), and runs 9 headless QEMU boot checks (BIOS/UEFI, console, reduced-motion, `--fault fail`, `--fault stall`).

---

## 3. Map of Responsibilities & Boundary Analysis

### 3.1 Current Ownership Split

| Concern | `spheradian` (Desktop) | `spheradianos` (OS / Image) |
|---|---|---|
| 3D sphere, galaxies, camera, Mini-Globe, overview | Owned (`src/*.rs`, `shader.wgsl`) | — |
| Embedded Wayland protocol server (PR #43) | Owned (`src/wayland.rs`, Smithay) | — |
| Compositor-drawn trust borders, clipboard vault, lockdown | Owned (`src/security.rs`, `shader.wgsl`) | — |
| Host sysctl / env audit (`F12`) | Implemented (`src/security.rs`) | — |
| Debian `minbase` curation, `live-build`, bootloaders, Plymouth | — | Owned (`auto/`, `config/`, `scripts/`) |
| Session launch, cgroup QoS slice, `zram`, fallback terminal | — | Owned (`spheradian-session`, `systemd/`, `zram-generator.conf`) |
| Boot audio synthesis (PR #46) | — | Owned (`src/audio-synth/`) |
| Cross-cutting architecture ADRs (Planisphere 2D, render levels, `brush` shell) | Consumes | Authored (`docs/adr/ADR-009`, `ADR-015`, `ADR-017`) |

### 3.2 Overlaps, Improper Couplings, and Ambiguous Boundaries

1. **Process-Spawning Coupling (`SPHERADIAN_AUTO_SPAWN`):**
   - `spheradian/src/main.rs` (PR #43, lines 1043–1048) spawns `foot` directly inside `SpheradianRenderer::new()` when `SPHERADIAN_AUTO_SPAWN` is set.
   - `spheradianos` PR #46 sets `export SPHERADIAN_AUTO_SPAWN=1` in `spheradian-session`, yet pins `SPHERADIAN_SHA` to `ada4b84` (`main`, which has neither Smithay nor `SPHERADIAN_AUTO_SPAWN`).
   - **Boundary Issue:** Spawning initial session clients inside GPU renderer initialization violates single-responsibility and creates silent failures on GPU rebuilds (`adopt_session_state`). Session orchestration belongs in `spheradian-session` / a dedicated launcher after the Wayland socket is ready.
2. **Cross-Repository Pinning & Toolchain Drift:**
   - `spheradianos` `origin/main` builds `spheradian` inside a digest-pinned `rust:1.100.0-trixie` Podman container (PR `#31`, fixing `GLIBC_2.43` vs Debian `trixie` `2.41` mismatch) at SHA `c60b694`.
   - `spheradianos` PR #46 branched before PRs `#20`–`#43`, switched to host `cargo` without a container, and moved the pin to `ada4b84`.
3. **Architecture Documentation Asymmetry:**
   - Core desktop architectural contracts—GPU render levels (`ADR-009`), Planisphere 2D presentation (`ADR-015`), first-usable-build roadmap (`ADR-016`), and `brush` command layer (`ADR-017`)—exist only in `spheradianos/docs/adr/` and are not yet mirrored or referenced in `spheradian`.
4. **Nested Compositor-in-Compositor (`cage` -> `winit` -> Smithay):**
   - `spheradianos` runs `cage -s -- /usr/bin/spheradian` on `seatd`. Adding `smithay` inside `spheradian` (PR #43) creates a nested Wayland compositor inside `cage` instead of direct DRM/KMS ownership (planned for Milestone **M2**).
5. **OS Telemetry Inside Desktop Security Module:**
   - `spheradian/src/security.rs` directly parses Linux `/proc/sys/kernel/*` and `/proc/self/maps` alongside compositor policy and shader attestation.

### 3.3 Missing, Incomplete, or Prototyped Components

- **No 2D Mode / Planisphere (`ADR-015`):** No `Presenter` abstraction exists; 2D fallback is an external `cage -- /usr/bin/foot` terminal session, losing all window state and spatial context.
- **No Direct DRM/KMS Backend:** Smithay in PR #43 has only `wayland_frontend` and `renderer_pixman` enabled; no `udev`/`libinput`/`drm`/`gbm` session backend.
- **No Zero-Copy DMA-BUF:** PR #43 imports SHM buffers via `PixmanRenderer`, copies pixels to `Vec<u8>`, validates bounds, and uploads via `wgpu::Queue::write_texture`.
- **Incomplete Window Lifecycle & Input:**
  - No compositor-initiated window close, minimize, maximize, resize/configure, or stacking order management.
  - `XdgShellHandler::new_popup`, `grab`, and `reposition_request` are no-ops.
  - Pointer clicks forward hardcoded surface coordinates `(10.0, 10.0)` (`src/main.rs:2982`) instead of computing exact UV-to-pixel coordinates from the spherical raycast hit.
  - Wayland `wl_data_device` / clipboard selection is unimplemented; `SecureClipboardVault` operates only on static demo payloads.
- **No Keyboard-First Navigation or Search:** No `Alt+Tab` window switcher, no focus history stack, no universal search, no launcher, no polar dock, no `spheradian-shell` command layer (`ADR-017`).
- **No Performance Scaling or Idle Discipline:**
  - Native event loop runs `ControlFlow::Poll` and requests a redraw unconditionally in both `RedrawRequested` and `about_to_wait`, consuming GPU/CPU continuously while idle.
  - `constellation_buffer` is allocated once at startup sized for the initial demo window count; no dynamic resizing, culling, LOD, or `low`/`medium`/`high` render levels (`ADR-009`).
  - No reduced-motion handling inside `spheradian` (only Plymouth implements `spheradian.motion=reduced`).
- **No Runtime Trust-Domain Enforcement:** PR #43 hardcodes every Wayland client to `TrustDomain::TrustedWork`. Per-domain kernel isolation (`namespaces`, `seccomp`, `cgroups v2`) is unimplemented until M5.
- **Device-Loss Recovery Drops Wayland Session:** `SpheradianRenderer::adopt_session_state()` zips demo windows by index and drops `previous.wayland`, losing any active `WaylandServer` and client windows on GPU reset.

### 3.4 Resolved Architectural Decisions (R-1 to R-4)

1. **R-1 — XWayland Compatibility (`XWaylandPolicy::IsolatedPerDomain`):** Retain XWayland compatibility for legacy Linux applications via an explicit per-domain policy (`IsolatedPerDomain` as the pragmatic default, strictly disallowed inside `CoreVault`, while `XWaylandPolicy::Disabled` remains available via `SecurityPolicy::maximum_hardened()`).
2. **R-2 — Pragmatic & Secure Extensibility (`ExtensionPolicy::OutOfProcessIpcOnly`):** Keep third-party in-process compositor plugins strictly forbidden (`disable_shell_extensions = true`) so extensions never run inside the compositor address space, while enabling themes, widgets, launchers, and scripts out-of-process over typed, capability-gated IPC (aligned with `ADR-017`).
3. **R-3 — Debian `sid` Base for `spheradianos`:** Standardize `spheradianos` on Debian `sid` (retaining the `trixie` Plymouth APT pin while issue `#45` is open) and restore a digest-pinned `sid`-matching Rust container build in `scripts/build-spheradian.sh`.
4. **R-4 — Defer BSD Targets:** Defer FreeBSD, NetBSD, and OpenBSD targets to focus engineering effort on Linux, Wayland, and Smithay (already reflected by merged PR `#44` `fe134ad` on `origin/main`).

---

## 4. Current Architecture

### 4.1 Component Diagram

```mermaid
flowchart TB
    subgraph OS["spheradianos (Debian live-build ISO)"]
        direction TB
        BOOT["GRUB-EFI / ISOLINUX (timeout=0)"] --> KERN["Linux Kernel + simpledrm"]
        KERN --> PLY["Plymouth spheradian / spheradian-still + boot-watch"]
        PLY -->|"tty1"| SESS["spheradian-session.service (spheradian-session.slice)"]
        SESS -->|"normal"| CAGE["cage -s -- /usr/bin/spheradian"]
        SESS -->|"fallback=1 or exit != 0"| FOOT["cage -s -- /usr/bin/foot"]
        AUDIO["spheradian-boot-audio (PR #46)"] -.->|"PipeWire / ALSA"| SESS
    end

    subgraph DE["spheradian (Single-Process Binary, PR #43)"]
        direction TB
        MAIN["main.rs (3,366 LOC: winit Poll Loop, wgpu Pipelines, Input, State)"]
        WL["wayland.rs (Smithay Display, xdg_shell, wl_shm, PixmanRenderer)"]
        SCENE["galaxy.rs + window3d.rs + sphere_env.rs"]
        NAV["camera.rs + minimap.rs + overview.rs + warp.rs"]
        SEC["security.rs (TrustDomain, SecurityPolicy, ClipboardVault, SHA-256, /proc audit)"]
        WGSL["shader.wgsl (Grid, Code Rain, Curved Window + Trust Border)"]

        MAIN --> WL
        MAIN --> SCENE
        MAIN --> NAV
        MAIN --> SEC
        MAIN --> WGSL
    end

    CAGE -->|"hosts windowed"| MAIN
    WL -->|"Pixman RGBA copy + validate_surface_buffer"| MAIN
```

### 4.2 Startup Flow

```mermaid
sequenceDiagram
    autonumber
    participant FW as BIOS / UEFI
    participant BL as GRUB / ISOLINUX
    participant PLY as Plymouth + boot-watch
    participant SYS as systemd + spheradian-session
    participant APP as spheradian (winit + wgpu)
    participant WL as WaylandServer (PR #43)

    FW->>BL: Boot (0s prompt)
    BL->>PLY: Load kernel + initrd (quiet splash)
    PLY->>SYS: Reach multi-user.target
    SYS->>APP: Start cage -s -- /usr/bin/spheradian
    APP->>APP: verify_shader_source_integrity(shader.wgsl)
    APP->>APP: Create wgpu adapter/device + 9 demo windows
    APP->>WL: WaylandServer::start() (bind wayland-N)
    opt SPHERADIAN_AUTO_SPAWN set (PR #43)
        APP->>WL: Spawn foot with WAYLAND_DISPLAY=wayland-N
    end
    alt /usr/bin/spheradian missing, fails, or spheradian.fallback=1
        SYS->>SYS: Fallback to cage -s -- /usr/bin/foot
    end
```

### 4.3 Window Lifecycle Flow (PR #43)

1. **Startup Demo State:** `SpheradianRenderer::new()` populates 9 procedural demo windows across galaxies using `generate_demo_window_rgba()`.
2. **Client Creation (`Created`):** On the first `xdg_toplevel` `new_toplevel`, `poll_wayland_events()` purges all non-Wayland demo windows (`self.windows.retain(|e| e.wayland_id.is_some())`), creates a 512x340 placeholder `wgpu::Texture`, assigns `TrustDomain::TrustedWork`, places the window in the current galaxy, and focuses it.
3. **Buffer Commit (`Committed`):** `WaylandState::commit` imports the client's `wl_shm` buffer via `PixmanRenderer::import_shm_buffer`, copies it to an `Abgr8888` buffer, validates dimensions (`<= 4096x4096`) and byte length via `validate_surface_buffer()`, and emits `WaylandWindowEvent::Committed`. `main.rs` updates or recreates the `wgpu::Texture`.
4. **Move / Depth / Focus:** Dragging with the left mouse button updates `(azimuth, elevation)` on the spherical shell; scrolling over a hovered window changes `radius` (`4.0 m`–`24.5 m`). Clicking a window sets `focused_window` and calls `WaylandServer::focus_window(wid)`.
5. **Destruction (`Destroyed`):** `toplevel_destroyed` removes the window from `self.windows` and resets `focused_window` to `Some(0)` if non-empty.

### 4.4 Rendering & Input Flow

- **Frame Loop:** `main()` sets `ControlFlow::Poll` (native) and `about_to_wait` calls `request_redraw()` every loop turn. Each `RedrawRequested` polls `device.poll(PollType::Poll)`, drains Wayland events, updates camera/minimap damping, and executes the main 3D render pass (geodesic grids, volumetric matrix rain, curved windows, overview constellation links) plus the Mini-Globe HUD render pass.
- **Input Routing:** Compositor shortcuts (`L` lockdown, `G` Mini-Globe, `U` Cosmic Zoom-Out, `F`/`F11` fullscreen, `Ctrl+PgUp/PgDn`/`Ctrl+1..9` galaxy travel, `Ctrl+Shift+C/V` vault, `WASD`/`QE` flight) are handled in `main.rs`. When a Wayland window is focused and `!free_look_mode`, unconsumed keys are mapped via `winit_keycode_to_evdev()` and forwarded via `WaylandServer::send_key()`. Left-clicking a Wayland window currently sends `send_pointer_motion(wid, 10.0, 10.0)` and `send_pointer_button(0x110, ...)`.

### 4.5 Trust Domains & Permissions (Current State)

- `TrustDomain` defines 5 ordered variants in `src/security.rs` (`DisposableRed < UntrustedNet < IsolatedApp < TrustedWork < CoreVault`), whereas `README.md` describes 4 domain names (`CORE-VAULT`, `TRUSTED`, `SANDBOX`, `QUARANTINE`).
- `fs_window` in `src/shader.wgsl` renders colored borders from `WindowStateUniform.trust_color` and blanks all surfaces when `lockdown_active` is toggled (`L`).
- `SecureClipboardVault` enforces Biba-like integrity rules (`can_transfer_clipboard_to`) with single-use auto-wipe, currently exercised only with synthetic strings and unit tests.
- **OS Enforcement:** None yet; all real Wayland clients share the host user's UID/session and are tagged `TrustedWork`.

### 4.6 Cross-Repository Integration Points

- **Pinned Build (`scripts/build-spheradian.sh`):** Clones `spheradian/spheradian` at `SPHERADIAN_SHA`, builds release binary, stages to `config/includes.chroot/usr/bin/spheradian`.
- **Session Launcher (`config/includes.chroot/usr/lib/spheradianos/spheradian-session`):** Launches `cage -s -- /usr/bin/spheradian` under `spheradian-session.service` (`spheradian-session.slice` with `CPUWeight=500`, `IOWeight=500`, `MemoryLow=256M`), falling back to `foot` on failure or `spheradian.fallback=1`.
- **Kernel Command-Line Switches:** `spheradian.motion=reduced`, `spheradian.fallback=1`, `spheradian.session=console` (implemented); `spheradian.render=low|medium|high|off` (planned in ADR-009).

---

## 5. Verified Facts vs. Explicit Hypotheses

| ID | Classification | Statement | Verification / Next Action |
|---|---|---|---|
| F1 | **Verified Fact** | `spheradian` PR #43 compiles and passes 44/44 unit tests with `unsafe_code = "forbid"` and `unwrap_used = "deny"` (outside tests). | Verified directly via `cargo test --locked`. |
| F2 | **Verified Fact** | `spheradianos` PR #46 passes 74/74 Python `unittest` checks; `origin/main` has container-pinned build + UEFI QEMU boot tests not yet merged into PR #46. | Verified via `git log`, `unittest`, and workflow inspection. |
| F3 | **Verified Fact** | Native `main()` uses `ControlFlow::Poll` and unconditional `request_redraw()`, causing continuous frame rendering when idle. | Verified in `src/main.rs:3093,3102,3133`. |
| F4 | **Verified Fact** | PR #43 uses Pixman SHM CPU copies, hardcodes `TrustDomain::TrustedWork`, sends fixed `(10.0, 10.0)` pointer clicks, and drops `WaylandServer` on GPU recovery. | Verified in `src/wayland.rs` and `src/main.rs`. |
| H1 | **Hypothesis** | Pixman SHM copying + unconditional redraw will fail the 60 FPS / 20-window and low-idle-GPU targets on ADR-014 modest hardware (R1/R2). | **Task:** Build a 20-client Wayland headless/GPU benchmark in CI and measure frame times + idle CPU/GPU on reference hardware. |
| H2 | **Hypothesis** | `spheradian/files` (`spheradian-files`) is still a standalone browser concept not yet packaged or IPC-integrated for M3. | **Task:** Audit `/home/fabio/Dev/spheradian-files` before M3 scheduling. |
| H3 | **Hypothesis** | Proposed ADRs `010`–`012` and `014`–`017` represent intended direction, though `ADR-014`–`017` remain marked `Proposed`. | **Task:** Maintainer review to ratify or revise proposed ADRs and reserve/author `ADR-008` and `ADR-013`. |
| H4 | **Hypothesis** | `spheradian-session` running `spheradian` inside `cage` adds compositor latency/memory overhead vs. direct Smithay DRM/KMS. | **Task:** Benchmark M1 nested `cage` session RAM/frame time against M2 direct DRM/KMS prototype per ADR-014. |

---

## 6. Risk Assessment Matrix (Public-Safe)

| Category | Risk | Severity | Evidence | Mitigation Direction |
|---|---|---|---|---|
| **Security Architecture** | Trust domains are visual/policy prototypes only; all Wayland clients run as `TrustedWork` in one user context | High | `src/main.rs:1834`, `README.md` | Keep public disclaimers explicit until M5; bind client sockets to domain sandboxes via `SO_PEERCRED`/launcher |
| **Security Architecture** | Hard-fail `.expect()` / `panic!()` in `main.rs` (`432`, `932`, `2519`, `2639`, `3132`) can terminate the graphical session | High | `src/main.rs` | Replace runtime `expect`/`panic` with typed error propagation and automatic downgrade to Planisphere 2D |
| **Security Architecture** | Policy conflicts on XWayland and extension boundaries could cause rework or bypasses | Medium | `security.rs` vs target reqs | Resolve maintainer policy upfront; enforce out-of-process IPC for any extensibility (`ADR-017`) |
| **Performance** | `ControlFlow::Poll` + continuous `request_redraw()` drains battery and pegs GPU/CPU when idle | High | `src/main.rs:3093-3133` | Switch to `ControlFlow::Wait` / dirty-region invalidation; redraw only on input, animation, or client surface commit |
| **Performance** | CPU SHM copy per Wayland commit + static `constellation_buffer` sizing | High | `src/wayland.rs:206-225`, `src/main.rs:1033` | Implement zero-copy DMA-BUF import, surface damage tracking, and dynamically resized GPU buffers |
| **Performance** | No render levels (`ADR-009`), culling, or LOD for 20+ windows on low-end GPUs | Medium | `src/main.rs`, `src/shader.wgsl` | Implement `low`/`medium`/`high` render levels, frustum/horizon culling, and distant window LOD |
| **Usability / UX** | No 2D mode (Planisphere) inside compositor; fallback drops to bare `foot` terminal | High | `spheradian-session`, `ADR-015` | Implement `Presenter` trait + Planisphere 2D mode preserving all window/workspace state |
| **Usability / UX** | No `Alt+Tab`, focus history, universal search, or <= 2-keystroke window focusing | High | `src/main.rs` | Build deterministic focus stack, `Alt+Tab` switcher, and keyboard-first universal search overlay |
| **Usability / UX** | Hardcoded `(10.0, 10.0)` Wayland pointer click & missing `xdg_popup` break interactive apps | High | `src/main.rs:2982`, `src/wayland.rs:276` | Map spherical raycast `(u, v)` to surface coordinates and implement `xdg_popup` positioning |
| **Usability / UX** | No reduced-motion mode or WCAG AA HUD labels inside `spheradian` (titles sit in host window titlebar) | Medium | `src/main.rs:1160` | Add compositor-owned HUD bar/mini-map labels, canonical snap anchors, and `spheradian.motion=reduced` support |
| **Maintainability** | 3,366-LOC `main.rs` monolith mixing event loop, wgpu, Wayland, input, and policy | High | `src/main.rs` | Split into a Cargo workspace enforcing strict crate dependency boundaries |
| **Maintainability** | Branch drift between `spheradianos` `origin/main` and PR #46 (`trixie` vs `sid`, reverted container build) | High | `scripts/build-spheradian.sh`, `auto/config` | Rebase PR #46 onto `origin/main`, restore container build, align `SPHERADIAN_SHA` |
| **Compatibility** | Nested `cage -> winit -> smithay` prevents direct DRM/KMS, multi-monitor, and HiDPI control | Medium | `spheradian-session`, `Cargo.toml` | Implement direct Smithay DRM/KMS backend for SpheradianOS while keeping `winit` for nested dev/web |

*(Note: Detailed security threat analyses, capability-escape test scenarios, and hardening specifics are tracked exclusively in `spheradian/security`.)*

---

## 7. Gap Analysis Against Target Architecture

| Target Module | Current State | Dependency-Rule Violations | Key Gaps to Close |
|---|---|---|---|
| `spheradian-core` | Scattered across `galaxy.rs`, `window3d.rs`, `camera.rs`, `warp.rs`, `overview.rs`, `main.rs` | `window3d.rs` imports `wgpu::Buffer`/`BindGroup`; `overview.rs` & `galaxy.rs` are pure | Extract pure domain IDs, workspace/galaxy model, focus history, layout/snap math, and `ADR-009` render-level selector with zero `wgpu`/Wayland/FS/net deps |
| `spheradian-compositor` | `src/wayland.rs` (PR #43 only) + inline event handling in `main.rs` | Coupled directly into `SpheradianRenderer` in `main.rs` | Add `xdg_popup`, resize/minimize/maximize, stacking, UV pointer hit-testing, clipboard/data-device, DMA-BUF, and DRM/KMS backend |
| `spheradian-render` | `main.rs` + `shader.wgsl` + `sphere_env.rs` + `minimap.rs` | Tightly coupled to `winit::Window`, `WaylandServer`, and `fs` via `security.rs` | Introduce `Presenter` trait (`SpherePresenter` via `wgpu` + `PlanispherePresenter` via Pixman/GLES2), dirty-region idle redraw, culling, LOD, render levels |
| `spheradian-input` | `InteractionState` + `WindowEvent` match arms in `main.rs` + `winit_keycode_to_evdev` in `wayland.rs` | Mixed with rendering and Wayland dispatch | Centralize keybindings, gamepad/controller support, `Alt+Tab`, focus history, and trusted input path |
| `spheradian-shell` | Window-title status string + `MiniGlobeHud` only | No shell crate or IPC server | Build universal search, task switcher, persistent 2D mini-map/HUD, named region anchors, permission viewer, and `ADR-017` IPC |
| `spheradian-security` | `src/security.rs` (5 domains, policy struct, MAC vault, SHA-256, `/proc` reader) | Mixes compositor MAC policy with OS `/proc` reading | Separate pure capability/domain authority from OS probes; enforce per-domain capabilities, audit event stream, and revocation |
| `spheradian-plugins` / IPC | Explicitly disabled (`disable_shell_extensions = true`) | N/A | Keep in-process extensions forbidden; design out-of-process capability-gated IPC (`spheradian-ipc`) for `spheradian-shell` / external tools |
| `spheradianos-platform` | `spheradian/spheradianos` (`live-build`, systemd, Plymouth, `audio-synth`, QEMU CI) | `spheradian-session` sets `SPHERADIAN_AUTO_SPAWN` for renderer to spawn `foot` | Reconcile PR #46 onto `origin/main`, remove renderer-side spawning, formalize CLI/cmdline/state contracts, add `aarch64` CI and perf gates |

---

## 8. Cross-Repository Alignment Plan

### 8.1 Stable Versioned Contracts (`spheradian` <-> `spheradianos`)

1. **Session Launch & Fallback Contract (`v1`):**
   - `spheradianos` invokes `/usr/bin/spheradian` with explicit CLI flags (`--mode=sphere|planisphere`, `--render-level=auto|low|medium|high`, `--reduced-motion`) derived from kernel cmdline/hardware state, and exports `WAYLAND_DISPLAY` for session apps.
   - `spheradian` removes `SPHERADIAN_AUTO_SPAWN` child spawning from `SpheradianRenderer::new()`; `spheradian-session` (or a dedicated session launcher) starts initial user applications once the Wayland socket is ready.
   - Non-zero exit or missing GPU triggers automatic in-compositor downgrade to Planisphere 2D first, reserving external terminal fallback (`foot`) strictly for catastrophic failure.
2. **Kernel Command-Line Contract (`v1`):**
   - Standardize `spheradian.motion=reduced`, `spheradian.render=low|medium|high|off`, `spheradian.mode=sphere|planisphere`, `spheradian.fallback=1`, `spheradian.session=console`.
3. **Persisted Render-Level & Crash-Downgrade State (`v1`, ADR-009):**
   - Versioned state file (`$XDG_STATE_HOME/spheradian/render-state.json`) tracking last active render level and crash-loop downgrade cap, shared cleanly between `spheradian` and `spheradian-session`.
4. **Build & Packaging Contract (`v1`):**
   - Standardize `spheradianos` on Debian `sid` (per R-3) and restore a digest-pinned `sid`-matching Rust container build in `scripts/build-spheradian.sh` (preserving PR #31's glibc matching) while keeping `SPHERADIAN_SHA` updated; add `aarch64` cross-check in `spheradian` CI ahead of M6.
5. **Typed IPC Control Contract (`v1`, aligned with ADR-017):**
   - `spheradian-ipc` crate defining versioned, serializable messages over a Unix domain socket authenticated via `SO_PEERCRED` / capability tokens for `spheradian-shell`, launcher, and permission management.

### 8.2 Target Cargo Workspace Layout (`spheradian/spheradian`)

Transition `spheradian` from a single crate into a Cargo workspace with enforced dependency rules:

- `crates/spheradian-core` *(pure logic: IDs, `SphericalPatch`, `Planisphere` 2D projection, galaxies/regions, focus history, snap grid, render-level selector — zero `wgpu`/Wayland/FS/net)*
- `crates/spheradian-security` *(single authority for `TrustDomain`, `CapabilitySet`, `SecureClipboardVault`, surface validation, audit events)*
- `crates/spheradian-ipc` *(versioned control/status/permission messages)*
- `crates/spheradian-input` *(keymaps, chords, `Alt+Tab`, controller/keyboard navigation, trusted input routing)*
- `crates/spheradian-compositor` *(Smithay Wayland server, `xdg_shell` + popups, DMA-BUF + SHM, DRM/KMS + nested backend)*
- `crates/spheradian-render` *(`Presenter` trait, `wgpu` Sphere presenter, Pixman/GLES2 Planisphere 2D presenter, dirty regions, culling, LOD, shaders)*
- `crates/spheradian-shell` *(HUD, 2D mini-map, universal search, task switcher, region anchors, permission viewer, IPC server)*
- `src/main.rs` *(thin binary entrypoint wiring `core`, `security`, `compositor`, `render`, `input`, `shell`)*

---

## 9. 90-Day Prioritized Backlog & Specialized Agent Execution Plan

### Phase 1 (Days 1–30): P0 Foundation, Branch Alignment & Usable 2D/Compositor

| ID | Workstream / Task | Owner Agent | Deps | Est | Acceptance Criteria |
|---|---|---|---|---|---|
| **P0-1** | Rebase `spheradianos` PR #46 onto `origin/main`, standardize Debian `sid` + `trixie` Plymouth pin (R-3), restore `sid`-matched container build (`build-spheradian.sh`) | Platform / OS Agent | R-3 resolved | S | `ci.yml` + `image-boot.yml` pass; ISO `<= 500 MiB`, `<= 420` pkgs |
| **P0-2** | Remove `SPHERADIAN_AUTO_SPAWN` from `SpheradianRenderer::new()` & separate workspace crates (`core`, `security`, `render`, `compositor`, `input`, `shell`, `ipc`) | Architect / Core Agent | — | M | `spheradian-core` compiles with zero `wgpu`/Wayland/FS/net deps; all 44+ tests pass |
| **P0-3** | Replace `ControlFlow::Poll` + unconditional `request_redraw` with dirty-region/event-driven redraw; remove runtime `expect()`/`panic!()` in compositor loop | Renderer & Perf Agent | P0-2 | M | Idle CPU < 2% and idle GPU near 0% when scene static; zero compositor panics on simulated GPU/shader error |
| **P0-4** | Complete Smithay window lifecycle in `spheradian-compositor`: close/minimize/maximize, resize/configure, `xdg_popup`, stacking, UV-to-surface pointer coords, isolated per-domain XWayland (R-1), preserve `WaylandServer` across GPU recovery | Compositor Agent | P0-2 | L | Real Wayland & isolated XWayland apps open menus, resize, accept accurate clicks, and survive simulated GPU reset |
| **P0-5** | Implement `Presenter` trait + minimal **Planisphere 2D mode** (`ADR-015`) with live Sphere <-> 2D toggle (`F2`/command) preserving windows, focus, and workspaces | Renderer & Perf Agent | P0-2, P0-4 | L | Toggling 3D <-> 2D keeps exact window list, focus, and state; runs on Pixman CPU renderer in headless CI |
| **P0-6** | Keyboard navigation (`Alt+Tab`, deterministic focus history, workspace jump, `Esc` recovery) + **Universal Search** overlay (`Super`/`/`): index apps, open windows, workspaces, commands | Input & UX Shell Agent | P0-2, P0-5 | M | Any open window focusable in `<= 2` keyboard interactions in both 2D and Sphere modes |

### Phase 2 (Days 31–60): P1 Productive Sphere, Orientation & Performance

| ID | Workstream / Task | Owner Agent | Deps | Est | Acceptance Criteria |
|---|---|---|---|---|---|
| **P1-1** | Persistent 2D Mini-Map & Orientation HUD (WCAG AA contrast, current region/galaxy, open window count, focus indicator, directional return marker, accessible text labels) | Input & UX Shell Agent | P0-5, P0-6 | M | Users can answer "where am I / what is open / how to return" in `< 1 s`; toggleable by shortcut without obscuring active window |
| **P1-2** | Named Regions & Canonical Anchors ("Development", "Communication", "Research", "Monitoring"), rotation limits, snap-to-grid, overlap prevention | Architect / Core + UX Agent | P0-2, P1-1 | M | Reaching any region via search, shortcut, mini-map, or rotation yields identical state; 20 windows remain distinguishable |
| **P1-3** | Focus Restoration & Safety Commands: "Return Home", "List All Windows", "Bring Lost Window to Focus", "Undo Last Spatial Action", plus `spheradian.motion=reduced` | Input & UX Shell Agent | P0-6, P1-2 | S | Property tests confirm no unreachable or irrecoverable spatial state; zero unconsented camera motion in reduced-motion mode |
| **P1-4** | Zero-copy DMA-BUF Wayland import + `ADR-009` render levels (`low`/`medium`/`high`) + frustum/horizon culling + LOD + dynamic constellation buffer + CI perf benchmarks | Compositor + Renderer Agent | P0-3, P0-4 | L | `>= 60 FPS` with 20 active windows at `medium`/`high` on reference hardware; automated benchmark regression gate in CI |
| **P1-5** | Direct Smithay DRM/KMS backend (remove `cage` nesting on SpheradianOS) + `aarch64` CI build check (`ADR-014`) | Compositor + Platform Agent | P0-4, P0-5 | L | `spheradian` boots directly on `seatd`/DRM in QEMU (`amd64`), and `cargo check --target aarch64-unknown-linux-gnu` passes in CI |

### Phase 3 (Days 61–90): P2 Trust Boundaries, Fail-Safe & Validation

| ID | Workstream / Task | Owner Agent | Deps | Est | Acceptance Criteria |
|---|---|---|---|---|---|
| **P2-1** | Domain & Capability Architecture (`spheradian-security`): explicit `CapabilitySet` for compositor/render, input, launcher, files, network, persistence, isolated XWayland (R-1), and out-of-process IPC clients (R-2); revocation & audit log stream | Security & Isolation Agent | P0-2, P1-5 | L | Denied capability calls fail closed and emit structured audit events; unit/isolation tests pass |
| **P2-2** | Out-of-process `spheradian-ipc` & `spheradian-shell` (`ADR-017` `brush` / launcher / sandboxed theme & widget extensions per R-2) with `SO_PEERCRED` / capability-bound tokens (zero in-process extensions) | Security + Input/UX Agent | P2-1 | M | External shell/launcher/extension commands execute strictly within declared domain capabilities; unprivileged client cannot capture global input or read foreign windows |
| **P2-3** | Compositor **Permissions & Audit Panel** (keyboard/read-only accessible): view active permissions per app/domain, revoke live without manual file edits | Input/UX + Security Agent | P2-1 | M | Live revocation immediately blocks subsequent capability checks and persists cleanly |
| **P2-4** | Fail-Safe & Chaos Testing: GPU device-loss recovery preserving Wayland clients, automatic fallback from 3D -> Planisphere 2D on GPU/shader fault, IPC client crash isolation | QA + Renderer + Security Agent | P0-5, P1-4, P2-1 | M | Zero session crashes or lost windows across injected GPU fault, crashed client, and malformed surface buffer chaos tests |
| **P2-5** | End-to-End Validation & Usability Study Round 1 (`ADR-016` §5.3 + 7-step spatial usability script: 5 apps/2 regions, keyboard-only find, context switch, lost-window recovery vs 2D baseline) | QA & Usability Agent | P1-1..P1-3, P2-3 | M | Report published in `docs/usability/` comparing completion time, errors, disorientation, and SUS score across Sphere, Planisphere 2D, and flat desktop |
