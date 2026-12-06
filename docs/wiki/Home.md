# Spheradian Architecture & Design Wiki

> **Spheradian — where every window has its place in space.**  
> Authoritative Visual, UX, Spatial, Security, Performance, and Implementation Blueprint for **`spheradian/spheradian`**.

- **Cross-Repository Companion Wiki:** [`spheradian/spheradianos` Wiki](https://github.com/spheradian/spheradianos/wiki) *(Debian OS base, boot experience, hardware budgets, `brush` shell)*
- **Interactive HTML Viewer:** [`docs/design/index.html`](https://github.com/spheradian/spheradian/blob/main/docs/design/index.html)
- **Private Security Policy:** See [`SECURITY.md`](https://github.com/spheradian/spheradian/blob/main/SECURITY.md) — detailed threat models and vulnerability audits are maintained exclusively in the private `spheradian/security` repository.

---

## System Overview

```mermaid
flowchart LR
    OS["SpheradianOS (Debian sid, Boot, Plymouth, session, brush ADR-017)"] -->|"CLI + cmdline + render-state"| COMP["spheradian-compositor (Smithay DRM/KMS + winit + Isolated XWayland R-1)"]
    COMP --> CORE["spheradian-core (Universe, Galaxies, Planisphere 2D, Focus MRU, Search)"]
    COMP --> SEC["spheradian-security (5 TrustDomains, Biba Vault, CapabilityBroker, SHA-256)"]
    CORE --> REND["spheradian-render (Sphere3D wgpu + Planisphere2D Pixman/GLES2)"]
    SEC --> REND
    EXT["Out-of-Process Extensions (R-2 / brush)"] <-->|"spheradian-ipc (SO_PEERCRED)"| SEC
```

---

## Wiki Map

### Phase 0 — Audited Baseline
| Page | Scope |
|---|---|
| [[Current-State-Audit]] | Verified post-P0 baseline (`main` @ `07695db`, `crates/spheradian-core`, `spheradianos` `e15ea9a`), responsibilities, gaps, and `R-1..R-4`. |

### Foundation & Product Strategy
| Page | Scope |
|---|---|
| [[00-Design-Charter]] | 10 quantified engineering principles, SphereXP anti-goals, Plan-Before-Code mandate. |
| [[01-Product-Blueprint]] | 4 user personas, competitive positioning, `spheradian` vs `spheradianos` boundary, `M1..M6` roadmap. |
| [[02-Information-Architecture]] | 8-layer compositor Z-stack (`Z0..Z7`), entity taxonomy, `< 1 s` orientation model. |

### UX, UI & Spatial Model
| Page | Scope |
|---|---|
| [[03-User-Flows]] | 13 end-to-end flows (`FLOW-01..13`), keyboard parity, XWayland (`R-1`), IPC extensions (`R-2`). |
| [[04-Interaction-Specification]] | 32 interaction specs (`INT-001..032`) and focused-client key passthrough matrix. |
| [[05-UI-Component-Library]] | 18 compositor/shell components (`CMP-01..18`) with tokens, states, permissions, and AT-SPI2. |
| [[06-Screen-Specifications]] | 16 full screen wireframes (`SCR-01..16`) across boot, 3D Sphere, 2D Planisphere, overview, lock, and recovery. |
| [[07-Spatial-Model]] | Spherical $(\theta, \phi, r)$ math, frontal 12-slot snap grid, code rain shields, and 3D↔2D bijection. |

### Behavior, Security, Accessibility & Quality
| Page | Scope |
|---|---|
| [[08-State-Machine]] | 10 formal `stateDiagram-v2` state machines with recovery edges and guards. |
| [[09-Data-And-Permissions]] | Data flow diagram, Component × Permission matrix, 10 revocable capabilities, Privacy-by-Default. |
| [[10-Security-Architecture]] | Public defensive contract (5 canonical `TrustDomain`s, Biba vault, `R-1`, `R-2`, audit schema). |
| [[11-Accessibility-Specification]] | WCAG AA contrast math, 4-channel non-color domain motifs (`▲ ◆ ● ■ ★`), Reduced Motion, scaling. |
| [[12-Performance-Budget]] | `T0..T2` hardware tiers (`ADR-014`), `L0..L3` render levels (`ADR-009`), DMA-BUF, idle redraw discipline. |
| [[13-Responsive-And-Adaptive-Behavior]] | Viewport breakpoints (`1024x600..4K`), HiDPI fractional scale, multi-monitor satellite 2D, density scaling. |
| [[14-Error-And-Recovery-Design]] | 12 fault modes (`ERR-01..12`), GPU `DeviceLost` preservation, atomic state, `SCR-16` recovery. |
| [[15-Visual-System]] | Authoritative Brand Kit tokens (`#0B1020`, `Inter`, `JetBrains Mono`), Light/HC themes, JSON tokens. |
| [[20-Sound-Design]] | Procedural console-grade UI audio (`SND-001..016`), DSP primitives, spatialization, and `spheradian-audio-synth` IPC. |

### Validation, Decisions & Delivery
| Page | Scope |
|---|---|
| [[16-Prototype-Plan]] | 4-stage validation roadmap and empirical usability protocol (`ADR-016` §5.3). |
| [[17-Test-Plan]] | 7-layer merge-blocking CI and release verification strategy. |
| [[18-Design-Decisions]] | 20 traceable design decisions (`DD-001..020`) linked to `R-1..R-4` and `ADR-001..017`. |
| [[19-Implementation-Contract]] | Target 7-crate workspace DAG, frozen Rust traits, and ordered `TASK-001..024` backlog. |
