# 14 — Error Handling, Degraded Modes & Recovery Design (`ERR-01` .. `ERR-12`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Complete catalog of GPU, shader, Wayland, XWayland, IPC extension, audio, display-output, configuration, and session-level failure modes (`ERR-01`..`ERR-12`), user messages, circuit breakers, zero-data-loss state protection, and diagnostic recovery paths.
- **Dependencies:** [08-state-machine.md](08-state-machine.md), [12-performance-budget.md](12-performance-budget.md), [`ADR-009`](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-009-gpu-render-levels-and-warmup.md)
- **Acceptance Criteria:**
  - [x] Zero failure modes invoke `panic!()`, `.unwrap()`, or unguarded `.expect()` inside compositor runtime execution (`P6`).
  - [x] Every recoverable fault preserves active Wayland windows, `FocusHistory`, and workspace assignments.
  - [x] Unrecoverable faults route deterministically to `Planisphere2D` (`Pixman`) or `SCR-16` (`foot` + `brush`).
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Error & Recovery Design specification.`

---

## 1. Zero-Panic Compositor Contract (`P6` Guarantee)

`[FACT]` `Cargo.toml` forbids `unsafe_code` and denies `unwrap_used`. `07695db` eliminated runtime `.expect()` / `panic!()` calls in `src/main.rs` and preserved `WaylandServer` + cached RGBA buffers across GPU `device_lost`.

`[DECISION]` Every compositor subsystem converts errors into typed `Result<T, CompositorFault>` events handled in the main loop without aborting the desktop session.

---

## 2. Failure & Recovery Catalog (`ERR-01` .. `ERR-12`)

| ID | Fault Condition | Detection Mechanism | Automated Action | User-Visible Message (`CMP-12` / `SCR-15` / `SCR-16`) | Recovery / Exit Path |
|---|---|---|---|---|---|
| `ERR-01` | **Single GPU `DeviceLost` / Driver Reset** | `wgpu::SurfaceError::Lost` or uncaptured error callback | Preserve `WaylandServer` + `FocusHistory` + cached RGBA; record `ADR-009` downgrade (`high->med->low`); rebuild device | `CMP-12` Amber Toast: `"Graphics driver reset — recovered at render level <level>. All windows preserved."` | Auto-recovers `<= 500 ms` |
| `ERR-02` | **Repeated GPU `DeviceLost` / `low` Failure** | `>= 2` resets within `30 s` or failure at `L1 (low)` | Engage `PresentationMode::Planisphere2D` (`GLES2` or `Pixman` CPU); persist cap in `render-state.json` | `SCR-15` Banner: `"Safe Mode (Planisphere 2D): 3D renderer unavailable — windows preserved. [Details]"` | Runs productively in 2D; reset via `SCR-13` after driver update |
| `ERR-03` | **WGSL Shader SHA-256 Mismatch** | `verify_shader_source_integrity()` returns `IntegrityCheckFailed` | **Refuse GPU shader upload** (`0` unattested shaders compiled); fall back immediately to `Pixman` `Planisphere2D` (`L0b`) or `SCR-16` | `CMP-14` (`Z7` Red Alert): `"Security Integrity Notice: 3D shader digest mismatch (ERR-03). Running in verified 2D fallback."` | Inspect package integrity / reinstall package (`0` security bypass) |
| `ERR-04` | **Wayland Client Crash or Launch Failure** | `UnixStream` EOF / process non-zero exit `< 2 s` | Remove dead `WindowId` cleanly, update `FocusHistory::remove`, keep compositor running | `CMP-12` Toast (only on unexpected exit): `"<AppName> closed unexpectedly (exit N). Domain state intact."` | Re-launch from Search / Launcher |
| `ERR-05` | **Malformed Client Buffer / OOM Texture** | `validate_surface_buffer()` (`dim > 4096` or length mismatch) | Drop invalid commit safely, retain last valid surface texture, emit audit record | No modal spam; warning badge on client frame if chronic | Client continues or user closes via `[×]` |
| `ERR-06` | **Unresponsive Client Window** | `xdg_wm_base::ping` timeout `> 4.0 s` after `[×]` click | Show compositor-owned prompt overlay on frame: `"[Wait] [Force Close PID]"` | `CMP-04` Frame Overlay: `"<AppName> is not responding"` | User chooses `[Force Close]` -> `SIGKILL` confined to client |
| `ERR-07` | **Isolated XWayland Domain Crash (`R-1`)** | Per-domain `Xwayland` socket close / `SIGCHLD` | Terminate only that domain's X11 windows + restart helper on demand; **other domains & Wayland apps unaffected** | `CMP-12` Toast: `"X11 compatibility helper in [<Domain>] restarted."` | Automatic on next X11 launch |
| `ERR-08` | **Out-of-Process Extension Fault (`R-2`)** | `spheradian-ipc` socket drop or IPC flood (`> 20 msg/s`) | Quarantine extension PID, clear `CMP-18` slot cleanly, apply exponential backoff (`1 s -> 5 s -> disabled`) | `CMP-12` Toast: `"Extension '<name>' stopped due to fault/quota — desktop unaffected."` | Re-enable in `SCR-10` |
| `ERR-09` | **Audio / PipeWire Service Unavailable** | PipeWire socket absent at startup | Mute procedural arrival audio (`src/audio-synth`) silently without blocking compositor (`ADR-005`) | Subtle muted icon in `SCR-13` audio settings | Auto-reconnect when PipeWire starts |
| `ERR-10` | **All Outputs Disconnected / DRM Hotplug Fail** | `wl_output` count reaches `0` | Pause present pass cleanly, keep Wayland sockets & state alive in RAM | Reconnect notice logged cleanly | Instant re-render upon HDMI/DP attach |
| `ERR-11` | **Corrupt Config / `render-state.json`** | Schema/version parse error or size `> 64 KiB` (`ADR-009` §7) | Ignore corrupt bytes cleanly (zero partial parse), load hardened defaults (`Planisphere2D` / `low` safe probe), rename corrupt copy `.bad` | `CMP-12` Warning: `"Corrupt display profile ignored — loaded safe defaults."` | Re-save clean settings via `SCR-13` |
| `ERR-12` | **Catastrophic Double Compositor Crash** | `spheradian-session` detects `2` exits `< 60 s` | `systemd` `OnFailure=` launches `SCR-16` Recovery Session (`cage -- foot` + `brush`) preserving `/var/log/journal` | `SCR-16` Monochrome Console: `"Safe Recovery Console active (ERR-12) — [Reset GPU Cap] [Export Scrubbed Logs] [brush]"` | Reset GPU cap or switch kernel/driver |

---

## 3. Zero-Data-Loss State Protection

- Before applying workspace or settings writes, compositor writes to `<file>.tmp` (`0600`), calls `fsync`, and performs atomic `rename()` (`POSIX` rename invariant).
- `render-state.json` unsettled sentinel stays tiny (`< 1 KiB`) and is strictly discarded on any parse error (`ERR-11`).
