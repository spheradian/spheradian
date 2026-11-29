# 12 — Performance Budgets & Rendering Tiers (`ADR-009` + `ADR-014`)

- **Version:** `1.0.0`
- **Date:** `2026-11-29`
- **Responsible Agent:** `Spheradian Technical & UX Architecture Orchestrator`
- **Status:** `Proposed — Awaiting Maintainer Approval`
- **Scope:** Hardware tiers (`T0`–`T2`), GPU render levels (`L0`–`L3`), quantitative memory/frame-time/idle/boot/latency budgets, culling/LOD/DMA-BUF architecture, and CI regression gates.
- **Dependencies:** [`ADR-009`](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-009-gpu-render-levels-and-warmup.md), [`ADR-014`](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-014-hardware-targets-and-budgets.md), [07-spatial-model.md](07-spatial-model.md), [17-test-plan.md](17-test-plan.md)
- **Acceptance Criteria:**
  - [x] Every budget specifies target value, measurement method, reference hardware tier, and failure action.
  - [x] Zero-idle redraw discipline (`0` frames rendered when scene static) verified mathematically and via CI tests.
  - [x] Software 3D (`llvmpipe`/`lavapipe`) is strictly limited to CI functional testing (`ADR-014` §5.2), never user Sphere sessions.
- **Change History:**
  - `1.0.0 | 2026-11-29 | Initial Performance Budget specification.`

---

## 1. Hardware Tiers (`ADR-014` Aligned)

| Tier | Reference Hardware (`ADR-014`) | Graphics Capability | Default Presentation | Expected Render Level |
|---|---|---|---|---|
| **T0** | `R2` Old `amd64` (`>= 2 GiB` RAM, GLES2-only), `R5` Raspberry Pi 3 (`1 GiB`), QEMU no-3D VM | KMS + Pixman CPU OR GLES 2.0 | **`Planisphere2D`** (`ADR-015`) | `L0` (Planisphere Pixman / GLES2) |
| **T1** | `R1` Modest laptop (2011–2013 Intel HD 3000/4000, `4 GiB` RAM), `R3` Pi 4 (`V3D 4.2`), `R4` Pi 5 (`V3D 7.1`) | Vulkan 1.1+ / GL(ES) 3.0+ | **`Sphere3D`** (user-toggleable `F2` -> `Planisphere2D`) | `L1` (`low`) / `L2` (`medium`) |
| **T2** | Modern iGPU (RDNA/Xe) or Discrete GPU (`>= 8 GiB` RAM) | Vulkan 1.3+ | **`Sphere3D`** | `L3` (`high`) |

---

## 2. Quantitative Master Budgets

| Metric | Measurement Method | Target (`T0` Planisphere) | Target (`T1` Sphere `low/med`) | Target (`T2` Sphere `high`) | Status Tag |
|---|---|---:|---:|---:|---|
| **Cold Boot -> Interactive** | Firmware handoff to first input-ready frame (`boot-test.py`) | `<= 8.0 s` | `<= 8.0 s` | `<= 6.0 s` | `[HYPOTHESIS]` (KVM `~6.5–7 s` console measured) |
| **Compositor Session Ready** | `spheradian-session` exec to bound Wayland socket + 1st frame | `<= 1.2 s` | `<= 1.5 s` | `<= 1.0 s` | `[HYPOTHESIS]` |
| **Frame Time (20 Windows)** | P95 compositor present interval under active motion | `<= 16.6 ms` (60 Hz) | `<= 16.6 ms` (60 Hz) | `<= 8.3 ms` (120 Hz) | `[HYPOTHESIS]` |
| **Idle Redraws (Static)** | Frames presented during `60 s` with zero input / surface commits | **`0` frames** | **`0` frames** | **`0` frames** | `[FACT]` (`Wait` loop landed `07695db`) |
| **Idle CPU Usage** | Compositor CPU time over `60 s` idle (`ADR-014`) | `< 1.0%` of 1 core | `< 1.0%` of 1 core | `< 0.5%` of 1 core | `[HYPOTHESIS]` |
| **Input-to-Photon Latency** | Keyboard/mouse event to scanout frame commit | `<= 25 ms` | `<= 25 ms` | `<= 16 ms` | `[HYPOTHESIS]` |
| **Session RAM (Idle, 0 Apps)** | Compositor + shell PSS `60 s` post-boot | `<= 150 MiB` | `<= 300 MiB` | `<= 300 MiB` | `[DECISION]` (`ADR-014`) |
| **Compositor VRAM (20 Windows)** | GPU memory excluding app client private allocs | `<= 96 MiB` (SHM) | `<= 256 MiB` | `<= 384 MiB` | `[HYPOTHESIS]` |
| **3D <-> 2D Switch (`F2`)** | State switch compute + first valid presented target frame | N/A | `<= 50 ms` | `<= 33 ms` | `[DECISION]` |
| **Search Query Latency** | `UniversalSearchIndex::query` P99 @ 500 items | `<= 15 ms` | `<= 15 ms` | `<= 10 ms` | `[DECISION]` |
| **Live ISO Image Size** | Compressed `spheradianos` ISO artifact (`boot-budget.py`) | `<= 450 MiB` (`<= 500 MiB` ceiling) | `<= 450 MiB` (`<= 500 MiB` ceiling) | `<= 450 MiB` | `[FACT]` (enforced in CI) |

---

## 3. Render Levels (`ADR-009` Exact Parameters)

```mermaid
flowchart LR
    L3["L3 High (Discrete / T2)"] -->|"DeviceLost or >16.7ms"| L2["L2 Medium (iGPU / T1)"]
    L2 -->|"DeviceLost or >16.7ms"| L1["L1 Low (Old GPU / T1)"]
    L1 -->|"DeviceLost or <GLES3"| PGL["L0a Planisphere GLES2"]
    PGL -->|"No GLES2 / Fault"| PPX["L0b Planisphere Pixman CPU"]
    PPX -->|"Unrecoverable DRM Fault"| TTY["Emergency Console (SCR-16)"]
```

| Level | Render Scale | Grid / Lattice Density | Window Mesh | Code Rain | MSAA / Post | Texture Path Target |
|---|---|---|---|---|---|---|
| `L3` (`high`) | `1.0×` native | `100%` meridians + halo | `16×12` curved | Full / `Slow` (respecting Reading Cone) | `4×` MSAA + subtle warp pulse | Zero-copy `wp_linux_dmabuf` |
| `L2` (`medium`) | `1.0×` native | `75%` lattice density | `16×12` curved | `Slow` / `Off` | `2×` MSAA | `wp_linux_dmabuf` |
| `L1` (`low`) | `0.85×` DPR cap `1.5×` | Minimal horizon + active halo only | `8×6` curved | **Forced `Off`** | `1×` (no MSAA, no bloom) | `dmabuf` / bounded `wl_shm` |
| `L0` (`Planisphere`) | `1.0×` crisp flat `2D` | Static 2D reticle (`<= 18 KiB` style) | `2`-tri flat card | **Off** | Damage-tracked dirty rects only | Smithay `GlesRenderer` / `Pixman` |

---

## 4. Pipeline Optimizations (`P1-4` Directives)

1. **Zero-Copy DMA-BUF (`wp_linux_dmabuf_v1`):** Eliminate the `07695db` Pixman-to-`Vec<u8>` CPU staging copy for hardware GPU Wayland/XWayland clients, retaining SHM fallback strictly for CPU-only apps and `L0b` Pixman mode.
2. **Surface Damage Tracking:** Upload/re-composite only `wl_surface::damage_buffer` regions; skip GPU pass entirely when idle (`ControlFlow::Wait`).
3. **Frustum & Horizon Culling + Distant LOD:** Windows whose bounding sphere sits outside camera frustum or beyond `> 110°` angular cone are culled prior to vertex shading; windows with `angular_width < 4°` swap to low-res mip / colored trust-domain summary card without active pixel sampling.
4. **Warm-Up & Pipeline Cache (`ADR-009` §5.4):** Pre-compile all WGSL/GL pipelines on `/dev/dri/renderD*` behind Plymouth into `/var/lib/spheradian/pipeline-cache/` keyed strictly by PCI/driver/kernel tuple (`<= 0` boot stall if incomplete).
