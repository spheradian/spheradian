# 10 — Public Security Architecture Contract

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Public defensive security architecture of Spheradian and SpheradianOS: Trust Domains, Unforgeable Compositor Chrome, Inter-Domain Clipboard Vault, XWayland & Extension Boundaries (`R-1`, `R-2`), Safe Coding & Build Hardening, Fail-Safe Contracts, and Audit Schema.
- **Dependencies:** [09-data-and-permissions.md](09-Data-And-Permissions), [`src/security.rs`](https://github.com/spheradian/spheradian/blob/main/src/security.rs), [`AGENTS.md`](https://github.com/spheradian/spheradian/blob/main/AGENTS.md), [`SECURITY.md`](https://github.com/spheradian/spheradian/blob/main/SECURITY.md)
- **Acceptance Criteria:**
  - [x] Accurately reflects current `07695db` implementation vs M5 OS isolation boundary without overstating current guarantees (`P5`).
  - [x] Codifies Maintainer Decisions `R-1` (`XWaylandPolicy::IsolatedPerDomain`) and `R-2` (`ExtensionPolicy::OutOfProcessIpcOnly`).
  - [x] Contains **zero** sensitive exploit paths, vulnerability findings, or internal detection heuristics (stored strictly in the private `spheradian/security` repository per `AGENTS.md`).
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Public Security Architecture specification.`

---

> [!IMPORTANT]
> **Confidentiality & Private Repository Notice (`AGENTS.md` Rule 2):** Detailed threat models, attack-surface analyses, vulnerability audits, exploit scenarios, and internal hardening notes are maintained exclusively in the private **`https://github.com/spheradian/security`** repository. This public document defines Spheradian's defensive architectural guarantees, public policy contracts, and engineering invariants.

---

## 1. Current Reality vs. Target Isolation Boundary (`[FACT]` vs. Target `M5`)

1. **What Exists Today (`07695db` `[FACT]`):**
   - Five canonical `TrustDomain` variants (`src/security.rs`) with unforgeable compositor GPU borders (`fs_window` in `shader.wgsl`), SHA-256 attestation of `src/shader.wgsl` (`EXPECTED_SHADER_SHA256`), `SecureClipboardVault` with Biba MAC logic and single-use auto-wipe, `SecurityPolicy::pragmatic_hardened()` and `maximum_hardened()`, bounded surface validation (`MAX_WINDOW_TEXTURE_DIM = 4096`, `MAX_SURFACE_BUFFER_BYTES = 64 MiB`), `#![forbid(unsafe_code)]`, `panic = "abort"`, release overflow checks, and Instant Lockdown (`L`).
   - **Honest Boundary Disclosure:** Today (`v0.0.1`), connected Wayland clients share one host user context and tag `TrustDomain::TrustedWork`. **True process/kernel isolation begins at Milestone M5.**
2. **Target Architecture (`M3`–`M5` `[DECISION]`):**
   - Per-domain Linux namespace / `seccomp` / cgroups / network-namespace isolation orchestrated by `spheradianos` sandbox launchers.
   - Compositor identifies each client socket via kernel `SO_PEERCRED` / per-domain Wayland socket endpoints so clients can never self-declare a higher `TrustDomain`.

---

## 2. Five-Domain Trust Model (Canonical Authority: `src/security.rs`)

*(Note: `README.md` will be updated in implementation phase to match the canonical five domains below instead of citing "four".)*

| Trust Domain | Canonical Badge | Border Color (`sRGB` / Hex) | Network Default | Clipboard Receive Policy | XWayland (`R-1`) | Target Use |
|---|---|---|---|---|---|---|
| `NoIsolation` | `NO ISOLATION` | `#899099` (`▽`) | Not limited | Same as `DisposableRed` | Not decided | Anything that runs outside of a container: today every application (ADR-020 §5.2) |
| `DisposableRed` | `DISP-RED // QUARANTINE` | `#FF2938` (`▲`, double-dashed) | Ephemeral isolated netns | From any domain except no outbound to `TrustedWork`/`CoreVault` | Isolated single-app rootless | Untrusted PDFs, links, disposable sessions |
| `UntrustedNet` | `UNTRUSTED // NETWORK` | `#FFAD1F` (`◆`, diagonal hash) | Exposed external internet | Cannot paste into `CoreVault` | Isolated per domain | Web browsers, chat clients |
| `IsolatedApp` | `ISOLATED // SANDBOX` | `#24C7FF` (`●`, dotted) | **Air-gapped (`false`)** | Receives from any except cannot elevate to `CoreVault` | Isolated per domain | Local office, media viewers, offline legacy tools |
| `TrustedWork` | `TRUSTED // VERIFIED` | `#2EFF85` (`■`, solid) | Restricted work net | Rejects `DisposableRed` & cannot paste into `CoreVault` | Isolated per domain | Source editors, local git/build terminals |
| `CoreVault` | `DOM0 // CORE-VAULT` | `#C252FF` (`★`, double-notched) | **Strictly air-gapped (`false`)** | Accepts **only `CoreVault -> CoreVault`** | **STRICTLY FORBIDDEN** | Password vaults, signing keys, admin policy |

---

## 3. Core Architectural Defense Layers

### 3.1 Compositor-Owned Chrome & Shader Attestation (`Z3` / `Z7`)
- `fs_window` draws borders and corner trust motifs **after** client surface texture sampling, discarding client alpha/edge writes inside frame bounds.
- `verify_shader_source_integrity()` validates SHA-256 of `src/shader.wgsl` before pipeline creation; mismatch halts 3D shader loading and degrades cleanly to safe CPU fallback / `SCR-16`.

### 3.2 Inter-Domain Clipboard Vault (`SecureClipboardVault`)
- Requires physical trusted-path hotkey (`Ctrl+Shift+C` -> `Ctrl+Shift+V`); Wayland clients cannot silently read foreign domain selections via `wl_data_device`.
- Enforces `TrustDomain::can_transfer_clipboard_to(src, dst)` (Biba integrity).
- Single-use auto-wipe clears compositor heap bytes upon successful paste or Lockdown (`L`).

### 3.3 Legacy X11 via Isolated Per-Domain XWayland (`R-1`)
- `SecurityPolicy::pragmatic_hardened()` (default) selects `XWaylandPolicy::IsolatedPerDomain`.
- Each domain needing X11 spawns a dedicated **rootless, ephemeral `Xwayland`** instance scoped exclusively to that domain's UID/namespace and Wayland sub-socket.
- **`CoreVault` strictly forbids XWayland** (`allows_xwayland_in_domain(CoreVault) == false` under *all* profiles).
- `SecurityPolicy::maximum_hardened()` disables XWayland globally (`XWaylandPolicy::Disabled`).

### 3.4 Zero In-Process Plugins; Out-of-Process IPC Extensions (`R-2` & `ADR-017`)
- `disable_shell_extensions = true` remains invariant: **no dynamic libraries (`.so`), Lua/JS runtimes, or third-party WASM modules execute inside the compositor PID.**
- `ExtensionPolicy::OutOfProcessIpcOnly` permits external widgets, themes, and `spheradian-shell` (`brush`, `ADR-017`) as separate OS processes communicating over `spheradian-ipc` authenticated via `SO_PEERCRED` and per-session capability tokens.
- A misbehaving or terminated extension affects only its own PID and bounded `CMP-18` `Z4` slot.

### 3.5 Memory Safety & Compiler Hardening (`P10`)
- `#![forbid(unsafe_code)]` across pure and compositor workspace crates (`Cargo.toml` workspace lints).
- Zero `.unwrap()`, runtime `.expect()`, `exit`, `print_stdout`, `infinite_loop`, or `todo!()` in production targets (`Cargo.toml` clippy denies).
- `overflow-checks = true` in both `dev` and `release`; `panic = "abort"`, `lto = "fat"`, stripped release binaries, committed `Cargo.lock`, `cargo audit`, and `cargo deny check`.

---

## 4. Public Audit Event Contract (`Metadata-Only`)

All security state transitions emit structured JSON lines in memory / optional local ring buffer (strictly privacy-preserving per `09-data-and-permissions.md`):
```json
{
  "ts_ms": 1796042812041,
  "seq": 1042,
  "event": "CLIPBOARD_BIBA_DENIED",
  "src_domain": "DisposableRed",
  "dst_domain": "CoreVault",
  "capability": "clipboard.vault_transfer",
  "outcome": "Deny"
}
```
- **Invariant:** Audit records contain zero window pixel data, zero clipboard bytes, zero typed key characters, and zero client file payloads.
- **Full Threat Model Location:** Maintained exclusively in the private [`spheradian/security`](https://github.com/spheradian/security) repository per `AGENTS.md` Rule 2.
