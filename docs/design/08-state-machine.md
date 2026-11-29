# 08 — Subsystem State Machines

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Formal `stateDiagram-v2` diagrams, transition tables, invalid-transition guards, and recovery edges for all 10 runtime subsystems.
- **Dependencies:** [03-user-flows.md](03-user-flows.md), [10-security-architecture.md](10-security-architecture.md), [14-error-and-recovery-design.md](14-error-and-recovery-design.md)
- **Acceptance Criteria:**
  - [x] All 10 subsystems include formal Mermaid `stateDiagram-v2` state graphs and guard conditions.
  - [x] Every subsystem documents explicit fail-safe recovery transitions.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 10-Subsystem State Machines specification.`

---

## 1. Session Lifecycle (`spheradian-session` + Compositor)

```mermaid
stateDiagram-v2
    [*] --> Warmup: Boot / DRM Render Node (ADR-009)
    Warmup --> AuthGate: Auth required (M4+)
    Warmup --> Active: Live session / auto-login
    AuthGate --> Active: Passphrase verified
    Active --> Locked: Lockdown key (L / Super+L)
    Locked --> Active: Unlock verified
    Active --> SafePlanisphere: GPU cap / DeviceLost @ low
    SafePlanisphere --> EmergencyRecovery: Double fault in 60s
    Active --> EmergencyRecovery: Double fault / Shader SHA-256 fail
    Active --> Shutdown: Power / logout command
    SafePlanisphere --> Shutdown: Power / logout command
    EmergencyRecovery --> Shutdown: Reboot / exit
```
- **Guard:** Shader SHA-256 verification failure blocks GPU initialization and enters `SafePlanisphere` (Pixman CPU) or `EmergencyRecovery` directly without uploading unverified WGSL code.

## 2. Presentation Mode (`PresentationMode` + `CosmicOverview`)

```mermaid
stateDiagram-v2
    [*] --> Sphere3D: GPU >= GLES3/Vulkan & mode != planisphere
    [*] --> Planisphere2D: --mode=planisphere or <= GLES2/Pixman
    Sphere3D --> Planisphere2D: F2 / Toggle
    Planisphere2D --> Sphere3D: F2 (only if 3D hardware capable)
    Sphere3D --> Overview: U / Super+U
    Planisphere2D --> Overview: U / Super+U
    Overview --> Sphere3D: Esc / U / Select (prior=Sphere3D)
    Overview --> Planisphere2D: Esc / U / Select (prior=Planisphere2D)
    Sphere3D --> ForcedSafe2D: GPU DeviceLost @ low / Fault
```
- **Invariant:** Transition edges between `Sphere3D`, `Planisphere2D`, and `Overview` NEVER drop or mutate `WindowRecord` entries or `FocusHistory`.

## 3. Window Lifecycle (`Wayland` & `XWayland` Client Surfaces)

```mermaid
stateDiagram-v2
    [*] --> PendingSurface: xdg_toplevel / X11 MapRequest
    PendingSurface --> ActiveNormal: First valid buffer <= 4096x4096
    PendingSurface --> Rejected: Buffer validation fail (ERR-05)
    ActiveNormal --> Maximized: Super+M / [+]
    Maximized --> ActiveNormal: Super+M / Restore
    ActiveNormal --> Minimized: Super+H / [_]
    Maximized --> Minimized: Super+H
    Minimized --> ActiveNormal: Alt+Tab / Search / Dock click
    ActiveNormal --> Unresponsive: > 4.0s ping timeout after close
    Unresponsive --> ActiveNormal: Pong received
    Unresponsive --> Destroyed: Force kill confirmed
    ActiveNormal --> Destroyed: Client closes / disconnects
    Minimized --> Destroyed: Client closes
    Rejected --> [*]
    Destroyed --> [*]
```

## 4. Focus & MRU History (`FocusHistory`)

```mermaid
stateDiagram-v2
    [*] --> Unfocused: Session empty or galaxy change arrival
    Unfocused --> FocusedClient: Click / Alt+Tab / Search / First Commit
    FocusedClient --> ModalSuspended: Z5 Search / Z6 Consent / Z7 Lockdown
    ModalSuspended --> FocusedClient: Esc / Modal resolved (same window alive)
    ModalSuspended --> Unfocused: Target destroyed while suspended
    FocusedClient --> Unfocused: Target destroyed & no remaining windows
    FocusedClient --> FocusedClient: Focus another window (MRU push front)
```
- **Invariant (`[FACT]`):** Warping between galaxies clears `FocusedClient -> Unfocused` (`README.md`) so user keystrokes never spill immediately into a different `TrustDomain`.

## 5. Camera & Space Warp Navigation (`WarpGesture` + `SphereCamera`)

```mermaid
stateDiagram-v2
    [*] --> Settled: Velocity < threshold (0 redraws)
    Settled --> DampedOrbit: Mouse drag / Super+Arrows / Alt+Tab slew
    Settled --> FreeFlight: WASD/QE unlocked
    Settled --> WarpAiming: Hold LMB+RMB & drag > 24 px
    WarpAiming --> Settled: Release < 24 px or Esc (Cancel)
    WarpAiming --> WarpFlight: Release while galaxy halo locked
    WarpFlight --> Settled: Arrived & cleared keyboard focus
    DampedOrbit --> Settled: Error < 0.0005 rad or Home snap
    FreeFlight --> Settled: Keys released & velocity damped
```

## 6. Search & Command Palette (`UniversalSearchIndex`)

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> EmptyPrompt: Alt+Space (index snapshot built in RAM)
    EmptyPrompt --> Filtering: Key input <= 15 ms P99
    Filtering --> EmptyPrompt: Backspace clears query
    Filtering --> Closed: Enter (execute top/selected) / Esc
    EmptyPrompt --> Closed: Esc / Alt+Space
```
- **Privacy Guard:** Closing `UniversalSearch` immediately clears query buffer (`0` disk history).

## 7. Clipboard Vault (`SecureClipboardVault`)

```mermaid
stateDiagram-v2
    [*] --> Empty
    Empty --> Armed: Ctrl+Shift+C (seals payload + D_src, byte-bounded)
    Armed --> TransferAttempt: Ctrl+Shift+V in D_dst
    TransferAttempt --> Empty: can_transfer_clipboard_to == true -> Inject & Wipe
    TransferAttempt --> Armed: Biba MAC Denied -> Flash denial banner, do not paste
    Armed --> Empty: Ctrl+Shift+X or Lockdown (L) -> Zeroize bytes
```

## 8. Capability & Permission Grants (`CapabilityBroker`)

```mermaid
stateDiagram-v2
    [*] --> Undeclared
    Undeclared --> PromptPending: Request sensitive capability (e.g. ScreenCapture)
    Undeclared --> Denied: Policy forbids for TrustDomain (e.g. X11 in CoreVault)
    PromptPending --> GrantedOnce: User chooses Allow Once
    PromptPending --> GrantedSession: User chooses Allow Session
    PromptPending --> GrantedPersistent: User chooses Always Allow
    PromptPending --> Denied: User Esc/Deny OR 30s timeout
    GrantedOnce --> Undeclared: Action completes
    GrantedSession --> Revoked: Live revoke in SCR-10 OR session end
    GrantedPersistent --> Revoked: Live revoke in SCR-10
    Revoked --> Denied: Immediate fail-closed on next check
```

## 9. Lockdown Mode (`Z7` Privacy Boundary)

```mermaid
stateDiagram-v2
    [*] --> Unlocked
    Unlocked --> Locking: Press L / Super+L / Super+Shift+L
    Locking --> Locked: Wipe Vault + Clear Overlays + Shader Blank <= 16.6ms
    Locked --> AuthAttempt: Passphrase / Unlock input
    AuthAttempt --> Locked: Failed (rate-limit after 3 failures)
    AuthAttempt --> Unlocked: Success -> Restore exact prior state
```

## 10. GPU / Compositor Fault & Recovery

```mermaid
stateDiagram-v2
    [*] --> Nominal
    Nominal --> LevelDowngrade: First wgpu DeviceLost (drop high->med->low, keep WaylandServer)
    LevelDowngrade --> Nominal: Re-init succeeds & 30s stable -> mark settled
    LevelDowngrade --> PlanisphereDegraded: Second DeviceLost OR low failed
    PlanisphereDegraded --> TTYEmergency: Critical DRM/session unrecoverable
    Nominal --> ClientIsolatedFault: Wayland/XWayland/Extension crash -> clean remove + toast
    ClientIsolatedFault --> Nominal: Compositor loop uninterrupted
```
