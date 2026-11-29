# 17 — 7-Layer Verification & Test Plan

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Blocking multi-layer verification strategy across pure logic, compositor protocol & IPC contracts, headless visual golden frames, accessibility automation, performance/idle budgets, fault-injection chaos/QEMU boot, and security policy verification.
- **Dependencies:** [12-performance-budget.md](12-performance-budget.md), [14-error-and-recovery-design.md](14-error-and-recovery-design.md), [19-implementation-contract.md](19-implementation-contract.md)
- **Acceptance Criteria:**
  - [x] Maps every requirement tier (`00`–`15`) to an automated CI or hardware release gate.
  - [x] Enforces merge-blocking checks across both `spheradian` and `spheradianos`.
  - [x] Keeps private security exploitation tests strictly separated in `spheradian/security`.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial 7-Layer Test Plan.`

---

## 1. Seven-Layer Verification Matrix

| Layer | What Is Verified | Tooling / Harness | Frequency | Merge-Blocking? |
|---|---|---|---|---|
| **L1 — Core Unit & Property Tests** | `spheradian-core` (`Planisphere` bijection round-trip, `FocusHistory` MRU determinism, `SpatialUndoStack`, `UniversalSearchIndex`, `ADR-009` pure selector, `spheradian-security` MAC/digest rules) | `cargo test --workspace --locked` (+ property checks) | Every commit & PR | **Yes** |
| **L2 — Wayland, XWayland & IPC Contract** | `xdg_toplevel`, `xdg_popup`, UV pointer hit mapping (`intersect_ray_uv`/`intersect_flat_rect`), isolated per-domain XWayland confinement (`R-1`), `spheradian-ipc` token & quota enforcement (`R-2`), `brush` builtins (`ADR-017`) | Headless Smithay test client + mock `Xwayland` + IPC harness | Every PR (`M2+`) | **Yes** |
| **L3 — Headless Visual & Golden Snapshots** | `CMP-04` Trust Borders (all 5 domains + corner motifs), `SCR-04`/`05` HUD clarity, Lockdown blackening (`100%` `#0B1020` pixels over `Z1`), High-Contrast & `150%`/`200%` scaling | `Pixman` + `lavapipe` headless offscreen screenshot diff (`SSIM` / exact frame hash) | Every PR touching render/shell (`M2+`) | **Yes** |
| **L4 — Accessibility Verification** | Automated WCAG contrast checker on palette tokens (`>= 4.5:1`), colorblindness simulation matrix (5 borders distinguishable in grayscale), keyboard-only E2E walkthrough (`0` mouse events), `AT-SPI2` node assertions | Contrast unit tests + headless keyboard script + AT-SPI inspector (`M3+`) | Every PR touching UI (`M2+`) | **Yes** |
| **L5 — Performance, Idle & Memory Benchmarks** | `0` idle frames over `10 s` static run, `< 1%` idle CPU, `<= 16.6 ms` P95 20-window synthetic workload (`lavapipe` trend + real `R1`/`R2` release gate), `<= 150/300 MiB` PSS, `<= 15 ms` Search P99 | Criterion/custom bench + `spheradianos` `boot-budget.py` & `boot-test.py` | CI trend every PR; **Hard Release Block** on `R1`/`R2` | **Yes** |
| **L6 — Fault-Injection & QEMU Boot Suite** | GPU `DeviceLost` preservation (`WaylandServer` alive), WGSL tamper failure (`ERR-03`), malformed `>= 4097` buffers (`ERR-05`), hung window (`ERR-06`), extension crash (`ERR-08`), `spheradianos` `--fault fail/stall` + ISO size (`<= 500 MiB`) & package audit | Fault-injection Rust integration tests + `python3 -m unittest` + QEMU KVM BIOS/UEFI (`spheradianos`) | Every PR | **Yes** |
| **L7 — Static Hardening & Security Policy** | `#![forbid(unsafe_code)]`, clippy denies (`unwrap_used`, `exit`, `todo`), `cargo fmt`, `cargo audit`, `cargo deny check`, `shellcheck`, `shfmt`, `ruff`, `opengrep`, `gitleaks`, public vs. private hygiene | GitHub Actions (`ci.yml`, `codeql`, `scorecard`, `zizmor`) + **Private Security Suite in `spheradian/security`** | Every PR | **Yes** |

---

## 2. Canonical CI Verification Commands

### `spheradian/spheradian`
```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --target wasm32-unknown-unknown --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo audit && cargo deny check
```
*(Plus M6 addition: `cargo check --target aarch64-unknown-linux-gnu --locked` per `ADR-014` §5.1.)*

### `spheradian/spheradianos`
```bash
shellcheck ...
ruff check && ruff format --check
python3 -m unittest discover -s tests -v
```
*(Plus containerized `live-build`, `audit_packages.py`, `boot-budget.py`, and QEMU UEFI/BIOS boot matrix.)*

---

## 3. Private Security Regression Coordination

Detailed domain-escape tests, X11 isolation bypass probes, and extension privilege-escalation harnesses live alongside the Threat Model inside **`spheradian/security`** (`AGENTS.md` Rule 2) and must pass on every security-boundary milestone (`M3` XWayland/IPC and `M5` Kernel Isolation) before any public release claim is promoted.
