# 00 — Spheradian Visual & Architectural Design Charter

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Authoritative governance charter, non-negotiable engineering and UX principles, anti-goals (SphereXP failure prevention), plan-before-code rule, traceability rules, and master index for `docs/design/00..19`.
- **Dependencies:** [current-state.md](Current-State-Audit), [`AGENTS.md`](https://github.com/spheradian/spheradian/blob/main/AGENTS.md), [`README.md`](https://github.com/spheradian/spheradian/blob/main/README.md)
- **Acceptance Criteria:**
  - [x] Every non-negotiable principle maps cleanly to testable constraints in sibling `docs/design/*.md` documents.
  - [x] All claims explicitly distinguish **Verified Facts**, **Proposed Decisions**, and **Unvalidated Hypotheses**.
  - [x] Zero subjective adjectives appear without measurable numeric or boolean criteria.
  - [ ] Maintainer reviews and updates document status to `Approved` prior to Stage 1+ code implementation.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial CAD-grade Visual & Architectural Design Charter.`

> **Superseded in part:** this plan was written for a 3D desktop. The desktop is fixed and flat now, and the sphere exists only in the boot animation of SpheradianOS. Whatever these documents say about the sphere, the Planisphere, galaxies, the Mini-Globe or `wgpu` is history. The [decision records](https://github.com/spheradian/spheradianos/tree/main/docs/adr) are newer and win.

---

## 1. Mission & Engineering Posture

Spheradian transforms desktop window management on Linux/Wayland from a collision-prone 2D stack into a **recoverable, capability-isolated spherical and flat workspace**. This documentation suite serves as the single CAD-grade engineering blueprint across both repositories:

- **`spheradian/spheradian`** — Wayland compositor, safe Rust + `wgpu` / Smithay spatial & 2D presenters, input router, compositor chrome, search/launcher shell, IPC command endpoint, and client capability broker.
- **`spheradian/spheradianos`** — Debian `sid` (`R-3`) immutable/live OS base, bootloader, Plymouth continuity, session supervisor (`spheradian-session`), `brush`-backed `spheradian-shell` (`ADR-017`), procedural audio (`src/audio-synth`), hardware budgets (`ADR-014`), and M5 kernel isolation backends.

### 1.1 Plan-Before-Code Mandate

1. **No new feature implementation** (beyond the merged P0 baseline `07695db`) is permitted unless its screen, component, interaction, state transition, security capability, performance budget, and test criterion exist in `docs/design/00..19`.
2. **Every code PR** implementing part of this blueprint MUST reference its Decision IDs (`DD-*`) and Implementation Task IDs (`TASK-*`) from [`18-design-decisions.md`](18-Design-Decisions) and [`19-implementation-contract.md`](19-Implementation-Contract).
3. **Every design change** during execution requires updating the corresponding `docs/design/*.md` Change History before modifying implementation code.

---

## 2. Ten Non-Negotiable Principles (Quantified)

| # | Principle | Measurable Engineering Rule | Primary Spec Docs |
|---|---|---|---|
| **P1** | **The sphere is optional, never a trap** | Toggle 3D Sphere <-> 2D Planisphere (`F2`) in `<= 50 ms` (`<= 100 ms` cross-fade under Reduced Motion) preserving `100%` of open windows, focus, MRU order, and galaxy membership. Zero features exclusive to 3D. | `06`, `07`, `08`, `15` |
| **P2** | **Productivity over visual spectacle** | Any visual effect (volumetric code rain, warp bloom, globe animation) MUST be toggleable/off without losing function, yield `<= 2.5 ms/frame` impact at `medium`, and clear a frontal reading cone (`theta`, `phi` shield) around active text. | `04`, `07`, `12`, `15` |
| **P3** | **Keyboard is a first-class citizen** | `100%` of window, workspace, domain, vault, search, permission, and recovery flows complete via keyboard (`Alt+Tab`, `Alt+Space`, `F2`, arrows/WASD, `Ctrl+1..9`, `Esc`, `Home`) in `<= 2` keystrokes to focus any window. | `03`, `04`, `11` |
| **P4** | **The user can never get lost** | Every non-lockdown screen answers *"Where am I?"*, *"What is open?"*, and *"How do I return?"* continuously on-screen via visible HUD landmarks in `< 1.0 s` (`Home`/`R` centers in `<= 280 ms`; `0%` off-bounds window loss). | `02`, `05`, `06`, `07` |
| **P5** | **Security is architecture, not a label** | Five canonical `TrustDomain` boundaries (`src/security.rs`) render compositor-owned borders in `fs_window`, gate capabilities explicitly, audit metadata transitions, and document **Verified Fact vs Target Boundary** honestly until M5 kernel sandboxing ships. | `09`, `10`, `18` |
| **P6** | **Fail-safe degradation is mandatory** | Zero `unwrap()` / runtime `expect()` / `panic!()` in compositor execution paths (`Cargo.toml` lint + audit). GPU `DeviceLost`, shader mismatch, Wayland/XWayland client hang, or extension crash degrades cleanly (`high -> low -> Planisphere GLES2 -> Planisphere Pixman -> foot`) with `0` dropped windows across recoverable faults. | `08`, `10`, `14` |
| **P7** | **Linux app compatibility is required** | Native Wayland (`xdg_toplevel`, `xdg_popup`, `wl_data_device`, `wl_shm` + `wp_linux_dmabuf`) AND legacy X11 via rootless per-domain XWayland (`R-1`, forbidden in `CoreVault`) run without modifying upstream apps. BSD targets deferred (`R-4`). | `01`, `03`, `10`, `18` |
| **P8** | **Privacy by default** | `0` network telemetry sockets, `0` logging of keystrokes, window pixels, window titles to disk telemetry, or filesystem contents. Search index lives strictly in volatile compositor RAM and drops immediately on close. | `09`, `10`, `11` |
| **P9** | **Performance on modest hardware** | Meets `ADR-014` Tier `T1`/`T0` budgets: `0` frames rendered when idle (`< 1%` CPU), `<= 16.6 ms` P95 at 60 Hz (`medium`, 20 windows on iGPU), `<= 150 MiB` RAM (idle Planisphere) / `<= 300 MiB` (idle Sphere), `< 500 MiB` Live ISO. | `12`, `13`, `17` |
| **P10** | **Unsafe code is strictly bounded** | `#![forbid(unsafe_code)]` across workspace crates (`spheradian-core`, `spheradian-security`, `spheradian-render`, `spheradian-shell`, `spheradian-ipc`, `spheradian`). FFI/DRM `unsafe` only inside isolated, reviewed adapter modules if strictly unavoidable by upstream crates. | `10`, `17`, `19` |

---

## 3. Explicit Anti-Goals (SphereXP Lesson Registry)

| SphereXP Failure Mode | Spheradian Architectural Countermeasure | Verification Owner |
|---|---|---|
| **Spatial disorientation & off-screen drift** | Geodesic horizon/equator/polar rings, fixed camera pitch clamp (`[-75 deg, +75 deg]`), radial clamp (`4.0 m..24.5 m`), persistent Top Orientation Strip + Mini-Globe, `< 1 s` `Home`/`R` snap. | `07-spatial-model.md`, `16-prototype-plan.md` |
| **Mandatory 3D gimmickry slowing text/coding tasks** | Instant `F2` 2D Planisphere flat grid with sharp pixel-aligned text and `<= 2` keystroke `Alt+Space` search. | `04`, `05`, `07` |
| **Pointer-only / physics-jank desktop control** | Deterministic MRU `Alt+Tab`, bounded snap-to-grid angular cells, keyboard + controller first-class parity. | `04`, `08`, `11` |
| **No colorblind / accessible trust encoding** | 5-domain borders pair color with distinct stroke pattern (solid, dashed, double-line, dotted, notched), corner geometric glyph (`■ ▲ ◆ ● ★`), and monospace badge (`DISP-RED`..`CORE-VAULT`). | `05`, `11`, `15` |
| **Extension / plugin stability collapse** | Zero in-process plugins (`R-2`); out-of-process capability-gated IPC extensions + `brush` shell (`ADR-017`) run in separate supervised processes. | `09`, `10`, `19` |

---

## 4. Document Verification Taxonomy

Throughout `docs/design/00..19`, every baseline statement adheres to three tags:
- **`[FACT]` Verified Fact:** Directly observed in `spheradian` (`07695db`) or `spheradianos` (`e15ea9a` / `94f9533`).
- **`[DECISION]` Proposed/Approved Decision:** Architectural commitment tracked in `18-design-decisions.md` (`DD-*`, `R-1..R-4`, `ADR-*`).
- **`[HYPOTHESIS]` Unvalidated Hypothesis:** Performance or human-factors claim gated on Stage 1–4 prototypes and benchmarks in `16-prototype-plan.md` and `17-test-plan.md`.

---

## 5. Master Index of the 20 Design Documents

| # | Document | Primary Focus |
|---|---|---|
| `00` | [00-design-charter.md](00-Design-Charter) | Charter, 10 principles, SphereXP anti-goals, document taxonomy |
| `01` | [01-product-blueprint.md](01-Product-Blueprint) | Vision, 4 personas, workflows, `spheradian` vs `spheradianos` ownership, `M1`–`M6` |
| `02` | [02-information-architecture.md](02-Information-Architecture) | 8-layer Z-stack, entity taxonomy, navigation hierarchy, `< 1 s` orientation |
| `03` | [03-user-flows.md](03-User-Flows) | 13 end-to-end flows (`FLOW-01`..`FLOW-13`) with error/keyboard/recovery paths |
| `04` | [04-interaction-specification.md](04-Interaction-Specification) | 32 interactions (`INT-001`..`INT-032`), shortcuts, chords, passthrough locks |
| `05` | [05-ui-component-library.md](05-UI-Component-Library) | 18 CAD components (`CMP-01`..`CMP-18`) with states, tokens, a11y, perms |
| `06` | [06-screen-specifications.md](06-Screen-Specifications) | 16 full screens (`SCR-01`..`SCR-16`) with ASCII wireframes & responsive rules |
| `07` | [07-spatial-model.md](07-Spatial-Model) | Spherical math $(\theta, \phi, r)$, Planisphere bijection, landmarks, rain shields |
| `08` | [08-state-machine.md](08-State-Machine) | 10 `stateDiagram-v2` machines + invalid-transition & recovery guards |
| `09` | [09-data-and-permissions.md](09-Data-And-Permissions) | Data flows, Component × Permission matrix, 10 capabilities, privacy rules |
| `10` | [10-security-architecture.md](10-Security-Architecture) | Public defensive security contract (5 domains, Biba vault, `R-1`/`R-2`, audit) |
| `11` | [11-accessibility-specification.md](11-Accessibility-Specification) | WCAG AA contrast math, 100% keyboard, non-color domain encoding, AT-SPI2 |
| `12` | [12-performance-budget.md](12-Performance-Budget) | `T0`–`T2` hardware tiers (`ADR-014`), `L0`–`L3` render levels (`ADR-009`), CI gates |
| `13` | [13-responsive-and-adaptive-behavior.md](13-Responsive-And-Adaptive-Behavior) | `1024×600`–`4K`/`32:9`, HiDPI fractional scaling, multi-monitor, density |
| `14` | [14-error-and-recovery-design.md](14-Error-And-Recovery-Design) | 12 fault modes (`ERR-01`..`ERR-12`), zero-loss crash/GPU recovery, safe mode |
| `15` | [15-visual-system.md](15-Visual-System) | Brand Kit tokens (`#0B1020`, `Inter`, `JetBrains Mono`), 5 domain styles, JSON tokens |
| `16` | [16-prototype-plan.md](16-Prototype-Plan) | 4-stage validation roadmap, empirical usability tests, Go/No-Go criteria |
| `17` | [17-test-plan.md](17-Test-Plan) | 7-layer CI/QA verification matrix, chaos tests, release blockers |
| `18` | [18-design-decisions.md](18-Design-Decisions) | 20 traceable decisions (`DD-001`..`DD-020`) linked to `R-1..R-4` & `ADR-001..017` |
| `19` | [19-implementation-contract.md](19-Implementation-Contract) | Multi-crate workspace traits, dependency DAG, `TASK-001`..`TASK-024` backlog |

*(Private threat models and vulnerability audits reside exclusively in `spheradian/security` per [`AGENTS.md`](https://github.com/spheradian/spheradian/blob/main/AGENTS.md).)*
