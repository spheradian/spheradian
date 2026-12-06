# 20 — Sound Design & Procedural UI Audio Specification (`SND-001` .. `SND-016`)

- **Version:** `1.0.0`
- **Date:** `2026-12-06`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Authoritative sonic identity, procedural synthesis primitives, spatialization rules, `INT-001`–`INT-032` cue mapping, `SCR-13` user controls, accessibility parity, and compositor-to-`spheradian-audio-synth` IPC contract.
- **Dependencies:** [04-interaction-specification.md](04-interaction-specification.md), [06-screen-specifications.md](06-screen-specifications.md), [11-accessibility-specification.md](11-accessibility-specification.md), [14-error-and-recovery-design.md](14-error-and-recovery-design.md), [15-visual-system.md](15-visual-system.md), [19-implementation-contract.md](19-implementation-contract.md)
- **Cross-Repository Companion:** `spheradianos` `ADR-005` and `src/audio-synth/` (`spheradian-audio-synth`)
- **Acceptance Criteria:**
  - [x] Every UI audio cue maps to a deterministic `AudioCue` ID, synthesis primitive, max duration (`ms`), polyphony/ducking rule, and visual-parity counterpart.
  - [x] `100%` procedural synthesis via `spheradian-audio-synth` — zero bundled `.wav`/`.ogg` sample packs, preserving the `<= 500 MiB` SpheradianOS ISO budget.
  - [x] Compositor event emission is non-blocking (`<= 0.05 ms/frame`) and degrades silently if PipeWire/ALSA is absent (`ERR-09`).
- **Change History:**
  - `1.0.0 | 2026-12-06 | Initial Sound Design & Procedural UI Audio Specification.`

---

## 1. Sonic Identity & Aesthetic Direction

`[FACT]` Currently, `ADR-005` in [15-visual-system.md](15-visual-system.md) defines only two minimal audio cues (a boot arrival sine chime and an optional Biba-block click) implemented in `spheradianos` (`src/audio-synth/`), while [04-interaction-specification.md](04-interaction-specification.md) specifies visual feedback only.

`[DECISION]` Spheradian DE adopts a **console-grade procedural sonic identity** inspired by classic early-2000s spatial console interfaces (notably the dry, tactile, organic-sci-fi soundscape of the Original Xbox dashboard):

1. **Tactile & Warm, Never Shrilling:** Short, dry band-passed clicks for focus and grid snaps; warm low-mid resonant sweeps for mode and depth transitions; clean harmonic fifths for arrival and confirmation. No harsh square-wave beeps or novelty chimes.
2. **100% Procedural Synthesis (`spheradian-audio-synth`):** All cues are synthesized mathematically in real time from lightweight DSP primitives (sine/triangle oscillators, filtered noise bursts, exponential ADSR envelopes, and subtle stereo panning). Zero static audio asset files are shipped.
3. **Silence by Default on Continuous Motion:** Free-look camera orbit (`INT-009`) and continuous flight (`INT-010`) emit **zero** continuous sound. Audio cues fire only on discrete state transitions, snaps, lock-ons, warps, and security boundaries to prevent listener fatigue.
4. **Strict Visual Parity:** Every audio cue is strictly redundant with a visual indicator (focus halo, `CMP-12` toast, Biba flash `#FF2938`, or `SCR-13` muted status badge). Spheradian remains 100% usable with audio muted or absent.

---

## 2. Architecture & Cross-Repository Contract (`spheradian` <-> `spheradianos`)

```mermaid
flowchart LR
    CORE["spheradian-core (State Transitions & Spatial Coords)"] -->|"AudioEvent (cue_id, azimuth_rad, radius_m)"| QUEUE["Lock-Free Bounded Ring Buffer (cap=16)"]
    QUEUE -->|"Non-blocking try_send (<= 0.05 ms)"| BRIDGE["spheradian-audio-bridge (Unix Datagram / PipeWire Client)"]
    BRIDGE -->|"IPC Cue Packet"| SYNTH["spheradian-audio-synth (spheradianos DSP Engine)"]
    SYNTH -->|"Zero-alloc RT Callback"| PW["PipeWire / ALSA Sink"]
    PW -.->|"Socket Absent (ERR-09)"| SILENT["Silent No-Op Fallback (0 Blocked Frames)"]
```

- **Compositor Isolation:** `spheradian` never blocks the `wgpu` / Smithay render loop (`<= 16.6 ms`) waiting on audio I/O. If the bounded queue (`cap = 16`) is full or `spheradian-audio-synth` is unreachable, events are dropped silently (`ERR-09`).
- **Workspace Purity:** `crates/spheradian-core` emits pure, hardware-independent `AudioCue` structs; no PipeWire or ALSA dependencies enter `spheradian-core`, preserving `wasm32-unknown-unknown` builds and `#![forbid(unsafe_code)]`.

---

## 3. Synthesis Primitives (`SND-PRIM-*`)

All UI cues are composed from six lightweight procedural primitives inside `spheradian-audio-synth`:

| Primitive ID | Character & Xbox-Inspired Role | DSP Recipe | Duration Cap | Max Polyphony |
|---|---|---|---|---|
| `SND-PRIM-TICK` | Dry tactile micro-click (focus, MRU step, grid snap) | Exponential-decay impulse (`2–4 ms`) + band-pass sine (`950–1350 Hz`, `Q=3.2`) | `18–35 ms` | `2` (steals oldest) |
| `SND-PRIM-SWEEP` | Organic resonant spatial glide (`F2`, Mini-Globe, Overview) | Triangle + sub-sine with exponential frequency glide (`180 <-> 520 Hz`, low-pass `1.4 kHz`) | `140–240 ms` | `1` (replaces active) |
| `SND-PRIM-CHIME` | Clean harmonic arrival (Boot `Ignite -> Wake`, Galaxy arrival, Unlock) | Dual pure sines (root `330 Hz` + fifth `495 Hz`, `12 ms` soft attack, `280 ms` tail) | `260–420 ms` | `1` |
| `SND-PRIM-WARP` | Deep spatial transit (`Space Warp`, `Ctrl+1..9` galaxy jump) | Sub-bass `75 Hz` pulse + resonant low-pass pink noise sweep (`220 -> 880 Hz`) | `220–320 ms` | `1` |
| `SND-PRIM-DENY` | Low-mid policy guard (Biba block `#FF2938`, `CoreVault` X11 block) | Muted dual-pulse (`220 Hz -> 165 Hz`, `28 ms` gap, soft-clipped triangle) | `85 ms` | `1` |
| `SND-PRIM-LOCK` | Instant containment seal (`SCR-14` Lockdown) | Downward harmonic damp (`330 -> 110 Hz`, `160 ms`) followed by PipeWire UI sink mute | `180 ms` | `1` (preempts all) |

---

## 4. Interaction & System Cue Catalog (`SND-001` .. `SND-016`)

| Cue ID | Trigger / Source | Primitive | Duration | Spatial Modulation | Reduced Motion Behavior | Visual Parity |
|---|---|---|---|---|---|---|
| `SND-001` | Boot Arrival (`Ignite -> Wake`, `ADR-005`) | `SND-PRIM-CHIME` | `380 ms` | Center (`pan = 0.0`) | `220 ms` softer gain | Plymouth -> Sphere/Planisphere fade |
| `SND-002` | Mode Toggle (`INT-001` `F2` Sphere <-> Planisphere) | `SND-PRIM-SWEEP` | `200 ms` | Upward (`3D -> 2D`) / Downward (`2D -> 3D`) | `45 ms` soft tick (`SND-PRIM-TICK`) | `CMP-01` badge flip + unroll/settle |
| `SND-003` | Universal Search Open/Close (`INT-002` `Alt+Space` / `Esc`) | `SND-PRIM-TICK` | `28 ms` | Center (`pan = 0.0`) | Identical (`28 ms`) | `CMP-03` modal open/close |
| `SND-004` | MRU Cycle (`INT-003`/`004` `Alt+Tab` / `RB` / `LB`) | `SND-PRIM-TICK` | `22 ms` | Subtle stereo pan by target $\theta$ | Center (`pan = 0.0`) | MRU ribbon + focus halo jump |
| `SND-005` | Focus Window (`INT-005` click) | `SND-PRIM-TICK` | `18 ms` | Pan by window $\theta$, gain by $r$ | Center (`pan = 0.0`) | Border focus boost |
| `SND-006` | Recenter / Return Home (`INT-006` `Home` / `R`) | `SND-PRIM-SWEEP` | `180 ms` | Sweeps pan back to `0.0` | `30 ms` soft tick | Home reticle flash |
| `SND-007` | Free-Look Toggle (`INT-007` `Space` / `Tab`) | `SND-PRIM-TICK` | `24 ms` | Center (`pan = 0.0`) | Identical (`24 ms`) | Crosshair reticle toggle |
| `SND-008` | Window Grid Snap / Undo (`INT-008`, `INT-011`) | `SND-PRIM-TICK` | `20 ms` | Pan by target slot $\theta$ | Center (`pan = 0.0`) | Ghost halo / `CMP-12` toast |
| `SND-009` | Window Maximize / Minimize (`INT-013`, `INT-014`) | `SND-PRIM-SWEEP` | `150 ms` | Center / slight depth cue | `30 ms` soft tick | Window expand / minimize fade |
| `SND-010` | Window Close (`INT-015` `Alt+F4` / `Super+Q`) | `SND-PRIM-TICK` | `32 ms` | Lower-pitch (`720 Hz`) decay | Identical (`32 ms`) | `120 ms` fade out |
| `SND-011` | Mini-Globe Expand / Collapse (`INT-016` `G`) | `SND-PRIM-SWEEP` | `170 ms` | Corner-to-center pan glide | `30 ms` soft tick | `CMP-06` scale modal |
| `SND-012` | Galaxy Switch / Space Warp (`INT-018`, `INT-019`) | `SND-PRIM-WARP` | `280 ms` | Sweeps stereo pan toward target galaxy | `40 ms` flat confirmation tick | Warp FOV pulse / chart pan |
| `SND-013` | Cosmic Overview Toggle (`INT-020` `U` / `Esc`) | `SND-PRIM-SWEEP` | `220 ms` | Wide subtle stereo bloom (`±0.25`) | `40 ms` soft tick | `SCR-06` universe orbit |
| `SND-014` | Biba / `CoreVault` Policy Block (`#FF2938`, `R-1`) | `SND-PRIM-DENY` | `85 ms` | Center (`pan = 0.0`) | Identical (`85 ms`) | `#FF2938` border flash + toast |
| `SND-015` | Lockdown Engage (`L` / `Super+Shift+L`, `SCR-14`) | `SND-PRIM-LOCK` | `180 ms` | Center (`pan = 0.0`), then mutes UI sink | Identical (`180 ms`) | `#0B1020` curtain + vault wipe |
| `SND-016` | Safe-Mode / `ERR-*` Warning Banner (`SCR-15`) | `SND-PRIM-DENY` | `70 ms` | Center (`pan = 0.0`) | Identical (`70 ms`) | Amber warning strip beneath `CMP-01` |

---

## 5. Spatialization, Budgets & Accessibility

- **Bounded Stereo Panning:** In `Sphere3D`, window/galaxy azimuth relative to camera yaw $\Delta\theta \in [-\pi, \pi]$ maps to equal-power stereo pan clamped to `[-0.45, +0.45]` (never hard-L/R, preserving spatial comfort on headphones). In `Planisphere2D`, normalized screen $x \in [-1, 1]$ maps to the same `[-0.45, +0.45]` range.
- **Depth Gain Attenuation:** Window radial depth $r \in [4.0, 24.5]\text{ m}$ scales cue amplitude smoothly between `1.0` (foreground) and `0.55` (far ring) so background cues never overpower foreground focus.
- **CPU & Real-Time Thread Safety:** `spheradian-audio-synth` performs **zero** heap allocations, locks, or syscalls inside the PipeWire/ALSA process callback, staying `< 1%` CPU on `T0` / `R3` hardware.
- **`SCR-13` Settings Integration (`Accessibility & Audio`):**
  - `UI Sound Effects`: `Enabled` (default) | `Security Alerts Only` | `Muted`
  - `UI Audio Volume`: `0% .. 100%` (default `65%`, independent of media/client app volume)
  - `Spatial Stereo Panning`: `On` (default) | `Off (Mono Center)`
- **Headless Testability:** `spheradian-core` exposes `AudioCueSink` (trait) with a `RecordingAudioSink` in tests so CI verifies exact `SND-*` cue emission for `INT-*` and security transitions without requiring PipeWire.
