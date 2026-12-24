# 03 — End-to-End User Flows (`FLOW-01` .. `FLOW-13`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** All 13 primary user journeys across boot, onboarding, app launch, window/galaxy navigation, 3D↔2D switching, clipboard vault, permissions, lockdown, crash recovery, multi-monitor, XWayland (`R-1`), and out-of-process extensions (`R-2`).
- **Dependencies:** [02-information-architecture.md](02-information-architecture.md), [04-interaction-specification.md](04-interaction-specification.md), [06-screen-specifications.md](06-screen-specifications.md)
- **Acceptance Criteria:**
  - [x] Every flow specifies Preconditions, Happy Path, Keyboard-Only Path, Error Path, Recovery Path, and measurable Acceptance Criteria.
  - [x] Zero flows require mouse-only gestures for core task completion (`P3`).
  - [x] Flows `FLOW-12` (`R-1`) and `FLOW-13` (`R-2`) explicitly validate maintainer security boundaries.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 13 User Flows specification.`

---

## Flow Index

| ID | Flow Name | Primary Screens | Primary Personas |
|---|---|---|---|
| `FLOW-01` | Cold Boot to Interactive Session | `SCR-01` -> `SCR-02` -> `SCR-04`/`05` | All |
| `FLOW-02` | First-Run Mode & Accessibility Onboarding | `SCR-03` | `PER-02`, `PER-03` |
| `FLOW-03` | Launch Application into Explicit Trust Domain | `SCR-08`/`09` -> `SCR-04`/`05` | `PER-01` |
| `FLOW-04` | Fast Window Switch (`Alt+Tab` & Universal Search) | `SCR-04`/`05` <-> `SCR-08` | `PER-01`, `PER-03` |
| `FLOW-05` | Organize Galaxies & Carry Window via Warp/Overview | `SCR-04` <-> `SCR-06` | `PER-01`, `PER-04` |
| `FLOW-06` | Lossless Live Switch: 3D Sphere <-> 2D Planisphere (`F2`) | `SCR-04` <-> `SCR-05` | `PER-02`, `PER-03` |
| `FLOW-07` | Inter-Domain Clipboard Vault Transfer | `SCR-04`/`05` | `PER-01` |
| `FLOW-08` | Runtime Permission Request & Live Revocation | `SCR-11` -> `SCR-10` | `PER-01`, `PER-04` |
| `FLOW-09` | Instant Lockdown & Authenticated Resume | `SCR-14` | All |
| `FLOW-10` | GPU `DeviceLost` or Compositor Fault Recovery | `SCR-15` / `SCR-16` | All |
| `FLOW-11` | Multi-Monitor Attach / Detach Hotplug | `SCR-04`/`05` | `PER-01` |
| `FLOW-12` | Launch Legacy X11 App via Isolated XWayland (`R-1`) | `SCR-09` -> `SCR-04`/`05` | `PER-01` |
| `FLOW-13` | Install / Run Out-of-Process Extension or `brush` Script (`R-2`) | `SCR-10` / `SCR-08` | `PER-04` |

---

## `FLOW-01` — Cold Boot to Interactive Session

```mermaid
sequenceDiagram
    autonumber
    participant FW as Firmware / GRUB
    participant PLY as Plymouth + boot-watch
    participant SESS as spheradian-session
    participant COMP as spheradian (DRM/KMS or nested)
    FW->>PLY: Load kernel (quiet splash + cmdline)
    PLY->>SESS: multi-user.target ready
    SESS->>COMP: Exec with --render-level + --mode + --reduced-motion
    COMP->>COMP: Verify WGSL SHA-256 + Probe GPU + Warm-up (ADR-009)
    alt Auth enabled (installed M4+)
        COMP-->>User: Display SCR-02 Login / Unlock
    else Live / Auto-login session
        COMP-->>User: Display SCR-04 (Sphere) or SCR-05 (Planisphere)
    end
```

- **Preconditions:** Supported `amd64` (M1–M4) or `arm64` (M6) machine with KMS (`simpledrm`, Intel/AMD Vulkan/GLES, or software Pixman fallback).
- **Happy Path:** Boot reaches first interactive desktop frame `<= 8.0 s` (`T1` KVM/SSD), GPU pipelines warm cleanly behind Plymouth (`ADR-009`), Wayland socket binds before `spheradian-session` launches startup client (`--spawn`), `CMP-01` shows ready status.
- **Keyboard-Only Path:** Entire flow requires zero input; login (when active) accepts password/passphrase + `Enter`.
- **Error & Recovery Path:**
  - *Kernel hang / Plymouth stall:* `boot-watch` dumps diagnostics and exposes text console.
  - *GPU fails warm-up or `wgpu` crashes:* `ADR-009` crash sentinel records unsettled state, restarts directly in `Planisphere2D` (`GLES2` or `Pixman`), preserving ability to launch terminal/apps (`ERR-01`).
  - *Compositor binary exit non-zero twice:* `spheradian-session` launches `SCR-16` safe recovery (`cage -- foot` + `brush`).
- **Acceptance Criteria:** `0` manual bootloader prompts; first interactive frame `<= 8.0 s` on `R1` KVM/SSD; automatic non-terminal Planisphere fallback when Vulkan/GLES3 absent.

---

## `FLOW-02` — First-Run Mode & Accessibility Onboarding (`SCR-03`)

- **Preconditions:** First user login without `$XDG_CONFIG_HOME/spheradian/profile.toml` (skippable cleanly with `Esc`).
- **Happy / Keyboard-Only Path:** Focus lands on 3-step compact card (`Tab` / `Arrow` / `Enter`): (1) Choose default presentation (`Sphere 3D` vs `Planisphere 2D`), (2) Motion & Contrast (`Normal`, `Reduced Motion`, `High Contrast`), (3) Cheat-sheet preview (`F2`, `Alt+Space`, `Alt+Tab`, `L`, `Home`). Confirming writes `profile.toml` and transitions immediately (`<= 150 ms`).
- **Error & Recovery Path:** If `profile.toml` directory is read-only (Live ISO), defaults stay in RAM with warning toast `CMP-12` (`"Live session: preferences apply until reboot"`).
- **Acceptance Criteria:** Completable in `< 15 s` with `<= 4` keypresses; respects `spheradian.motion=reduced` kernel flag automatically by pre-selecting `Reduced Motion`.

---

## `FLOW-03` — Launch Application into Explicit Trust Domain

- **Preconditions:** Active `SCR-04` or `SCR-05`; user wants a new app in a specific `TrustDomain` (`DisposableRed`, `UntrustedNet`, `IsolatedApp`, `TrustedWork`, or `CoreVault`).
- **Happy & Keyboard-Only Path:**
  1. Press `Alt+Space` (`CMP-03` Search) or `Super+D` (`CMP-02` Polar Launcher).
  2. Type app name (e.g., `firefox`) and optionally press `Tab` / `Ctrl+D` to cycle target domain (`UntrustedNet` default for browsers; `TrustedWork` for local editor).
  3. Press `Enter` -> Composer/M5 launcher spawns client bound to that domain's Wayland socket -> compositor tags `WindowRecord` with verified domain -> places in current galaxy frontal grid cell and focuses within `1` frame of `xdg_toplevel` commit.
- **Error & Recovery Path:** Binary not found or process exits `< 2 s` -> `CMP-12` error toast (`ERR-04`) displays exit code and offers `"Open journal / retry in terminal"`.
- **Acceptance Criteria:** Focus shifts deterministically; client window renders compositor border color + pattern + badge matching chosen `TrustDomain`.

---

## `FLOW-04` — Fast Window Switching (`Alt+Tab` & Universal Search)

- **Preconditions:** `>= 2` open windows across `>= 1` galaxies (same behavior in Sphere `SCR-04` and Planisphere `SCR-05`).
- **Keyboard-Only Path A (`Alt+Tab`):** Hold `Alt`, tap `Tab` (`Shift+Tab` reverses) -> `CMP-03`/`SW` strip displays windows in strict `FocusHistory` MRU order (`crates/spheradian-core/src/focus.rs`). Release `Alt` -> target window focused; if target is in another galaxy or outside FOV, camera smoothly orbits (or snaps if Reduced Motion) to center target window (`<= 280 ms`).
- **Keyboard-Only Path B (Search `Alt+Space`):** Type substring (`<= 2` interactions including `Alt+Space` + prefix + `Enter`) -> top ranked match (`UniversalSearchIndex`) focuses immediately.
- **Error & Recovery Path:** Target window destroyed mid-switch -> `FocusHistory::remove` advances cleanly to next live MRU window; never leaves dangling focus ID.
- **Acceptance Criteria:** Any of 20 windows across 4 galaxies focusable in `<= 2` user actions (`<= 450 ms` total including animation, `<= 16.6 ms` under Reduced Motion).

---

## `FLOW-05` — Organize Galaxies & Carry Window via Warp / Overview

- **Preconditions:** Active session with `>= 2` galaxies (`Ctrl+1..9`).
- **Happy Path (Pointer):** Click window header/chrome and drag across sphere `(az, el)`, or engage Space Warp chord (`LMB + RMB`, drag `> 24 px` toward destination galaxy halo, release over reticle) to carry focused window cleanly into destination galaxy; OR press `U` (`SCR-06` Cosmic Overview) and drag window badge onto destination galaxy node.
- **Keyboard-Only Path:** Focus window -> press `Super+Shift+1..9` (or open Search `Alt+Space` -> `> move <galaxy>`) to transfer window to galaxy `#N`, pushing previous `(workspace, az, el, r)` onto `SpatialUndoStack` (`Ctrl+Alt+Z` to undo).
- **Error & Recovery Path:** Accidental warp chord release within `24 px` deadzone or pressing `Esc` cancels cleanly back to source galaxy without clearing/moving the window (`WarpGesture`). Keyboard focus clears on inter-galaxy arrival to prevent accidental typing into a different trust domain (`[FACT]` in `README.md`).
- **Acceptance Criteria:** Window transfers preserve `TrustDomain`, `SurfaceId`, and undo state (`SpatialUndoStack::undo`); `0` accidental warps on brief chord press.

---

## `FLOW-06` — Live Lossless Switch: 3D Sphere <-> 2D Planisphere (`F2`)

```mermaid
stateDiagram-v2
    [*] --> Sphere3D: GPU >= GLES3/Vulkan
    [*] --> Planisphere2D: --mode=planisphere or <= GLES2/Pixman
    Sphere3D --> Planisphere2D: F2 / "2D" pill / brush presentation planisphere
    Planisphere2D --> Sphere3D: F2 / "3D" pill (only if 3D hardware capable)
```

- **Preconditions:** Any non-lockdown screen.
- **Keyboard-Only / Happy Path:** Press `F2` (or click `[3D SPHERE]`/`[2D PLANISPHERE]` pill in `CMP-01`). `PresentationMode` toggles (`<= 50 ms` computation + transition; `<= 100 ms` cross-fade under Reduced Motion). `FocusHistory`, `WindowRecord` IDs, `(az, el, r)` coordinates, active galaxy, and Wayland client surfaces remain **100% untouched** (`spheradian_core::desktop` gives each window its place on the flat desktop).
- **Error & Recovery Path:** User presses `F2` on `T0` Pixman/GLES2 hardware lacking Vulkan/GLES3 -> stay cleanly in `Planisphere2D` and show `CMP-12` non-blocking info toast: `"3D Sphere unavailable on current graphics driver (active: Planisphere 2D)"`.
- **Acceptance Criteria:** Property test verifies `windows_before == windows_after`, `focus_before == focus_after`, and pointer clicks map accurately in both presentations.

---

## `FLOW-07` — Inter-Domain Clipboard Vault Transfer

- **Preconditions:** Source window focused in domain `D_src`; destination window focused in domain `D_dst`.
- **Keyboard-Only / Happy Path:**
  1. In source window, standard copy (`Ctrl+C`) copies inside `D_src` app buffer.
  2. Press compositor-trusted `Ctrl+Shift+C` -> compositor seals payload in `SecureClipboardVault` with `D_src` tag and displays `CMP-11` banner (`"Vault armed from [TRUSTED // VERIFIED] — press Ctrl+Shift+V in target window"`).
  3. Switch to target window (`D_dst`) and press `Ctrl+Shift+V` -> `TrustDomain::can_transfer_clipboard_to(D_src, D_dst)` checks Biba integrity (`10-security-architecture.md`). If permitted, compositor injects into `D_dst` and **immediately wipes vault (`single-use auto-wipe`)**.
- **Error & Recovery Path (Biba Denial):** Attempting `Ctrl+Shift+V` from `DisposableRed` -> `TrustedWork`/`CoreVault` or any lower domain -> `CoreVault` fails closed, keeps vault untouched, logs structured denial audit event, and flashes high-contrast denial notice on `CMP-11` (`"BLOCKED by Biba policy: DISP-RED cannot paste into DOM0"`). Press `Esc` or `Ctrl+Shift+X` to manually wipe armed vault.
- **Acceptance Criteria:** `100%` of disallowed upward integrity transfers fail closed; permitted paste wipes vault bytes synchronously (`0` residual copies in compositor memory).

---

## `FLOW-08` — Runtime Permission Request & Live Revocation

- **Preconditions:** Application or out-of-process extension requests privileged capability (e.g., `ScreenCapture`, `FilePortalRead`, `GlobalShortcut`, `IpcSceneWrite`).
- **Happy & Keyboard-Only Path:** Compositor intercepts request -> opens trusted `CMP-10` Permission Consent Modal (`Z6`, dims background slightly, pauses client synthetic pointer input) showing exact App Identity, `TrustDomain` badge, capability description, scope (`One-Time`, `Session`, `Persistent`), and `[Deny (Esc)]` focused by default (never pre-focus Allow). User navigates via `Tab` / `Left`/`Right` and activates choice. To revoke later: open `SCR-10` Domain & Permission Manager (`Alt+Space` -> `permissions`) -> select row -> press `Del`/`Space` to revoke -> immediate effect on next capability check + persisted TOML update.
- **Error & Recovery Path:** User presses `Esc` or modal times out (`30 s` unattended) -> defaults strictly to **Deny**.
- **Acceptance Criteria:** Denied or revoked capability returns explicit `PermissionDenied` on next call (`<= 1 ms`); `CoreVault` capability elevation cannot be self-approved by non-`CoreVault` callers.

---

## `FLOW-09` — Instant Lockdown & Authenticated Resume (`SCR-14`)

- **Preconditions:** User steps away or detects shoulder-surfing / suspicious client behavior.
- **Keyboard-Only / Happy Path:** Press `L` (or `Super+Shift+L`). Within `1 frame` (`<= 16.6 ms`): shader sets `lockdown_active = 1.0`, every `Z1` window surface texture blanks to solid `#0B1020`, `SecureClipboardVault` is wiped synchronously, all transient search/toast overlays clear, `Z7` `SCR-14` curtain engages, audio chimes/mutes cleanly.
- **Recovery / Unlock Path:** Press `L` (in non-authenticated prototype/demo) or enter user passphrase + `Enter` (in M4+ authenticated session) -> unblanks client windows to exact prior focus, galaxy, and presentation mode.
- **Acceptance Criteria:** `<= 16.6 ms` to black out `100%` of client surface pixels; vault length `== 0` after lockdown trigger.

---

## `FLOW-10` — GPU `DeviceLost` or Compositor Fault Recovery (`ERR-01`..`ERR-04`)

- **Preconditions:** Active session experiences simulated or real Vulkan/wgpu `DeviceLost`, surface allocation error, or crashed client.
- **Happy / Automated Path:**
  1. `wgpu` reports `DeviceLost` / `OutOfMemory`.
  2. Compositor preserves `WaylandServer` (`src/wayland.rs`), cached RGBA buffers, `FocusHistory`, and `WindowRecord` graph (verified fix from `07695db`).
  3. Attempts adapter recreation one `ADR-009` render level lower (`high -> medium -> low`).
  4. If `low` fails or second loss occurs within `30 s`, compositor switches automatically to `PresentationMode::Planisphere2D` (`GLES2` or `Pixman`), displays `SCR-15` non-blocking banner (`"Graphics driver reset: switched safely to Planisphere 2D — all windows preserved"`).
- **Error & Recovery Path (Double Compositor Crash):** `systemd` / `spheradian-session` detects 2 exits in `60 s` -> drops to `SCR-16` Recovery Shell (`cage -- foot` + `brush` recovery prompt) with option `[Reset Graphics State]`.
- **Acceptance Criteria:** `0` Wayland client disconnects on single `DeviceLost`; `0` runtime `panic!()` in logs.

---

## `FLOW-11` — Multi-Monitor Attach / Detach Hotplug

- **Preconditions:** Running session receives DRM/KMS connector hotplug or removal (`wl_output` / `winit` monitor change).
- **Happy & Keyboard-Only Path:** Secondary display attaches -> assigned as **2D Satellite Strip / Planisphere Extension** (or secondary galaxy view) matching that display's per-output DPI scale (`1.0x..2.5x`) without tearing down primary `Sphere3D` surface. Detaching external monitor -> windows parked on secondary output automatically migrate smoothly to active primary galaxy's reserve slots (`r = 14.0 m`) and announce count via `CMP-12` toast.
- **Error & Recovery Path:** All monitors temporarily disconnected -> compositor suspends frame emission cleanly (`0` panics, keeps clients alive) until output reconnects.
- **Acceptance Criteria:** `0` lost windows or stuck focus across attach/detach cycles.

---

## `FLOW-12` — Launch Legacy X11 App via Isolated XWayland (`R-1`)

- **Preconditions:** `SecurityPolicy::pragmatic_hardened()` (`XWaylandPolicy::IsolatedPerDomain`), target app requires X11 (`DISPLAY`), target domain is **not** `CoreVault`.
- **Happy & Keyboard-Only Path:** Launch app (e.g. legacy X11 CAD tool in `IsolatedApp` or `UntrustedNet`) -> `allows_xwayland_in_domain(domain)` returns `true` -> `spheradian` starts a **dedicated rootless XWayland instance scoped strictly to that single domain** -> window joins sphere/Planisphere with extra badge indicator `X11 · ISOLATED` inside its `Z3` Trust Border. X11 global keyloggers/root-window snooping see **only** windows inside that same domain's XWayland instance.
- **Error & Recovery Path:** User attempts XWayland app launch inside `CoreVault` or while `SecurityPolicy::maximum_hardened()` (`XWaylandPolicy::Disabled`) is active -> **blocked immediately before spawning** with `CMP-10`/`CMP-12` explanation (`"XWayland prohibited in CoreVault (R-1); launch in IsolatedApp or TrustedWork instead"`).
- **Acceptance Criteria:** `CoreVault` XWayland launch rejected `100%` of the time; two XWayland apps in distinct domains cannot read each other's X11 trees or key events.

---

## `FLOW-13` — Install / Run Out-of-Process Extension or `brush` Script (`R-2`)

- **Preconditions:** `ExtensionPolicy::OutOfProcessIpcOnly` (`disable_shell_extensions = true`); user invokes `spheradian-shell` (`brush` per `ADR-017`) or runs a third-party widget/theme daemon.
- **Happy & Keyboard-Only Path:**
  1. Extension connects to `spheradian-ipc` Unix socket presenting manifest + requested capabilities (e.g. `scene.read`, `status.badge`).
  2. Compositor authenticates peer PID/UID (`SO_PEERCRED`) + session token and prompts user (`CMP-10` / `FLOW-08`) on first elevated capability.
  3. Granted extension renders solely inside its designated `Z4` slot (`CMP-18`) or drives scene builtins (`warp`, `galaxy`, `presentation`) inside its domain scope.
- **Error & Recovery Path:** Malicious/buggy extension attempts ungranted capability (e.g. reading `CoreVault` titles, drawing into `Z3` border area, global key grab) OR segfaults/loops -> capability call fails closed, compositor evicts extension slot cleanly with `CMP-12` notice (`"Status extension stopped (quota/crash) — desktop unaffected"`), and logs audit record.
- **Acceptance Criteria:** Zero third-party `.so`/WASM code loaded in compositor PID; extension crash causes `0` dropped compositor frames.
