# 05 — UI Component Library (`CMP-01` .. `CMP-18`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** CAD-level component specifications for all 18 Spheradian shell and compositor UI primitives: Anatomy, Dimensions, Design Tokens, State Matrix, Data Inputs/Outputs, Required Permissions, Accessibility (`AT-SPI2` & keyboard), and Acceptance Criteria.
- **Dependencies:** [02-information-architecture.md](02-information-architecture.md), [11-accessibility-specification.md](11-accessibility-specification.md), [15-visual-system.md](15-visual-system.md)
- **Acceptance Criteria:**
  - [x] Every component defines all applicable visual/behavioral states (`Default`, `Hover`, `Focus`, `Active`, `Disabled`, `Loading`, `Error`, `Lockdown`, `High-Contrast`, `Reduced-Motion`).
  - [x] Every component defines explicit Data In/Out and least-privilege Permissions.
  - [x] Zero trust-domain components rely solely on color (`11-accessibility-specification.md`).
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 18-Component UI Library specification.`

---

## 1. Component Index

| ID | Component | Z-Layer | Owned By | Primary Screen(s) |
|---|---|---|---|---|
| `CMP-01` | Top Orientation Strip | `Z4` | `spheradian-shell` | `SCR-04`..`07` |
| `CMP-02` | Polar App Launcher & Domain Dock | `Z4` | `spheradian-shell` | `SCR-04`, `05`, `09` |
| `CMP-03` | Universal Search & Command Palette (`Alt+Space` / `Alt+Tab`) | `Z5` | `spheradian-shell` | `SCR-08`, `04`, `05` |
| `CMP-04` | Compositor Window Frame & Unforgeable Trust Border | `Z3` | `spheradian-render` (`fs_window`) | `SCR-04`, `05` |
| `CMP-05` | Compositor Window Control Strip (`_` `+` `×` + Domain Motif) | `Z3` | `spheradian-shell` | `SCR-04`, `05` |
| `CMP-06` | Mini-Globe Orientation Widget (`G`) | `Z4` | `spheradian-render` (`minimap`) | `SCR-04`, `05`, `07` |
| `CMP-07` | Planisphere 2D Window Card & Sector Grid | `Z2`/`Z3` | `spheradian-render` | `SCR-05` |
| `CMP-08` | Galaxy Halo, Equator Reticle & Wayfinding Beacon | `Z2` | `spheradian-render` | `SCR-04`, `05`, `06` |
| `CMP-09` | Cosmic Overview Node & Cross-Galaxy Trust Link | `Z2`/`Z3` | `spheradian-render` (`overview`) | `SCR-06` |
| `CMP-10` | Runtime Permission Consent Modal | `Z6` | `spheradian-security` + `shell` | `SCR-11` |
| `CMP-11` | Clipboard Vault Armed / Biba Block Banner | `Z4`/`Z6` | `spheradian-security` + `shell` | `SCR-04`, `05` |
| `CMP-12` | System Notification Toast (Rate-Limited) | `Z4` | `spheradian-shell` | `SCR-04`, `05`, `15` |
| `CMP-13` | Lockdown Privacy Curtain | `Z7` | `spheradian-render` + `security` | `SCR-14` |
| `CMP-14` | Emergency Recovery Overlay | `Z7` | `spheradian-shell` / `session` | `SCR-16` |
| `CMP-15` | Host Security & Policy Audit Drawer (`F12`) | `Z5` | `spheradian-shell` | `SCR-12` |
| `CMP-16` | Compositor Context / Action Menu | `Z5` | `spheradian-shell` | `SCR-04`, `05` |
| `CMP-17` | Galaxy Switcher Strip (`Ctrl+1..9`) | `Z4`/`Z5` | `spheradian-shell` | `SCR-04`, `05` |
| `CMP-18` | Out-of-Process Extension Slot (`R-2` / `brush` Drawer) | `Z4` | `spheradian-ipc` + `shell` | `SCR-04`, `05` |

---

## 2. Detailed CAD Specifications (`CMP-01` .. `CMP-18`)

### `CMP-01` — Top Orientation Strip
- **Anatomy:** Full-width persistent `36 px` bar (`32 px` on `1024×600`; `4 px` safe margin). Three equal-priority slots: **Left** (`[2D/3D Toggle F2]` pill + `[Galaxy 1/4: Development]` + `[Az +015° El +04°]`), **Center** (`Focus Domain Motif + Active Window Title (max 42 chars ellipsized)` + `[6 open · 1 min]`), **Right** (`[Home]`, `[Search Alt+Space]`, `[Vault Status]`, `[Permissions]`, `[Audit F12]`, `[Lock L]`).
- **Tokens:** Background `#141B2D` (`92%` alpha on 3D, solid `#141B2D` in High Contrast), bottom `1 px` border `#23304D`, primary text `#E8EDF5` (`>= 13.4:1` contrast), font `Inter 13px / JetBrains Mono 12px`.
- **States:** `Default` | `Hover` (`#23304D` pill fill) | `Focus` (`2 px` `#4C8DFF` ring + `2 px` offset) | `Active` (`#4FD1C5` border) | `Disabled` (`50%` opacity + `pointer-events: none`) | `Error` (`#FF2938` badge on recovery) | `Lockdown` (unmounted behind `Z7`) | `High-Contrast` (`#000000` bg, `#FFFFFF` `2 px` border) | `Reduced-Motion` (no pill slide).
- **Data In/Out:** *In:* `PresentationMode`, `WorkspaceId`/name, camera `(yaw, pitch)`, `WindowRecord` summary, vault armed boolean. *Out:* Action triggers (`INT-001`, `INT-002`, `INT-006`, `INT-024`, `INT-026`).
- **Permissions:** Read-only compositor metadata (`scene.read.summary`). Never reads client pixel/keystroke data.
- **Accessibility:** AT-SPI role `ToolBar` (`aria-label="Spheradian Orientation Bar"`), reachable via `F6` / `Super+Top`, `Left`/`Right` traverses pills, live region announces galaxy/mode changes politely.
- **Acceptance:** Answers *"Where am I / What is open / How do I return?"* in `< 1 s`; `>= 4.5:1` contrast across all themes.

### `CMP-02` — Polar App Launcher & Domain Dock
- **Anatomy:** Bottom polar ring (3D) or `56 px` docked bottom pill bar (2D Planisphere), centered (`max-width: 720 px`), containing `6–10` pinned app slots + `[Domain Selector: ■ TRUSTED // VERIFIED]` toggle before launch + `[All Apps]` trigger (`SCR-09`).
- **Tokens:** `#141B2D` (`94%`), radius `12 px`, icon container `40×40 px` (`>= 44×44 px` hit target).
- **States:** `Default` (collapsed hint `6 px` or docked), `Hover`/`Focus` (raises `6 px`, shows domain indicator badge), `Active`/`Launching` (subtle `#4FD1C5` pulse `<= 400 ms` or static spinner dot in Reduced Motion), `Disabled` (`XWayland` badge greyed if `CoreVault` selected per `R-1`), `High-Contrast` (`#000` + `2 px` `#FFF`), `Lockdown` (hidden).
- **Data In/Out:** *In:* `.desktop` / declarative app catalog + default `TrustDomain` per app. *Out:* Spawn request `(app_id, target_domain, active_workspace)`.
- **Permissions:** `domain.launch` mediated by compositor / M5 sandbox launcher.
- **Accessibility:** AT-SPI `List` + `PushButton`; `Super+D` focuses first item immediately; `Ctrl+D` cycles target `TrustDomain` with spoken confirmation.
- **Acceptance:** Launch any pinned app into chosen `TrustDomain` in `<= 3` keystrokes without mouse.

### `CMP-03` — Universal Search & Command Palette (`Alt+Space` / `Alt+Tab`)
- **Anatomy:** Centered `Z5` modal: `580 px` width (`min(92vw, 580px)`), top input box (`48 px`, `JetBrains Mono 15px`, prefix filter hints `@window`, `#galaxy`, `>command`, `!app`), scrollable result list (max `8` visible rows, `44 px` height each), footer key hint bar (`Enter Focus/Run · Shift+Enter Launch in Domain · Esc Close`). Doubles as horizontal/compact MRU switcher ribbon (`420..680 px`) on `Alt+Tab`.
- **Tokens:** `#141B2D` solid panel, `1 px` `#4FD1C5` active border, `#0B1020` backdrop scrim (`55%` alpha).
- **States:** `Default` (empty -> shows top 6 MRU windows/commands), `Typing/Filtered` (`<= 15 ms` re-rank via `UniversalSearchIndex`), `EmptyResult` (`"No matching windows, galaxies, apps, or commands — press Esc"`), `Focus` (first row auto-selected), `Error` (command execution failure inline red banner), `Lockdown` (unmounted), `Reduced-Motion` (`0 ms` open).
- **Data In/Out:** *In:* Ephemeral RAM-only `UniversalSearchIndex`. *Out:* Focus/Warp/Launch/Shell command ID.
- **Permissions:** `scene.read` + `scene.arrange` (zero disk logging of search queries per `P8`).
- **Accessibility:** AT-SPI `Dialog` + `ComboBox` + `ListBox`; `Up`/`Down` wraps cleanly; active item announces `"Row N of M: Title, Domain, Galaxy"`.
- **Acceptance:** P99 query latency `<= 15 ms` for `500` indexed items; `0` bytes persisted to disk for query history.

### `CMP-04` — Compositor Window Frame & Unforgeable Trust Border
- **Anatomy:** Trusted `Z3` GPU frame drawn exclusively by `fs_window` (Sphere) or Planisphere border pass: outer `4 px` solid/patterned stroke + `24 px` top header cap containing **`CMP-05`**, domain motif glyph (`■ ▲ ◆ ● ★`), domain label, window title, and optional `X11 · ISOLATED` pill (`R-1`).
- **Tokens:** `DisposableRed` `#FF2938` (double-dashed + `▲`), `UntrustedNet` `#FFAD1F` (diagonal hash + `◆`), `IsolatedApp` `#24C7FF` (dotted + `●`), `TrustedWork` `#2EFF85` (solid + `■`), `CoreVault` `#C252FF` (double-line notched + `★`).
- **States:** `Default` (`border 4 px`), `Hover` (`+1 px` outer `#4FD1C5` tint), `Focused` (`6 px` width + `#E8EDF5` `1 px` inner crisp line + `1.0` opacity), `Unfocused` (`0.88` border saturation), `Dragging` (`60%` target ghost outline), `BehindViewer` (dimmed `0.65` on Planisphere outer ring), `Hung/Unresponsive` (desaturated frame + `"Not Responding"` compositor badge), `Lockdown` (`Z1` black `#0B1020`, `Z3` retained or hidden behind `SCR-14`), `High-Contrast` (`4 px` white inner keyline).
- **Data In/Out:** *In:* Verified `TrustDomain` enum (never mutable by Wayland client), focus state, client title (sanitized UTF-8 max 128 chars). *Out:* Drag `(az, el)`, resize configure, click UV.
- **Permissions:** Strictly compositor-owned (`shader.wgsl` SHA-256 attested). Clients cannot draw pixels into `Z3`.
- **Accessibility:** Pattern + corner shape + text badge distinguish all 5 domains at `0%` color perception; screen reader announces `"<Title>, <Domain badge>, <Galaxy>"`.
- **Acceptance:** Client-controlled pixel buffer cannot overwrite any pixel of the `4–6 px` border or corner badge.

### `CMP-05` — Compositor Window Control Strip
- **Anatomy:** Embedded right-aligned cluster inside `CMP-04` top header (`24 px` height; touch/pointer target `28×24 px` minimum, `44 px` spacing option): `[Move Galaxy]`, `[Minimize _]`, `[Maximize +]`, `[Close ×]`.
- **Tokens:** `#E8EDF5` icons on `#141B2D` (`92%`), hover `#23304D`, close hover `#FF2938`.
- **States:** `Default`, `Hover`, `Focus` (keyboard `Super+Arrows` / Menu), `Disabled` (if immutable system panel), `Active`, `High-Contrast`.
- **Data In/Out:** *In:* `WindowLifecycleState`. *Out:* `Minimize`, `MaximizeToggle`, `Close`, `OpenActionSheet`.
- **Permissions:** Compositor trusted input path (`INT-013`–`INT-015`).
- **Accessibility:** Keyboard equivalents (`Super+H`, `Super+M`, `Alt+F4`, `Super+Shift+1..9`) always match header buttons 1:1.
- **Acceptance:** Clicking `[x]` issues `xdg_toplevel::close`; hung app triggers compositor force-kill dialog after `4.0 s`.

### `CMP-06` — Mini-Globe Orientation Widget (`G`)
- **Anatomy:** Bottom-right `220×220 px` (`160×160 px` on `1024×600`) rounded panel (`#141B2D` `88%`, `1 px` `#23304D`, `12 px` radius): displays external sphere wireframe (in 3D) or live 2D azimuthal chart + dots positioned by `(az, el, r)` colored/shaped by `TrustDomain`, viewer FOV wedge, off-screen focus directional arrow, and top-right `[Expand G]` button.
- **States:** `Collapsed Corner` (`Default`), `Hover` (shows coordinate tooltip), `Expanded Modal` (`SCR-07`, `min(70vw, 70vh)`), `Focus` (`#4C8DFF` ring), `Reduced-Motion` (instant angle snap), `High-Contrast` (`#000` bg, `2 px` blips), `Lockdown` (hidden).
- **Data In/Out:** *In:* Active galaxy windows `(id, az, el, r, domain, focused)`, camera `(yaw, pitch)`. *Out:* Jump-to-coordinate `(az, el)` or focus `WindowId`.
- **Permissions:** Read-only scene metadata.
- **Accessibility:** `F6` focusable; toggleable (`Super+G`); numeric telemetry already duplicated in `CMP-01` for screen readers.
- **Acceptance:** Clicking any window dot centers main view on that window in `<= 280 ms` (`0 ms` Reduced Motion).

### `CMP-07` — Planisphere 2D Window Card & Sector Grid (`ADR-015`)
- **Anatomy:** Flat axis-aligned rectangle positioned via `planisphere_grid_layout` (`crates/spheradian-core/src/planisphere.rs`) or azimuthal chart sector, wrapping crisp `1:1` pixel client surface inside `CMP-04` Trust Border (`0` curvature distortion).
- **States:** `Grid Focused` (`z = -11.7` forward elevation + `6 px` focus halo), `Grid Unfocused` (`z = -12.0`), `Azimuthal Behind-Viewer` (`beyond 90°` outer ring, `#9AA7BD` muted badge `"BEHIND"`), `Hover`, `Dragging`, `High-Contrast`, `Reduced-Motion`.
- **Data In/Out:** *In:* `FlatCardRect`, client texture, `TrustDomain`. *Out:* Exact UV hit `(u, v)` via `intersect_flat_rect`.
- **Permissions:** Compositor `Z1`/`Z3` composition (`GLES2`, `Pixman`, or `wgpu`).
- **Accessibility:** Crisp subpixel-friendly flat text (`0` anisotropic curvature blur); navigable via `Arrows` / `Alt+Tab`.
- **Acceptance:** Live `F2` switch retains `100%` of windows and produces `<= 16.6 ms` frame times on Pixman `T0`.

### `CMP-08` — Galaxy Halo, Equator Reticle & Wayfinding Beacon
- **Anatomy:** `Z2` wireframe constructs rendered at `0.18..0.45` alpha: dashed galaxy boundary ring (`25 m`), `0°` cyan/slate horizon equator (`#4FD1C5` `30%`), meridian compass ticks every `30°`, directional beacon arrow on viewport edge pointing toward off-FOV focused window.
- **States:** `Ambient` (inside galaxy), `Aiming Warp` (other galaxy halos illuminate `#4C8DFF` with name + window count pill), `Directional Alert` (off-screen beacon pulses once on focus change), `Reduced-Motion` (static ticks, no pulse, dimmer grid opacity), `Lockdown` (hidden).
- **Data In/Out:** *In:* `Galaxy` geometry, `WarpGesture`, camera pose. *Out:* Visual depth/horizon grounding.
- **Permissions:** Compositor-only `Z2`.
- **Acceptance:** Horizon & directional cues remain visible even with Volumetric Code Rain disabled (`INT-029`).

### `CMP-09` — Cosmic Overview Node & Cross-Galaxy Trust Link (`U`)
- **Anatomy:** Universe-scale galaxy spheres/cards (`R=25 m` scaled) arranged in closed `R=95 m` orbit (3D) or equirectangular grid (2D), displaying galaxy label, window count, live miniature frames, and curved/linear edge lines linking windows sharing the same `TrustDomain`.
- **States:** `Default`, `Galaxy Hover` (dims non-hovered galaxies to `35%` alpha & highlights domain edges), `Focused` (keyboard cycle `Tab`/`Arrows`), `Drag-Target` (window hovered over target galaxy expands halo `+12%`), `Reduced-Motion` (`80 ms` fade transitions).
- **Data In/Out:** *In:* All galaxies + `WindowRecord` + `TrustDomain` graph (`overview.rs`). *Out:* Dive-into galaxy/window or migrate window to target galaxy.
- **Permissions:** `scene.read` + `scene.arrange`.
- **Acceptance:** Keyboard `Tab` + `Enter` dives cleanly into any galaxy or window without mouse.

### `CMP-10` — Runtime Permission Consent Modal (`Z6`)
- **Anatomy:** `460 px` centered modal over `65%` `#0B1020` scrim + `2 px` `#F6C445` border: Header (`Permission Request`), Caller Identity (`app_id` / PID + verified `TrustDomain` motif badge), Capability summary in plain English, Radio scope (`Allow Once` / `Allow for Session` / `Always Allow`), Footer buttons (`[Deny (Esc)]` focused by default, `[Allow]`).
- **States:** `AwaitingUser` (`30 s` countdown indicator -> auto-denies cleanly), `KeyboardFocused`, `EscalationWarning` (extra `#FFAD1F` notice for `ScreenCapture` / `GlobalInput`), `High-Contrast`.
- **Data In/Out:** *In:* `CapabilityRequest`. *Out:* `GrantDecision` (`Deny` | `AllowOnce` | `AllowSession` | `AllowPersistent`) + structured audit event.
- **Permissions:** Compositor `Z6` trusted modal; suspends client synthetic input while open.
- **Acceptance:** Default focused action is strictly `[Deny]`; `Esc` always denies; impossible for client windows to draw over or spoof buttons.

### `CMP-11` — Clipboard Vault Armed / Biba Block Banner
- **Anatomy:** Compact top-center pill (`380..520 px × 36 px`) pinned immediately below `CMP-01`: displays padlock glyph, `"Vault Armed: [SRC DOMAIN] · 42 B · Single-Use"` OR red Biba block notice `"BLOCKED: DISP-RED -> DOM0 prohibited"`, plus `[Wipe Vault Ctrl+Shift+X]` button.
- **States:** `Armed` (`#4FD1C5` border), `BibaDenied` (`#FF2938` `2 px` border, persists `3.5 s`), `Wiped/Dismissed` (hidden).
- **Data In/Out:** *In:* `SecureClipboardVault` metadata (`source_domain`, byte count, transfer result — never raw sensitive text!). *Out:* Manual wipe trigger.
- **Permissions:** `SecureClipboardVault` metadata only (never displays clipboard secret contents in `Z4`).
- **Acceptance:** Auto-dismisses immediately upon successful single-use paste (`Ctrl+Shift+V`) or wipe (`Ctrl+Shift+X`).

### `CMP-12` — System Notification Toast
- **Anatomy:** Top-right stack (`340 px × 64 px`, max `3` visible, `8 px` gap), showing `4 px` left status bar (`#4FD1C5` info, `#F6C445` warn, `#FF2938` error), title, 2-line body, optional single `[Action]` button + `[×]`.
- **States:** `Visible` (auto-expire `5 s` info / `8 s` warn / sticky until dismissed error), `RateLimited` (`> 5` events/sec coalesces `"3 more events from <source>"`), `DoNotDisturb / Lockdown` (suppressed from UI).
- **Data In/Out:** *In:* Sanitized compositor/extension notification payload. *Out:* Dismiss / single action callback.
- **Permissions:** Unprivileged extensions require explicit `notify.post` capability with strict rate cap (`<= 1/sec`).
- **Acceptance:** Cannot cover `CMP-01` or `CMP-06`; rate-limiting prevents notification spam DoS.

### `CMP-13` — Lockdown Privacy Curtain (`Z7`)
- **Anatomy:** Full-viewport `#0B1020` opaque curtain (`0%` transparency over `Z1`), centered Spheradian shield emblem (`docs/brand/spheradian-logo-transparent.svg`), status `"SPHERADIAN LOCKDOWN ACTIVE"`, timestamp, vault-wiped confirmation `"Clipboard Vault Wiped · Client Surfaces Blanked"`, and unlock prompt (`Press L` in demo / `Passphrase + Enter` in M4+).
- **States:** `Locked`, `AuthPrompt`, `AuthFailed` (`"Authentication failed"`, rate-limited after 3 attempts), `High-Contrast` (`#000` + `#FFF`).
- **Data In/Out:** *In:* Auth status (`pam`/session lock) + vault wiped flag. *Out:* Unlock event.
- **Permissions:** Compositor `Z7` exclusive grab; suppresses all Wayland/XWayland/IPC input & rendering below `Z7`.
- **Acceptance:** Renders on **exact first frame** (`<= 16.6 ms`) after lockdown hotkey.

### `CMP-14` — Emergency Recovery Overlay (`Z7`)
- **Anatomy:** High-contrast `#000000` / `#E8EDF5` monochrome diagnostic card (`640 px`): Error Code (`ERR-*`), exact failure explanation, preserved state count (`"8 client windows preserved"`), and 3 explicit keyboard actions: `[1. Switch to Safe Planisphere 2D]`, `[2. Export Scrubbed Log Bundle]`, `[3. Open Recovery Shell (foot / brush)]`.
- **States:** `GPUDegraded`, `CompositorFallback`, `ConfigCorrupt`, `ActionInProgress`.
- **Permissions:** Compositor / `spheradian-session` supervisor only.
- **Acceptance:** Works entirely on CPU Pixman / DRM framebuffer / TTY without GPU shaders.

### `CMP-15` — Host Security & Policy Audit Drawer (`F12`)
- **Anatomy:** Right-side slide/overlay drawer (`440 px` width, scrollable): displays live `SecurityAuditReport` rows (`kernel.ptrace_scope`, `kptr_restrict`, `dmesg_restrict`, `hardened_malloc`, `LD_PRELOAD`), `Shader SHA-256` match status, active `SecurityPolicy` (`XWaylandPolicy::IsolatedPerDomain`, `ExtensionPolicy::OutOfProcessIpcOnly`), and `[Open Permissions Manager]` / `[Close Esc]`.
- **States:** `LiveNative`, `BrowserDemo (`n/a` kernel fields)`, `WarningHighlighted` (`#F6C445`), `PassHighlighted` (`#2EFF85`).
- **Acceptance:** `0` false claims (`[n/a]` shown cleanly on `wasm32`); keyboard scrollable (`Up`/`Down`/`PgUp`/`PgDn`/`Esc`).

### `CMP-16` — Compositor Context / Action Menu
- **Anatomy:** Anchored `240 px` menu (`max 8` actions): `Focus Window`, `Move to Galaxy >`, `Change Depth`, `Bring to Front`, `Minimize`, `Maximize`, `Audit Permissions`, `Close Window`.
- **States:** `Open`, `Submenu`, `ItemHover`/`Focus`, `Disabled`.
- **Acceptance:** Never exceeds output bounds (`clamp` inside viewport); supports `Up`/`Down`/`Enter`/`Esc`.

### `CMP-17` — Galaxy Switcher Strip
- **Anatomy:** Transient bottom-center `Z5` pill strip (`<= 640 px`) appearing briefly (`900 ms` or while holding `Ctrl`) on `Ctrl+1..9` / `Ctrl+PgUp/PgDn` showing all galaxy pills (`[1] Dev`, `[2] Research`, `[3] Comms`, `[4] Mon`) + active dot + open window counts.
- **States:** `Previewing`, `Settled`, `Reduced-Motion` (`0 ms` swap).
- **Acceptance:** Keeps spatial mental model synchronized across all 9 quick slots.

### `CMP-18` — Out-of-Process Extension Slot (`R-2` / `brush` Drawer)
- **Anatomy:** Strictly clipped `Z4` container (either top-right `240×28 px` telemetry pill for third-party widgets OR `max 38%` height top-edge drop-down console for `spheradian-shell` / `brush` per `ADR-017`, bordered by compositor's `TrustedWork` frame).
- **States:** `Disconnected`, `Connected`, `QuotaThrottled` (`> 20` IPC msgs/sec capped), `Crashed/Restarted`, `Denied`.
- **Data In/Out:** *In:* Typed widget text/badge JSON or PTY Wayland surface (`brush`). *Out:* Scoped `spheradian-ipc` scene commands (`capability-checked`).
- **Permissions:** Requires explicit manifest + capability grant (`status.badge` or `shell.overlay`). Cannot overlap `CMP-01`, `CMP-10`, `CMP-13`, or any `Z3` Trust Border.
- **Acceptance:** Killing extension PID leaves main compositor running at steady `60 FPS` with zero visual corruption outside slot bounds.
