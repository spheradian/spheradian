# 16 — 4-Stage Prototype & Usability Validation Plan

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Staged validation roadmap (`Stage 1`–`Stage 4`), empirical usability scripts (`ADR-016` §5.3), hardware test harnesses, and hard Go/No-Go promotion gates before full feature rollout.
- **Dependencies:** [01-product-blueprint.md](01-product-blueprint.md), [12-performance-budget.md](12-performance-budget.md), [`ADR-016`](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-016-first-usable-build-roadmap.md)
- **Acceptance Criteria:**
  - [x] Defines quantitative Go/No-Go thresholds for spatial orientation, keyboard-only completion, and hardware budgets.
  - [x] Prevents cosmetic polish or complex isolation code from skipping early real-application usability feedback (`ADR-016`).
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 4-Stage Prototype Plan.`

---

## 1. Validation Stages & Promotion Gates

| Stage | Milestone Alignment | Scope Being Validated | Go / No-Go Promotion Gate |
|---|---|---|---|
| **Stage 1** | Post-P0 Baseline (`[FACT]` `07695db` + `e15ea9a`) | Workspace crate split (`spheradian-core`), `F2` live Planisphere toggle, MRU `Alt+Tab`, `Alt+Space` search, idle `ControlFlow::Wait`, UV clicks, `sid` ISO build. | `cargo test --workspace --locked` green; `spheradianos` CI + QEMU boot suite green; `0` idle redraws verified. |
| **Stage 2** | **M2 Early Slice** (`Dual-Mode Shell + HUD`) | `Presenter` trait separating `SpherePresenter` (`wgpu`) & `PlanispherePresenter` (`Pixman`/`GLES2`), in-compositor GPU text/HUD (`CMP-01`, `CMP-03`, `CMP-04` corner glyphs), `xdg_popup` + resize/maximize, `ADR-009` warm-up, **direct DRM/KMS boot** (no `cage` nesting). | Real `foot` + Firefox/Trivalent + file manager usable on `R1` (`T1`) and `R2` (`T0` GLES2/Pixman); Planisphere runs headless in QEMU CI. |
| **Stage 3** | **M2–M3 Integration** (`Usability Round 1 + R-1/R-2`) | **5–8 participant usability test** (`ADR-016` §5.3); isolated per-domain XWayland (`R-1`); `spheradian-ipc` + `brush` `spheradian-shell` (`R-2` / `ADR-017`); AT-SPI2 basic announcements; PipeWire/DMA-BUF. | **Disorientation rate `0%`**, `100%` keyboard-only task completion, `<= 16.6 ms` P95 @ 20 windows (`T1`), extension crash causes `0` dropped frames. |
| **Stage 4** | **M4–M6 OS & Isolation Release** | Atomic system updates (`ADR-013`), M5 kernel sandboxes + `SO_PEERCRED` (`10-security-architecture.md`), Usability Round 2, `arm64` Pi 3/4/5 images (`M6`). | All isolation escape suites fail closed; Usability Round 2 SUS score `>= 75` and equal/faster than 2D stacking baseline for context recovery. |

---

## 2. Standard Human Usability Protocol (Stage 3 & Stage 4)

Aligned directly with `ADR-016` §5.3 across three presentations (`Sphere3D`, `Planisphere2D`, and conventional 2D control desktop), testing `5–8` participants (`>= 2` non-developers):

1. **Task U1 — Multi-Domain Workspace Setup:** Open a terminal (`TrustedWork`), web browser (`UntrustedNet`), and file manager; assign to separate galaxies (`Development` & `Research`). *Measure:* completion time (`target <= 45 s`), error count (`<= 1`).
2. **Task U2 — Fast Context Switch (`Alt+Space` / `Alt+Tab`):** Switch rapidly across 5 windows spanning 2 galaxies while answering *"Which domain am I typing in right now?"* (`P4` / `P5`). *Measure:* identification accuracy **`100%`** (`colorblind simulation included`), switch latency `< 2.0 s`.
3. **Task U3 — Lost-Window & Disorientation Recovery:** Rotate camera intentionally `160°` away from active work inside Sphere3D, then recover workspace focus. *Measure:* time to re-orient (`target < 1.0 s` reading HUD, `<= 2.0 s` key action), self-reported disorientation **`0%`**.
4. **Task U4 — Keyboard-Only + Vestibular-Safe Operation:** Repeat U1–U3 with pointer unplugged (keyboard-only) AND in `Planisphere2D` + `Reduced Motion`, plus gamepad controller run (`ADR-016`). *Measure:* **`100%` task completion**.
5. **Task U5 — Safe Inter-Domain Clipboard & Error Understanding:** Copy text from `UntrustedNet` -> `TrustedWork` (`Allow`) and `DisposableRed` -> `CoreVault` (`Biba Block`), reading `CMP-11` reason aloud. *Measure:* `100%` comprehension of why transfer succeeded or was blocked.

### No-Go Remediation Rule
If Stage 3 Usability Round 1 reports `> 0%` permanent disorientation, `< 100%` keyboard completion, or slower context recovery than the flat desktop baseline, **M3 polish freezes immediately** and affected `CMP-*` / `INT-*` specs are revised in `docs/design/` before writing new UI code.
