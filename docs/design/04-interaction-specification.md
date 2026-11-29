# 04 — Interaction & Input Specification (`INT-001` .. `INT-032`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Formal contract for every keyboard, pointer, wheel/trackpad, chord, spatial, Planisphere, controller, vault, and recovery interaction (`INT-001`–`INT-032`), plus passthrough reservation rules preventing key collisions with focused terminal/editor clients.
- **Dependencies:** [03-user-flows.md](03-user-flows.md), [07-spatial-model.md](07-spatial-model.md), [11-accessibility-specification.md](11-accessibility-specification.md)
- **Acceptance Criteria:**
  - [x] Every interaction specifies Trigger, Context, Preconditions, Visual/Audio Feedback, Max Animation Duration (`ms`), Interruptibility, Reduced-Motion Behavior, Performance Impact, Fallback, and Acceptance Criteria.
  - [x] Keybinding passthrough distinguishes compositor-global shortcuts vs. focused-client keys (`WASD`/`L`/`G`/`M`/`U`/`R` never hijack text typing inside focused Wayland/XWayland clients).
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 32-Interaction Specification.`

---

## 1. Input Arbitration & Client Passthrough Rule (Critical UX Fix)

`[FACT]` In `src/main.rs` (`07695db`), single-letter shortcuts such as `L`, `G`, `U`, `M`, `R`, `W/A/S/D` check `compositor_shortcut_active` (`focused_window.is_none() || free_look_mode || presentation_mode == ...`) when real Wayland windows are focused so users typing inside a terminal or browser are not disrupted.

`[DECISION]` Standardize two strict input tiers across all screens:
1. **Unconditional Compositor Chords (Always Intercepted by Trusted Path):** Require `Alt`, `Super`, `Ctrl+Shift`, or dedicated `F`-keys (`F2`, `F11`, `F12`, `Alt+Tab`, `Alt+Space`, `Super+L`, `Ctrl+Shift+C/V`, `Super+1..9`, `Esc` during compositor modal). Client apps NEVER intercept these.
2. **Spatial Navigation Single-Key / Unmodified Keys (`WASD`, `QE`, `L`, `G`, `U`, `R`, `Home`, `M`):** Active ONLY when **no client window holds keyboard text focus** (`focused_window.is_none()` OR `free_look_mode == true` OR `UniversalSearch` / `Overview` active). When a Wayland/XWayland window holds focus, use `Super+<key>` equivalents (`Super+L` Lockdown, `Super+G` Mini-Globe, `Super+U` Overview, `Super+Home` Center, `Super+Arrows` Camera orbit).

---

## 2. Master Interaction Catalog (`INT-001` .. `INT-032`)

### 2.1 Mode, Search & Focus Navigation (`INT-001` .. `INT-008`)

| ID | Action | Trigger | Context | Preconditions | Feedback | Max Anim (ms) | Interruptible | Reduced Motion | Perf Budget | Fallback | Acceptance |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `INT-001` | Toggle Sphere <-> Planisphere 2D | `F2` / click `CMP-01` pill / `brush presentation toggle` | Any non-lockdown | `>= 0` windows | Unroll / grid settle + `CMP-01` badge flip | `220 ms` (`<= 50 ms` state flip) | Yes (`F2` reverses) | `<= 80 ms` cross-fade (`0 ms` if `instant`) | `<= 2.0 ms/frame` | Stays Planisphere on `T0` Pixman/GLES2 + toast | `Windows` & `FocusHistory` invariant `100%` |
| `INT-002` | Universal Search / Command Palette | `Alt+Space` / `Super+/` / `Super` tap (`>= 180 ms` clean release) | Any non-lockdown | Search index active | `CMP-03` modal open (`Z5`), focus query field | `120 ms` | Yes (`Esc` closes) | `0 ms` snap | `<= 1.0 ms` query | Plain sorted list if filter empty | Focuses any of 20 windows in `<= 2` keystrokes; query P99 `<= 15 ms` |
| `INT-003` | Cycle Next Window (MRU) | `Alt+Tab` / Gamepad `RB` | Workspace | `>= 1` visible window | `CMP-03`/`SW` MRU ribbon + focus halo jump | `140 ms` camera slew | Yes (rapid repeat queues `0 ms`) | `0 ms` snap | `<= 0.5 ms` | Deterministic ascending `WindowId` | Matches `FocusHistory::cycle_next` exact order |
| `INT-004` | Cycle Prev Window (MRU) | `Alt+Shift+Tab` / Gamepad `LB` | Workspace | `>= 1` visible window | Reverse highlight + focus halo jump | `140 ms` | Yes | `0 ms` snap | `<= 0.5 ms` | Deterministic order | Reverse of `INT-003` verified |
| `INT-005` | Focus Clicked Window | `LMB` click on `Z1`/`Z3` | `SCR-04` or `SCR-05` | Hit test inside card/patch | Border focus boost + UV surface click forward | `0 ms` focus / `<= 220 ms` optional bring-to-front | Yes | `0 ms` | `< 0.2 ms` raycast | Keyboard `Alt+Tab` | `intersect_ray_uv` / `intersect_flat_rect` maps exact pixel `(x, y)` |
| `INT-006` | Recenter / Return Home | `Home` (`Super+Home` when app focused) or `R` | `SCR-04`, `SCR-05` | Active galaxy | Yaw/pitch reset to canonical front `(0, 0)` + flash home reticle | `280 ms` | Yes (any look/drag cancels) | `0 ms` instant reset | `<= 0.2 ms` | Click `[Home]` in `CMP-01` | Always answers *"How do I return?"* in `< 1 s` |
| `INT-007` | Toggle Free-Look Mode | `Space` / `Tab` (unlocked) or `Super+Space` | `SCR-04` Sphere | Sphere active | Crosshair reticle appears; client keyboard paused | `80 ms` | Yes | `0 ms` | `0 ms` | Arrow/drag camera rotate | Prevents stray typing during flight |
| `INT-008` | Undo Last Spatial Action | `Ctrl+Alt+Z` | `SCR-04`, `SCR-05` | `SpatialUndoStack` non-empty | Restores window/presentation + `CMP-12` toast (`"Undid move"`) | `220 ms` | Yes | `0 ms` snap | `<= 0.2 ms` | Manual drag / `F2` | Restores `(workspace, az, el, r)` or `PresentationMode` |

### 2.2 Camera, Window Spatial Control & Galaxies (`INT-009` .. `INT-020`)

| ID | Action | Trigger | Context | Preconditions | Feedback | Max Anim (ms) | Interruptible | Reduced Motion | Perf Budget | Fallback | Acceptance |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `INT-009` | Orbit Sphere / Pan Planisphere | `RMB` / `MMB` drag, `LMB` empty space drag, or `Super+Arrows` | `SCR-04`, `SCR-05` | Not locked | Damped yaw/pitch (`pitch` clamped `[-75°, +75°]`) | Frame-paced follow (`<= 180 ms` settle) | Immediate stop on `Esc`/`Home` | Step snap (`15°` per press) | `<= 0.3 ms` | `Alt+Tab` / Search | Never flips upside-down (`gimbal` clamp) |
| `INT-010` | Free Flight Inside Sphere | `WASD`/`QE` (+`Shift` boost) when unlocked, or Wheel on empty space | `SCR-04` | Sphere active | Camera translates bounded inside `R_galaxy - 2.0 m` | Continuous settle (`<= 200 ms`) | Immediate on release | Step discrete translate | `<= 0.3 ms` | `Home` resets to origin | Camera never escapes universe (`R=95 m`) |
| `INT-011` | Move Window Along Sphere / Grid | `LMB` drag on `CMP-04` chrome / `Super+Shift+Arrows` | `SCR-04`, `SCR-05` | Window movable | Snap-to-grid subtle tick + ghost target halo | `0 ms` while dragging (`<= 140 ms` snap) | `Esc` cancels drag | `0 ms` snap | `<= 0.5 ms` | Keyboard move via Search `> move` | `Pushes` undo entry onto `SpatialUndoStack` |
| `INT-012` | Adjust Window Radial Depth | Wheel scroll over hovered window or `Super+Ctrl+Up/Down` | `SCR-04`, `SCR-05` | Window hovered/focused | Clamped `4.0 m .. 24.5 m` (or Z-scale in 2D) + depth readout | `120 ms` | Yes | `0 ms` step (`1.5 m`) | `<= 0.2 ms` | Mini-Globe scroll | Radius never leaves `[4.0, 24.5]` |
| `INT-013` | Toggle Window Maximize / Restore | `Super+M` / click `CMP-05` `[+]` | `SCR-04`, `SCR-05` | Focus exists | Window expands to frontal comfort FOV (`72°`) or Planisphere full workspace below `CMP-01` | `180 ms` | Yes | `0 ms` | `<= 0.5 ms` | App client maximize | Leaves `CMP-01` top strip unobscured |
| `INT-014` | Minimize / Hide Window | `Super+H` / click `CMP-05` `[_]` | `SCR-04`, `SCR-05` | Focus exists | `WindowLifecycleState::Minimized`; advances MRU focus | `140 ms` | Yes | `0 ms` | `<= 0.2 ms` | Restore via `Alt+Space` / `Alt+Tab` | Hidden window excluded from spatial clutter |
| `INT-015` | Close Client Window | `Alt+F4` / `Super+Q` / click `CMP-05` `[x]` | Any | Window exists | Sends Wayland `xdg_toplevel::close` (`4 s` hang detect -> `ForceKill` prompt) | `120 ms` fade | N/A | `0 ms` | `<= 0.2 ms` | Confirm force kill on hung PID | `FocusHistory` updates cleanly |
| `INT-016` | Expand / Collapse Mini-Globe | `G` (`Super+G` if app focused) / `RMB` on Mini-Globe | `SCR-04`, `SCR-05` | Not lockdown | `CMP-06` scales from `220 px` corner to `60%` viewport centered modal (`SCR-07`) | `200 ms` | Yes (`Esc` collapses) | `0 ms` | `<= 0.8 ms` | Search overlay `Alt+Space` | Works identically as 2D chart in Planisphere |
| `INT-017` | Jump via Mini-Globe Click | `LMB` click window/coord inside `CMP-06` | `SCR-04`, `SCR-05`, `SCR-07` | Inside Mini-Globe | Slew camera / focus clicked window cleanly | `280 ms` | Yes | `0 ms` | `<= 0.2 ms` | `Alt+Tab` | Click accuracy within `4 px` hit target |
| `INT-018` | Switch Galaxy Directly | `Ctrl+1..9` / `Ctrl+PgUp/PgDn` | `SCR-04`, `SCR-05` | Target galaxy `<= N` | Eased warp (Sphere) or chart pan (Planisphere); **clears client key focus on arrival** | `320 ms` (`<= 400 ms` hard cap) | Yes (`Esc` aborts) | `0 ms` instant switch | `<= 1.5 ms` | Search `Alt+Space` | Never carries stale client focus into foreign domain |
| `INT-019` | Space Warp Chord (+ Carry Window) | Hold `LMB+RMB`, drag `> 24 px` toward galaxy halo, release (start on window to carry) | `SCR-04` | `>= 2` galaxies | Reticle locks onto target halo; warp FOV pulse (`+10°` max); releases cancel if `< 24 px` | `350 ms` | Yes (`Esc` / short drag cancels) | Chord switches cleanly without FOV pulse | `<= 1.5 ms` | `Ctrl+1..9` or `Super+Shift+1..9` | Zero accidental galaxy jumps on `< 24 px` tremor |
| `INT-020` | Toggle Cosmic Overview Graph | `U` (`Super+U` if app focused) / `Esc` to exit | `SCR-04`, `SCR-05` <-> `SCR-06` | `>= 1` galaxy | Pulls to `SCR-06` universe orbit / equirectangular map showing galaxy halos & trust-domain links | `300 ms` | Yes (`Esc`) | `<= 80 ms` fade | `<= 2.0 ms` | `Ctrl+1..9` switcher | Displays every galaxy & cross-galaxy trust edges |

### 2.3 Security, Vault, System & Recovery (`INT-021` .. `INT-032`)

| ID | Action | Trigger | Context | Preconditions | Feedback | Max Anim (ms) | Interruptible | Reduced Motion | Perf Budget | Fallback | Acceptance |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `INT-021` | Vault Copy (Trusted Path) | `Ctrl+Shift+C` | `SCR-04`, `SCR-05` | Focused window exists | Copies client selection into `SecureClipboardVault`, arms `CMP-11` banner (`D_src`) | `80 ms` banner in | Yes | `0 ms` | `<= 1.0 ms` | Per-domain manual export | Never triggers silently without `Ctrl+Shift+C` |
| `INT-022` | Vault Paste (Biba MAC) | `Ctrl+Shift+V` | `SCR-04`, `SCR-05` | Vault armed | Checks `can_transfer_clipboard_to`: injects + **wipes vault** OR shows red Biba block banner | `80 ms` flash | N/A | `0 ms` | `<= 1.0 ms` | `Ctrl+Shift+X` clears vault | `CoreVault` rejects lower domains `100%`; zero post-paste bytes |
| `INT-023` | Wipe Clipboard Vault Manually | `Ctrl+Shift+X` | Any non-lockdown | Vault armed | Vault zeroized immediately; `CMP-11` dismisses | `60 ms` | N/A | `0 ms` | `< 0.1 ms` | Lockdown (`INT-024`) also wipes | Memory cleared before unlock |
| `INT-024` | Instant Lockdown Mode | `L` (unlocked) / `Super+L` / `Super+Shift+L` | Any | None | All `Z1` client surfaces black `#0B1020`, vault wiped, `SCR-14` curtain drawn | **`<= 16.6 ms` (1 frame)** | Protected until auth/unlock | **`<= 16.6 ms`** | `< 0.2 ms` | Always active | Zero pixels of client content visible after 1st frame |
| `INT-025` | Unlock Session from Lockdown | Press `L` (demo) or passphrase + `Enter` | `SCR-14` | Locked | Restores exact prior `PresentationMode`, galaxy, and focus | `120 ms` | N/A | `0 ms` | `<= 0.5 ms` | TTY recovery console | Invalid passphrase shakes input (`<= 120 ms`), logs failure |
| `INT-026` | Host Security Audit Drawer | `F12` | Any non-lockdown | None | Opens `SCR-12` (`CMP-15`) showing `SecurityAuditReport` (`sysctl`, SHA-256, XWayland/IPC status) | `120 ms` | Yes (`Esc`/`F12`) | `0 ms` | `<= 2.0 ms` | `brush security audit` | Displays `[n/a]` gracefully in `wasm32` |
| `INT-027` | Open Permission Manager | `Alt+Space` -> `permissions` / `Super+P` | Workspace | None | Opens `SCR-10` showing apps/extensions × 10 capabilities | `120 ms` | Yes (`Esc`) | `0 ms` | `<= 1.0 ms` | `brush permissions list` | Live toggle revokes capability immediately |
| `INT-028` | Respond to Consent Modal | `Tab` / `Arrows` + `Enter` / `Esc` (`Deny`) | `SCR-11` (`CMP-10`) | Modal open (`Z6`) | Focuses `[Deny]` initially (`Esc` always denies) | `80 ms` close | Yes | `0 ms` | `<= 0.2 ms` | Auto-deny after `30 s` | Client input suspended until modal resolves |
| `INT-029` | Toggle Code Rain Ambient Effect | `M` (`Super+Shift+M` when app focused) | `SCR-04` | Render level `>= medium` | Cycles `Off` / `Slow` / `Normal` (Reading Cone always kept clear) | `150 ms` alpha fade | Yes | Forced `Off` always | Saves `<= 2.0 ms` when `Off` | Off on `T0`/Planisphere | Never obscures focused window text |
| `INT-030` | Toggle Fullscreen / Output Mirror | `F11` (nested/app) or `Super+F11` | `SCR-04`, `SCR-05` | Nested `winit` or app | Expands compositor host window or active Wayland window | `120 ms` | Yes | `0 ms` | `<= 0.5 ms` | Window resize | Reversible cleanly |
| `INT-031` | Open Drop-Down `brush` Shell (`ADR-017`) | ``Super+` `` (grave) or Gamepad `Select+Y` | Any non-lockdown | `spheradian-shell` alive | Slides `CMP-18`/terminal overlay (`<= 38%` screen height) for `warp`/`win`/`domain` builtins | `140 ms` | Yes (`Esc` / ``Super+` ``) | `0 ms` snap | `<= 1.0 ms` | `Alt+Space` commands | Runs confined to session domain; `0` compositor hangs |
| `INT-032` | Global Cancel / Escape Stack | `Esc` | Layered modals (`Z7`->`Z5`->`Z4`->`Client`) | Active modal/drag/warp/overview | Pops strictly 1 layer at a time (Drag/Warp -> Consent (`Deny`) -> Search/Audit/Dock -> Expanded Mini-Globe -> Overview -> Client) | `<= 100 ms` | Always immediate | `0 ms` | `< 0.1 ms` | `Home` (`INT-006`) | Never quits native OS session accidentally on bare `Esc` (unlike prototype) |
