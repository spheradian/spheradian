# 09 — Data Flows, Permission Taxonomy & Privacy Architecture

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** End-to-end data flow mapping, Component × Data × Permission Matrix, the 10-capability revocable taxonomy, and strict Privacy-by-Default rules.
- **Dependencies:** [05-ui-component-library.md](05-ui-component-library.md), [10-security-architecture.md](10-security-architecture.md), [`ADR-017`](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-017-command-layer-on-brush.md)
- **Acceptance Criteria:**
  - [x] Every component in `CMP-01`..`CMP-18` declares exact read/write data boundaries and permissions.
  - [x] Every capability is atomic, time/scope bounded, live-revocable (`SCR-10`), and logged on grant/denial/revocation.
  - [x] Privacy-by-Default eliminates telemetry, content capture, and persistent query logging.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Data & Permissions Specification.`

---

## 1. System Data Flow Architecture

```mermaid
flowchart LR
    WL["Wayland / Isolated X11 Clients (R-1)"] -->|"wl_shm / DMA-BUF + xdg_toplevel"| COMP["spheradian-compositor (Smithay)"]
    COMP -->|"Validated Surface + WindowRecord"| CORE["spheradian-core (Scene, Focus, Planisphere)"]
    COMP -->|"Signed/Trusted Event"| SEC["spheradian-security (Domain, Vault, Capabilities)"]
    CORE -->|"Frame Snapshot"| REND["spheradian-render (Sphere wgpu / Planisphere Pixman+GLES2)"]
    SEC -->|"Border Color/Motif + Lockdown + Audit"| REND
    EXT["Out-of-Process Extensions & brush shell (R-2 / ADR-017)"] <-->|"Unix Socket (SO_PEERCRED + Token)"| IPC["spheradian-ipc"]
    IPC -->|"Capability Check"| SEC
    SEC -->|"Approved Command Only"| CORE
    OS["spheradianos Services (boot-watch, audio, render-state)"] <-->|"CLI / /var/lib/spheradian/render-state"| COMP
```

---

## 2. Explicit Capability Taxonomy (10 Revocable Capabilities)

Per **P5** and **R-2**, third-party apps and out-of-process extensions receive **zero** implicit privileges at launch. Capabilities are granted explicitly (`CMP-10`) and revocable live (`SCR-10`):

| Capability ID | Human Label | Default by Domain | Prompt Required? | Scope Options | Audited Events |
|---|---|---|---|---|---|
| `scene.read.summary` | Read active galaxy name, open window count, own titles | `TrustedWork`, `CoreVault` | Yes for lower domains & external IPC | Session / Always | Grant, Deny, Revoke |
| `scene.read.all_titles` | Read window titles across **multiple domains** | Built-in `CMP-03` search only | Mandatory (`Z6`) for external IPC | Session / Once | Grant, Deny, Revoke |
| `scene.arrange` | Move/focus/resize/minimize windows or switch galaxies | `TrustedWork`, `spheradian-shell` (`ADR-017`) | Yes (`Z6`) outside built-in shell | Session / Always | Grant, Deny, Revoke |
| `presentation.switch` | Toggle `Sphere3D <-> Planisphere2D` | `TrustedWork`, `spheradian-shell` | Yes (`Z6`) for third-party | Session / Always | Grant, Deny, Revoke |
| `domain.launch` | Request spawning an app inside a permitted `TrustDomain` | Built-in `CMP-02` Dock, `spheradian-shell` | Mandatory if crossing to higher domain | Once / Session | Launch, Block |
| `xwayland.domain` | Run rootless isolated X11 server in non-`CoreVault` domain (`R-1`) | Allowed in `Disposable..TrustedWork`; **Denied in `CoreVault`** | Per-app policy toggle | Persistent (Domain) | Start, Block |
| `clipboard.vault_transfer` | Arm/consume inter-domain `SecureClipboardVault` (`Ctrl+Shift+C/V`) | **Hardware hotkey only** (never scriptable by clients) | Trusted path chord only | Single-Use | Arm, Paste, BibaBlock, Wipe |
| `capture.screen_portal` | Capture single window or output via PipeWire (`xdg-desktop-portal`) | **Denied everywhere by default** | Mandatory `Z6` per target window/monitor | Once / Session (never CoreVault) | Grant, Start, Stop, Revoke |
| `ipc.status_slot` | Render clipped badge text/icon inside `CMP-18` (`Z4` corner) | Denied until registered (`R-2`) | Mandatory `Z6` on extension enable | Session / Always | Connect, QuotaTrip, Kill |
| `session.power_audit` | Trigger Lock/Power actions or inspect `SecurityAuditReport` | Built-in `CMP-01`/`15`, `TrustedWork` shell only | Mandatory `Z6` for third-party | Session | Trigger |

---

## 3. Component × Data × Permission Matrix

| Component | Consumes (Read) | Produces (Write) | Required Privilege / Boundary |
|---|---|---|---|
| `CMP-01` Top Strip | Active galaxy, pose `(yaw, pitch)`, focused title/domain, vault status | Mode toggle, Search, Lock, Home events | Compositor internal (`Z4`) |
| `CMP-02` Polar Dock | Desktop entry metadata (`.desktop`), chosen `TrustDomain` | `domain.launch` spawn request | `domain.launch` |
| `CMP-03` Search | RAM-only window titles, galaxy names, app names, shell builtins | Focus, Warp, Launch, Undo actions | Compositor internal (`Z5`, zero disk trace) |
| `CMP-04`/`05` Frame | Verified `TrustDomain`, title, focus, X11 flag | Move, Resize, Close, Min, Max | Compositor shader (`Z3`), non-spoofable |
| `CMP-06`/`07`/`09` | Window `(id, az, el, r, domain, visible)`, camera pose | Target `(az, el)`, focus, galaxy transfer | Compositor internal (`Z2`/`Z4`) |
| `CMP-10` Consent Modal | `CapabilityRequest(caller, domain, cap)` | `GrantDecision` + audit record | Compositor `Z6` exclusive grab |
| `CMP-11` Vault Banner | Source domain label, byte count, block reason | Manual wipe signal | Vault metadata only (**never displays clipboard bytes**) |
| `CMP-13` Lockdown | Auth status (`pam`/session), vault wiped status | Unlock signal | Compositor `Z7` exclusive grab |
| `CMP-18` Ext Slot (`R-2`) | Client IPC widget JSON / PTY stream (`brush`) | `spheradian-ipc` typed commands | Authenticated socket + `ipc.status_slot` / `shell.overlay` |

---

## 4. Privacy-by-Default Data Governance (`P8`)

1. **Zero Telemetry:** `spheradian` opens **no** outbound network sockets; no crash uploader runs automatically.
2. **Volatile Search & Clipboard:** Search queries (`CMP-03`), `FocusHistory`, and armed clipboard payloads live solely in process RAM and are dropped/zeroized on exit, paste, or Lockdown (`L`).
3. **Host Audit Scope (`F12`):** Kernel probes read only read-only sysctl paths (`/proc/sys/kernel/*`, `/proc/self/maps`) locally in memory — never transmitted off-device.
4. **Metadata-Only Audit Stream:** Security audit logs record `(timestamp, event_type, caller_id, src_domain, dst_domain, capability, decision)` and **explicitly forbid logging clipboard text, keystrokes, file paths from lower domains, or window pixel contents**.
5. **Diagnostic Export Scrubbing:** Exporting recovery logs (`SCR-16`) strips `$USER` names where feasible, excludes environment secrets, and requires explicit user confirmation.
