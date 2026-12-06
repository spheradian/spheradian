# 19 — Implementation Contract & Agent Backlog (`TASK-001` .. `TASK-024`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Authoritative target multi-crate workspace contract, frozen Rust trait interfaces (`Presenter`, `WindowSurfaceProvider`, `CapabilityBroker`, `ExtensionIpcTransport`, `SessionSupervisor`), dependency DAG, cross-repo interface pins (`spheradian` <-> `spheradianos`), and ordered agent-assignable backlog (`TASK-001`..`TASK-024`).
- **Dependencies:** All sibling docs [`00`](00-design-charter.md)–[`18`](18-design-decisions.md), [`current-state.md`](../architecture/current-state.md)
- **Acceptance Criteria:**
  - [x] Every implementation task specifies Owner Repo, Agent Role, Dependencies, Target Files, Deliverables, Verification Command, and Definition of Done.
  - [x] Crate dependency graph is strictly acyclic (`0` GPU/FS/net deps inside `spheradian-core` or `spheradian-ipc`).
  - [x] Zero code changes begin until maintainer approves `docs/design/00..19` (Phase 5 gate).
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Implementation Contract & 24-Task Agent Backlog.`

---

## 1. Target Multi-Crate Workspace Architecture (`spheradian/spheradian`)

```mermaid
flowchart TD
    CORE["spheradian-core (no GPU, no FS, no Wayland, no net; #!forbid unsafe)"]
    SEC["spheradian-security (domains, policy, vault, capability broker, SHA-256, audit types)"]
    IPC["spheradian-ipc (versioned socket messages + token schema)"]
    INP["spheradian-input (keybindings, controller, passthrough, trusted input router)"]
    COMP["spheradian-compositor (Smithay Wayland, xdg_popup, DMA-BUF, DRM/KMS + winit, XWayland R-1)"]
    REND["spheradian-render (Presenter trait: Sphere wgpu + Planisphere Pixman/GLES2, WGSL, HUD text)"]
    SHELL["spheradian-shell (CMP-01..18 UI, Search, Audit, Permission UI, IPC server)"]
    BIN["spheradian binary entrypoint (src/main.rs thin orchestrator)"]
    EXT["External Processes: spheradian-shell CLI (brush ADR-017) & R-2 Widgets"]

    SEC --> CORE
    IPC --> SEC
    INP --> CORE
    COMP --> CORE
    COMP --> SEC
    REND --> CORE
    REND --> SEC
    SHELL --> CORE
    SHELL --> SEC
    SHELL --> IPC
    SHELL --> REND
    BIN --> COMP
    BIN --> REND
    BIN --> INP
    BIN --> SHELL
    EXT <-->|"Unix Socket + SO_PEERCRED"| IPC
```

---

## 2. Core Interface & Trait Contracts (`[DECISION]` Pre-Code Freeze)

### 2.1 `Presenter` Trait (`spheradian-render`, `ADR-015`)
```rust
pub trait Presenter {
    fn mode(&self) -> PresentationMode;
    fn capabilities(&self) -> PresenterCapabilities; // supports_3d, supports_dmabuf
    fn render_frame(&mut self, scene: &SceneSnapshot, hud: &HudSnapshot) -> Result<PresentStats, RenderFault>;
    fn pick_window(&self, ndc_x: f32, ndc_y: f32, scene: &SceneSnapshot) -> Option<WindowHitUv>;
}
```
- `SpherePresenter` (`wgpu`, `Vulkan/GLES3`, `L1`–`L3`) and `PlanispherePresenter` (`GlesRenderer` / `Pixman` / `wgpu 2D`, `L0`) implement `Presenter` interchangeably without touching `WindowRecord` or `FocusHistory`.

### 2.2 `CapabilityBroker` & `ExtensionIpcTransport` (`spheradian-security` + `spheradian-ipc`)
```rust
pub trait CapabilityBroker {
    fn authorize(&mut self, caller: PeerIdentity, cap: Capability, domain: TrustDomain) -> AuthOutcome;
    fn revoke_live(&mut self, caller_id: CallerId, cap: Capability);
}
```
- `PeerIdentity` derives PID/UID strictly from OS `SO_PEERCRED` (or internal compositor token for built-ins) and **never** from client-declared fields.
- Any denied or malformed IPC message fails closed (`AuthOutcome::Denied`), increments per-peer fault counters, and emits a metadata-only `AuditEvent`.

### 2.3 Cross-Repo CLI & State File Contract (`spheradian` <-> `spheradianos`)
- **CLI Args (`v1` -> `v2`):** `--mode=sphere|planisphere`, `--render-level=auto|low|medium|high`, `--reduced-motion`, `--spawn=<cmd>` (processed post-Wayland-bind cleanly in session orchestrator, never inside GPU `new()`).
- **Kernel Cmdline:** `spheradian.presentation=sphere|planisphere|auto`, `spheradian.render=low|medium|high|off`, `spheradian.motion=reduced`, `spheradian.fallback=1`.
- **Render State (`ADR-009`):** Atomic JSON (`<= 64 KiB`, mode `0600`) at `/var/lib/spheradian/render-state` containing `{ schema_version, gpu_tuple, settled_level, crash_cap, attempt_unsettled }`.

---

## 3. Agent-Assignable Implementation Backlog (`TASK-001` .. `TASK-024`)

*(Strictly ordered across Milestones `M2`–`M6`; **DO NOT START** before Phase 5 approval of `docs/design/00..19`.)*

### Wave A — `M2` Foundation: Workspace Split, Presenter & Complete Wayland Core

| ID | Task | Repo | Owner Role | Deps | Target Files | Acceptance & Verification |
|---|---|---|---|---|---|---|
| `TASK-001` | Extract `spheradian-security` & `spheradian-ipc` crates | `spheradian` | Core/Security Agent | Plan OK | `Cargo.toml`, `crates/spheradian-security/`, `crates/spheradian-ipc/` | Pure OS-probe split from `/proc` audit; `cargo test --workspace --locked` green; `unsafe` forbidden. |
| `TASK-002` | Extract `spheradian-render`, `spheradian-compositor`, `spheradian-input`, `spheradian-shell` crates | `spheradian` | Architect Agent | `TASK-001` | `crates/spheradian-*/`, slim `src/main.rs` (`< 400` LOC entrypoint) | DAG matches §1; `wasm32` & native clippy pass with `0` warnings. |
| `TASK-003` | Implement `Presenter` trait + CPU/GLES2 `PlanispherePresenter` (`ADR-015`) | `spheradian` | Renderer Agent | `TASK-002` | `crates/spheradian-render/src/presenter.rs`, `planisphere.rs` | Live `F2` preserves `100%` state; headless Pixman snapshot test passes cleanly. |
| `TASK-004` | Complete Smithay window lifecycle (`xdg_popup`, configure/resize, stacking, `wl_data_device`) | `spheradian` | Compositor Agent | `TASK-002` | `crates/spheradian-compositor/src/` | Real Wayland menus (`foot`, browser) open, resize, accept clipboard vault `Ctrl+Shift+C/V`, and close cleanly (`4 s` ping hung detect). |
| `TASK-005` | Native GPU HUD & typography engine (`CMP-01`, `CMP-03`, `CMP-04` corner motifs + badge) | `spheradian` | UI / Render Agent | `TASK-002`, `15` | `crates/spheradian-shell/`, `crates/spheradian-render/` | Top Strip (`36 px`), 5 non-color domain motifs (`▲ ◆ ● ■ ★`), Search modal (`Alt+Space`), and `F12` Audit Drawer render in-compositor (`>= 4.5:1` contrast). |
| `TASK-006` | Canonical 12-slot frontal snap grid + spatial clamping + `Ctrl+Alt+Z` undo UI wiring | `spheradian` | Core / UX Agent | `TASK-002`, `07` | `crates/spheradian-core/src/`, `crates/spheradian-input/` | New windows spawn collision-free in frontal `12`-slot comfort grid; off-screen beacon visible. |
| `TASK-007` | Dirty-region surface damage tracking + `0`-idle-frame benchmark assertion | `spheradian` | Perf Agent | `TASK-003`, `TASK-004` | `crates/spheradian-render/` | Static `10 s` run produces `0` presented frames and `< 1%` CPU in CI benchmark. |
| `TASK-008` | Fix `README.md` 5-domain doc sync + update screenshots & web demo tokens | `spheradian` | Docs/Brand Agent | `TASK-005` | `README.md`, `docs/` | `README.md` cleanly documents all 5 canonical `TrustDomain`s matching `security.rs`. |

### Wave B — `M2` Direct Hardware: DRM/KMS, DMA-BUF & `ADR-009` Render Levels

| ID | Task | Repo | Owner Role | Deps | Target Files | Acceptance & Verification |
|---|---|---|---|---|---|---|
| `TASK-009` | Implement `ADR-009` `RenderLevelSelector`, crash sentinel, & render-node warm-up (`render-state`) | `spheradian` | Renderer / Perf Agent | `TASK-003`, `TASK-007` | `crates/spheradian-render/src/level.rs` | Fault test at `low` steps cleanly into `Planisphere2D`; pipeline cache loads from `/var/lib/spheradian/`. |
| `TASK-010` | Add `wp_linux_dmabuf_v1` zero-copy import + frustum/horizon culling + distant window LOD | `spheradian` | Compositor / Render Agent | `TASK-004`, `TASK-009` | `crates/spheradian-compositor/`, `crates/spheradian-render/` | 20-window synthetic test hits `<= 16.6 ms` P95 on `T1` reference hardware. |
| `TASK-011` | Direct Smithay DRM/KMS + `libinput` backend + per-output `wp_fractional_scale_v1` & hotplug | `spheradian` | Compositor Agent | `TASK-004`, `TASK-010` | `crates/spheradian-compositor/src/backend_drm.rs` | Boots direct on KMS without `cage` in QEMU & `R1`; monitor attach/detach preserves `100%` windows (`ERR-10`). |
| `TASK-012` | Update `spheradianos` `spheradian-session` to direct DRM session + `render-state` + default apps (`M2` ISO) | `spheradianos` | Platform / OS Agent | `TASK-011` | `config/includes.chroot/usr/lib/spheradianos/spheradian-session`, `tests/` | `spheradianos` ISO (`<= 450–500 MiB`) boots direct to Sphere/Planisphere in QEMU + `boot-budget.py` passes. |

### Wave C — `M3` Pragmatic Extensions, XWayland (`R-1`), Polar Dock & Usability

| ID | Task | Repo | Owner Role | Deps | Target Files | Acceptance & Verification |
|---|---|---|---|---|---|---|
| `TASK-013` | Implement isolated per-domain rootless XWayland helper (`R-1`) forbidden in `CoreVault` | `spheradian` + `os` | Compositor / Sec Agent | `TASK-004`, `TASK-001` | `crates/spheradian-compositor/src/xwayland.rs` | Rootless X11 app runs confined inside non-`CoreVault` domain (`X11 · ISOLATED`); blocked `100%` in `CoreVault`. |
| `TASK-014` | Implement `spheradian-ipc` socket server + `CMP-18` bounded extension slot + rate limiter (`R-2`) | `spheradian` | IPC / Security Agent | `TASK-001`, `TASK-005` | `crates/spheradian-ipc/`, `crates/spheradian-shell/` | Authenticated extension renders badge in `CMP-18`; killed extension leaves compositor at `60 FPS`. |
| `TASK-015` | Implement external `spheradian-shell` CLI & drop-down console on `brush` crates (`ADR-017`) | `spheradian` + `os` | Shell / Platform Agent | `TASK-014` | `crates/spheradian-shell-cli/`, `spheradianos` hooks | `warp`, `win`, `domain`, `presentation` builtins execute all usability tasks cleanly (`Super+\``). |
| `TASK-016` | Implement `CMP-02` Polar Dock, `SCR-09` Catalog, `SCR-10` Permission UI, `CMP-10` Consent Modal | `spheradian` | UX / Shell Agent | `TASK-005`, `TASK-014` | `crates/spheradian-shell/src/` | Live capability grants/revocations enforce immediately & require `0` manual config edits. |
| `TASK-017` | Implement Gamepad/Controller mapping (`ADR-016`), AT-SPI2 tree bridge, Reduced Motion & Light/HC themes | `spheradian` | Input / A11y Agent | `TASK-005`, `TASK-016` | `crates/spheradian-input/`, `crates/spheradian-shell/` | Keyboard-only, Gamepad-only, and High-Contrast accessibility audit pass (`100%`). |
| `TASK-018` | Wire PipeWire screen capture portal (`capture.screen_portal` consent-gated) + `B4` flicker-free Plymouth handoff | `spheradian` + `os` | Platform / Render Agent | `TASK-011`, `TASK-016` | `crates/spheradian-compositor/`, `spheradianos` Plymouth/systemd | Unapproved screen capture denied; B4 handoff transitions Plymouth -> Spheradian without black flash. |
| `TASK-019` | Execute **Stage 3 Usability Study Round 1** (`ADR-016` §5.3) & publish report | `spheradianos` | QA / UX Agent | `TASK-012`..`017` | `docs/usability/round-1.md` | 5–8 participant results validate `0%` disorientation & Go/No-Go gate before M4. |

### Wave D — `M4`–`M6` Atomic OS, Hardware Domain Isolation & `arm64`

| ID | Task | Repo | Owner Role | Deps | Target Files | Acceptance & Verification |
|---|---|---|---|---|---|---|
| `TASK-020` | Add `aarch64-unknown-linux-gnu` CI build gate (`ADR-014` §5.1) | `spheradian` | CI / Platform Agent | `TASK-002` | `.github/workflows/ci.yml` | `cargo check --target aarch64-unknown-linux-gnu` green on every PR. |
| `TASK-021` | `M4` Graphical Installer, First-Run `SCR-03`, Signed Atomic OS Images (`ADR-013`) & Signed Repo | `spheradianos` | Platform / OS Agent | `TASK-019` | `scripts/`, `docs/adr/ADR-013-*.md`, installer | Install, update, and atomic rollback verified on `R1` without terminal. |
| `TASK-022` | `M5` Per-Domain OS Sandbox Launcher (`bwrap`/namespaces/`seccomp`/netns) & `SO_PEERCRED` Wayland/X11 binding | `spheradian` + `os` | Security / OS Agent | `TASK-013`, `TASK-016`, `TASK-021` | `spheradianos` launcher, `crates/spheradian-compositor/` | Domain-escape & unauthorized `CoreVault` X11/clipboard suites pass inside `spheradian/security`. |
| `TASK-023` | `M5` Authenticated Lockdown Curtain (`SCR-14` PAM/passphrase lock) + Live Hardware Usability Round 2 | `spheradian` + `os` | Security / QA Agent | `TASK-022` | `crates/spheradian-shell/`, `docs/usability/round-2.md` | Authentic lock curtain verified (`<= 16.6 ms`); SUS `>= 75`. |
| `TASK-024` | `M6` Raspberry Pi 4/5 (`Sphere3D`) & Pi 3 (`Planisphere2D`) `arm64` images + `R3`–`R5` budget lock | `spheradianos` | Platform / `arm64` Agent | `TASK-020`, `TASK-021` | `spheradianos` `arm64` builder & CI | Pi 4/5 meets `<= 16.7 ms` frame budget; Pi 3 boots cleanly to Planisphere. |
| `TASK-025` | Implement `AudioCueSink` in `spheradian-core` + procedural UI SFX (`SND-001`–`SND-016`) in `spheradian-audio-synth` | `spheradian` + `os` | Audio / Platform Agent | `TASK-005`, `TASK-017` | `crates/spheradian-core/`, `spheradianos/src/audio-synth/` | Headless `RecordingAudioSink` tests pass; `<= 0.05 ms/frame` dispatch; silent `ERR-09` fallback without PipeWire. |
