# 01 — Product Blueprint

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Product identity, 4 user personas, core workflows, competitive positioning, strict ownership matrix across `spheradian` and `spheradianos`, and milestone alignment (`M1`–`M6`).
- **Dependencies:** [00-design-charter.md](00-design-charter.md), [current-state.md](../architecture/current-state.md), [`ADR-016`](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-016-first-usable-build-roadmap.md)
- **Acceptance Criteria:**
  - [x] Every persona includes concrete environment hardware tier, accessibility/security constraint, and measurable daily task target.
  - [x] Exact current vs. target division between `spheradian` and `spheradianos` leaves zero duplicate process-spawning or build ownership.
  - [x] Milestones `M1`–`M6` reconcile `ADR-014`, `ADR-015`, `ADR-016`, `ADR-017`, and `R-1..R-4`.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Product Blueprint.`

---

## 1. Product Identity & Value Proposition

**Tagline (`[FACT]` in `README.md`):** *"Spheradian — where every window has its place in space."*

Spheradian solves **context collapse** across complex multi-app work without compromising security or hardware accessibility:
1. **360° Workspace Memory (Sphere Mode):** Groups windows by project/risk ("Galaxies") around a centered observer at $(\theta, \phi, r)$, keeping 20+ open tools visually addressable rather than buried in overlapping Z-stacks.
2. **Lossless 2D Utility (Planisphere Mode, `F2`):** Instant projection onto a crisp, pixel-aligned 2D grid (`ADR-015`) for text-heavy coding, low-power laptops, accessibility needs, or GPU fallback hardware.
3. **Compartmentalized Trust Domains (`src/security.rs`):** Five explicit trust tiers with unforgeable compositor chrome and Biba-enforced clipboard transfer (`CoreVault` -> `DisposableRed`).

---

## 2. User Personas (4 Primary Profiles)

| ID | Persona | Primary Goal | Hardware & Constraints | Key Acceptance Target |
|---|---|---|---|---|
| **PER-01** | **Systems & Security Engineer** | Isolate untrusted browser tabs, builds, and production SSH keys in parallel across 15–25 windows. | Tier `T1`/`T2` laptop + 4K dock; heavily keyboard-driven; needs legacy X11 corporate tool (`R-1`). | Context-switch across any two domains in `<= 2` keystrokes (`<= 800 ms`); `0` unconsented cross-domain clipboard leaks. |
| **PER-02** | **Field Technician / Old-Hardware User** | Boot live USB reliably on a 2011–2013 laptop (`4 GiB` RAM, Intel HD 3000) or GLES2 machine (`R1`/`R2`) to inspect logs and run diagnostics. | Tier `T0`/`T1`; battery-sensitive; needs `brush` CLI automation (`ADR-017`) and instant Planisphere 2D. | Cold boot `<= 8 s`; idle session RAM `<= 150 MiB` (Planisphere); `<= 1%` idle CPU. |
| **PER-03** | **Accessibility-First & Vestibular-Sensitive Knowledge Worker** | Organize research, documents, and communications cleanly without triggering motion sickness or hiding focus from screen readers. | Any `T0`–`T2`; requires `spheradian.motion=reduced`, `150%` UI scaling, Deuteranopia-safe badges, AT-SPI2 speech, Planisphere 2D default. | `100%` task completion via keyboard-only; `0` involuntary camera flights; `>= 4.5:1` UI text contrast. |
| **PER-04** | **Power Customizer & Workflow Automator** | Script workspace layouts, custom polar docks, and status widgets without destabilizing the compositor or exposing host credentials. | Tier `T1`/`T2`; uses `brush` scripts (`spheradian-shell`) and third-party status widgets via `R-2`. | Extension crash restarts cleanly in `<= 500 ms` with `0` impact on compositor frame pacing (`<= 16.6 ms`). |

---

## 3. Core Jobs-to-be-Done & Differentiation

| Dimension | Traditional Stacking DE | Traditional Tiling WM | SphereXP (Legacy 3D) | **Spheradian Target Architecture** |
|---|---|---|---|---|
| **Spatial capacity** | Collapses past ~8 windows | Splits shrink readability beyond ~4 panes | Unbounded 3D room, easy to get lost | Bounded galaxies (`4π sr`) + lossless Planisphere 2D (`F2`) |
| **Keyboard efficiency** | `Alt+Tab` list only | Excellent (`Mod+key`) | Poor (pointer-centric) | Full parity (`Alt+Tab`, `Alt+Space`, `Ctrl+1..9`, `brush` CLI) |
| **Trust visibility** | None (client draws own chrome) | Optional borders | None | Compositor-shader borders + geometric corner motifs + Biba Vault |
| **Modest hardware** | Moderate–Heavy | Lightweight | Requires Windows/DirectX | `T0` Pixman/GLES2 Planisphere (`<= 150 MiB` idle), `T1`/`T2` `wgpu` Sphere |
| **Extensibility safety** | Shared JS/C extensions crash shell | Often in-process Lua/C | COM DLL hooks | Zero in-process plugins (`R-2`); `spheradian-ipc` capability sandbox |

---

## 4. `spheradian` vs. `spheradianos` Ownership Matrix

| Responsibility | Current State (`[FACT]`) | Target Ownership (`[DECISION]`) | Contract Interface |
|---|---|---|---|
| Scene graph, coordinates, focus MRU, search, projection | `crates/spheradian-core` (`spheradian`) | **`spheradian` (`spheradian-core`)** | Pure Rust library API (`# ![forbid(unsafe_code)]`) |
| Wayland + isolated XWayland hosting, DRM/KMS, DMA-BUF | Partial SHM in `src/wayland.rs` inside `winit`/`cage` (`spheradian`) | **`spheradian` (`spheradian-compositor`)** | Smithay DRM/KMS + nested `winit` dev backend; rootless per-domain XWayland (`R-1`) |
| 3D Sphere (`wgpu`) & 2D Planisphere (GLES2/Pixman) rendering | Partial (`main.rs` has `wgpu` 3D & simple 2D shader path) | **`spheradian` (`spheradian-render`)** | `Presenter` trait (`ADR-015`) + `ShaderIntegrity` attestation |
| Top Strip, Mini-Globe, Search UI, Permission Modals, Borders | Title-string + shader borders + `MiniGlobeHud` (`spheradian`) | **`spheradian` (`spheradian-shell`)** | GPU compositor UI overlays + `spheradian-ipc` endpoint |
| Command shell runtime & script automation | `brush` installed via hook (`spheradianos` PR `#46`) | **`spheradian` client binary driven over `spheradian-ipc`** (`ADR-017`) bundled in `spheradianos` | Typed `spheradian-ipc` Unix socket (`SO_PEERCRED` + token) |
| Kernel, Debian `sid` packages (`R-3`), GRUB, Plymouth, systemd, audio | `spheradianos` (`live-build`, `audio-synth`, `cage`) | **`spheradianos`** | CLI flags + kernel cmdline + `/var/lib/spheradian/render-state` (`ADR-009`) |
| Per-domain namespaces, `seccomp`, cgroups, network netns | Unimplemented (`UntrustedNet` tag only) | **`spheradianos` sandbox launcher** invoked via **`spheradian` capability broker** (M5) | Domain launcher spec (`10-security-architecture.md`) |

---

## 5. Milestone Alignment (`M1`–`M6`, `ADR-016` + `R-1..R-4`)

| Milestone | Scope Summary | Gate Criteria |
|---|---|---|
| **M1** · Prototype Session | Kiosk session, boot splash, audio (`src/audio-synth`), Debian `sid` base (`R-3`), pinned P0 `spheradian` (`07695db`). | Live ISO builds cleanly (`<= 500 MiB`), QEMU boot suite (`132+` tests) green. |
| **M2** · **First Usable Build** | Split `spheradian` workspace crates (`19-implementation-contract.md`); direct Smithay DRM/KMS + complete Wayland (`xdg_popup`, resize, `wl_data_device`, UV clicks); true Pixman/GLES2 Planisphere `Presenter` (`ADR-015`); GPU HUD/Search rendering; `ADR-009` render-level probe; first usability round (`ADR-016` §5.3). | Real Wayland browser + terminal + file manager usable on `R1`/`R2` hardware in both Sphere and Planisphere 2D (`0%` disorientation, `<= 16.6 ms` frame time). |
| **M3** · Usable Desktop & Extensions | Isolated per-domain XWayland (`R-1`); out-of-process `spheradian-ipc` extensions (`R-2`) + `brush` `spheradian-shell` builtins (`ADR-017`); Polar Dock (`#25`); PipeWire live preview/portals; B4 flicker-free Plymouth hand-off; Accessibility AT-SPI2 tree; Usability Round 2. | Legacy X11 app runs confined outside `CoreVault`; `brush` script reproduces entire usability suite; extension crash leaves compositor untouched. |
| **M4** · Installable & Atomic | Installer, first-boot setup (`SCR-03`), signed atomic OSTree/image updates & rollback (`ADR-013`), signed Debian `sid` repo, SBOM. | Graphical install + atomic rollback without terminal intervention on `R1`. |
| **M5** · Hardware/Kernel Domain Isolation | Real per-domain sandboxes (`bwrap`/namespaces/`seccomp`/network netns/`xwayland` confinement), `SO_PEERCRED` domain binding, live Permission Manager (`SCR-10`). | Domain-escape tests fail closed; Trust Domain badges graduate from prototype indicator to verified OS isolation boundary. |
| **M6** · `arm64` / Raspberry Pi | `aarch64` CI parity, Pi 4/5 (`wgpu` Sphere) & Pi 3 (GLES2/Pixman Planisphere) boot images (`ADR-014`). | Pi 4/5 meets `<= 16.7 ms` Sphere `low`/`medium`; Pi 3 runs Planisphere cleanly. |
