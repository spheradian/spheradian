<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/spheradian-logo-transparent.svg">
    <img src="docs/brand/spheradian-logo-light.svg" alt="Spheradian logo: a wireframe sphere with a curved window whose solid angle is drawn back to the viewer at its center" width="160">
  </picture>
</p>

# Spheradian

> **Spheradian — where every window has its place in space.**

**A spherical spatial shell for Wayland — organize context across 4π steradians.**

[![CI](https://github.com/spheradian/spheradian/actions/workflows/ci.yml/badge.svg)](https://github.com/spheradian/spheradian/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/badge/rustc-1.88%2B-orange.svg)](Cargo.toml)
[![unsafe: forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](Cargo.toml)
[![Status: prototype](https://img.shields.io/badge/status-prototype-yellow.svg)](#project-status)

**Website and browser demos:** https://spheradian.github.io/spheradian/

![Spheradian prototype: three curved windows with colored trust-domain borders inside the sphere, surrounded by volumetric code rain, with the Mini-Globe overview in the bottom-right corner](docs/screenshot.webp)

*The v0.0.1 prototype: demo windows in three trust domains, with the Mini-Globe overview in the corner.*

Spheradian is a spherical spatial shell prototype for Linux, built in safe Rust, `wgpu`, Wayland, and `winit`. Instead of forcing every window into a flat stack, it gives windows, tools, and workspaces a stable, navigable place in a spherical field of context.

Rather than treating 3D as decoration, Spheradian aims to make every window easier to find, focus, and return to — while keeping security by architecture, privacy by default, and real-hardware performance as first-class design goals.

## Why "Spheradian"?

The name combines **sphere** and **steradian** — the SI unit of solid angle, which measures how much of a spherical field of view a region occupies. A complete sphere, viewed from its center, spans 4π steradians (approximately 12.57 sr).

In Spheradian, you are conceptually at the center of your workspace. Windows are curved meshes positioned on the sphere at $(\theta, \phi, r)$, and every window carries a compositor-drawn border showing which trust domain it belongs to. Spheradian was formerly called XSphereDE and draws inspiration from the classic SphereXP desktop; see [#17](https://github.com/spheradian/spheradian/issues/17) for the naming discussion.

The sphere is not a planet's globe: it stands for the [shape of the universe](https://en.wikipedia.org/wiki/Shape_of_the_universe), finite and closed. Windows gather into clusters that behave like galaxies, each with its own center, and you travel between them.

---

## Project status

**Early prototype (v0.0.1). Not a daily driver, and not yet a security boundary.**

What exists today is a single-process renderer and interaction model: the sphere, the camera, curved windows, the Mini-Globe overview, a live 2D Planisphere mode, keyboard-first navigation, the security policy engine, and an early embedded Smithay Wayland server that can host real `xdg_toplevel` clients. A pure `spheradian-core` crate holds the scene, focus, Planisphere, and search logic.

What that means in practice:

- It runs as a window on your existing desktop (or nested under `cage`). It does not yet own the display through DRM/KMS and is not a login session. Window lifecycle support is partial (no popups or resize yet). Text and other clipboard data can be copied and pasted between clients; drag and drop icons and middle-click paste are not supported.
- The trust-domain and clipboard-vault logic is implemented and unit-tested, but every Wayland client is currently tagged `UntrustedNet`, because it shares your user session and can use the network. OS-level per-domain isolation is a later milestone. **Do not rely on it to protect anything.**
- Interfaces, shortcuts, and file layout will change without notice until `0.1.0`.

The design is specified in the [visual and architectural plan](https://spheradian.github.io/spheradian/design/) ([source](docs/design)) and the [Wiki](https://github.com/spheradian/spheradian/wiki). The OS side lives in [SpheradianOS](https://github.com/spheradian/spheradianos). The path from here to a real compositor session is laid out in the [roadmap](#roadmap), and that is exactly where contributors can have the most impact.

---

## Core ideas

- **Every window has its place in space.** A sphere gives complex work a stable, navigable layout without requiring a headset, on ordinary monitors and real-world GPUs.
- **Spatial without losing your way.** Spatial organization must improve focus, not create disorientation. Keyboard-first navigation, search, and recovery are essential, and a reliable 2D workflow remains available.
- **Secure by architecture, not by slogan.** Borrowing from the Qubes OS model, trust domains are isolated behind explicit boundaries and drawn by the compositor, never by the application.
- **Your context stays yours.** Privacy is default — no collection of window contents, commands, or files.
- **Hardened defaults, small auditable codebase.** The policy baseline follows the direction set by projects such as secureblue (no Xwayland, no automatic thumbnailers, no third-party code inside the compositor), with `unsafe` forbidden at the crate level.

---

## Features

### Spherical workspace

- Geodesic wireframe sphere with meridians, parallels, a highlighted equator, and polar rings.
- Smoothly damped camera with 360° orbital rotation and free flight inside the sphere.
- Curved windows (16×12 subdivided meshes) that match the sphere's curvature at their own radius, adjustable from 4.0 m to 24.5 m.
- Exact spherical raycasting for focus, hover, dragging across $(\theta, \phi)$, and depth adjustment.

### Universe and galaxies

- The outer wireframe sphere is the boundary of the universe; the camera can fly anywhere inside it.
- Windows are grouped into galaxies. Each galaxy has its own center and a wireframe halo, and its windows' $(\theta, \phi, r)$ are measured from that center.
- Travel between galaxies with an eased flight that turns toward the destination and briefly widens the field of view, then faces the galaxy's first window on arrival.
- Flying into another galaxy's halo by hand also makes it the current galaxy.
- Inside a galaxy, only that galaxy is drawn. The universe boundary and other galaxies appear as faint outlines only while you aim a warp, during a flight, or in deep space.
- Space warp: hold the left and right mouse buttons together and drag to turn toward another galaxy. When its halo sits at the center of the view, release either button to warp there. A short drag or `Esc` cancels, so pressing both buttons by accident never leaves the galaxy.
- Cosmic Zoom-Out (`U`): the camera pulls straight back until the whole universe is in view, then orbits it. Every galaxy shows its halo and live windows, without code rain. Windows of the same trust domain are linked across galaxies, like the edges of a graph view, so you can see at a glance where each domain lives. Hovering a galaxy dims the others and its links. Click a galaxy to dive in, click a window to dive in and focus it, or drag a window onto another galaxy to move it there.
- Start the chord while dragging a window to carry that window along. It keeps its trust domain and its placement, and stays focused on arrival.
- Keyboard focus is cleared on arrival, so traveling never silently moves focus into another trust domain.

### Mini-Globe overview

- An external 3D view of the current galaxy in the corner of the screen showing its windows at their true radial depths.
- Rotate it, adjust window depth from it, expand it to the center of the screen as an overview, or click any window or coordinate to fly the main camera there.

### Volumetric code rain

- Hundreds of 3D glyph ribbons generated procedurally in a WGSL shader; the camera can fly between the columns.
- The effect never gets in the way of work: a clear radius around the viewer, a frontal reading cone, and a per-window angular shield keep the rain from covering any window.

### Security model

These are the mechanisms implemented in [`src/security.rs`](src/security.rs) and the compositor shader today. See [project status](#project-status) for what they do and do not guarantee at this stage.

- **Trust domains.** Every window is bound to one of five domains (`CoreVault`, `TrustedWork`, `IsolatedApp`, `UntrustedNet`, `DisposableRed`), each with its own border color, stroke pattern, and corner symbol. The colored frame is rendered by the compositor's own fragment shader on top of the window surface, so window content cannot draw or alter it.
- **Inter-domain clipboard vault.** Copy and paste between windows goes through a compositor-owned vault on dedicated shortcuts, with an integrity check on the source and destination domains and a single-use wipe after paste.
- **Lockdown mode.** One key blanks every window surface and wipes the vault.
- **Surface validation.** Window buffers are bounds-checked against fixed dimension and size limits before they reach the GPU.
- **Shader integrity check.** The WGSL source is hashed with SHA-256 and compared against a pinned digest before it is compiled.
- **Host audit.** A read-only startup and on-demand (`F12`) report on relevant Linux kernel settings (`ptrace_scope`, `kptr_restrict`, `dmesg_restrict`; shown as `n/a` on other systems), injected-library environment variables, and allocator hardening.
- **Policy baseline.** `SecurityPolicy::pragmatic_hardened()` is the default policy (isolated per-domain rootless XWayland disallowed in `CoreVault`, capability-gated out-of-process IPC extensions only, no automatic thumbnailers, zero-SUID helpers), while `SecurityPolicy::maximum_hardened()` keeps XWayland completely disabled.
- **Build hardening.** `unsafe_code = "forbid"`, integer overflow checks enabled in release builds, `panic = "abort"`, fat LTO, stripped symbols, and a committed `Cargo.lock`.

---

## Platform support

Spheradian is currently targeted at **Linux** (Wayland and X11), with a WebAssembly browser demo (WebGPU with a WebGL2 fallback) for trying the prototype without building from source.

| Platform | Status |
| :--- | :--- |
| Linux (Wayland, X11) | Primary development target |
| Browser (WebGPU / WebGL2) | Live demo of the built-in prototype scenes |

---

## Building and running

### Requirements

- Linux with a GPU driver exposing Vulkan, or OpenGL / GLES as a fallback.
- Rust 1.88 or newer (`rustup` recommended).
- Standard Linux desktop runtime libraries: `libxkbcommon`, plus `libwayland-client` or `libX11`. They are loaded at run time and are already present on virtually any Linux desktop install.

### Run

```bash
git clone https://github.com/spheradian/spheradian.git
cd spheradian
cargo run --release --locked
```

Optional startup flags include `--mode=planisphere` (or `--mode=sphere`), `--reduced-motion`, and `--spawn=foot` (for example, `cargo run --release --locked -- --mode=planisphere --reduced-motion`).

To see the security audit and policy messages, raise the log level:

```bash
RUST_LOG=info cargo run --release --locked
```

### Browser demo

The same code also builds for the browser, where it runs on WebGPU with a WebGL2 fallback. A prebuilt copy is live at **[spheradian.github.io/spheradian/demo](https://spheradian.github.io/spheradian/demo/)**. To rebuild it into `docs/demo/pkg/`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version 0.2.130   # must match wasm-bindgen in Cargo.lock
./scripts/build-web.sh
python3 -m http.server -d docs 8000                          # then open http://localhost:8000/demo/
```

In the browser the host security audit reports `n/a`, since a page cannot read kernel settings, and `Esc` does not quit.

### Test

```bash
cargo test --workspace --locked
```

---

## Controls

| Action | Control |
| :--- | :--- |
| Toggle 3D sphere / 2D Planisphere | `F2` |
| Cycle windows (most recent first) | `Alt` + `Tab` / `Alt` + `Shift` + `Tab` |
| Universal search (windows, galaxies, commands) | `Alt` + `Space` |
| Rotate the view | Drag with the right or middle mouse button, or the left button on the background |
| Toggle continuous free-look | `Space` or `Tab` |
| Fly through the sphere | Mouse wheel on empty space, or `W` `A` `S` `D` (`Q` / `E` for down / up, `Shift` to boost) |
| Move a window across the sphere | Drag it with the left mouse button |
| Change a window's depth | Hover the window (main view or Mini-Globe) and scroll |
| Open an application's context menu, scroll it | Right click, wheel or touchpad on its window (Planisphere) |
| Move or resize a window (Planisphere) | Drag its top border or title bar, or one of the other borders |
| Close the focused application | `Alt` + `F4` |
| Maximize or restore the focused application (Planisphere) | `Alt` + `F10`, or its own button |
| Rotate the Mini-Globe | Drag it, or scroll over its empty space |
| Jump to a point or window | Left click inside the Mini-Globe |
| Expand or collapse the Mini-Globe | Right or middle click on it, or `G` |
| Copy focused window into the clipboard vault (in a Wayland client, the chord goes to the client) | `Ctrl` + `Shift` + `C` |
| Paste from the clipboard vault | `Ctrl` + `Shift` + `V` |
| Toggle lockdown mode | `L` |
| Run the host security audit | `F12` |
| Travel to the previous or next galaxy | `Ctrl` + `PageUp` / `PageDown` |
| Travel to galaxy 1 to 9 | `Ctrl` + `1` … `9` |
| Space warp to the galaxy in view | Hold left + right buttons, drag until it locks, release |
| Carry a window through a warp | Drag the window, then press the right button too |
| Cosmic Zoom-Out: see the whole universe | `U` (again, or `Esc`, to dive back) |
| In the overview: orbit, zoom | Drag, scroll |
| In the overview: dive into a galaxy or window | Click it |
| In the overview: move a window to another galaxy | Drag it onto that galaxy |
| Recenter in the current galaxy | `R` or `Home` |
| Toggle code rain speed | `M` |
| Toggle fullscreen | `F11` or `F` |
| Leave the overview, cancel a warp, collapse the Mini-Globe, or exit | `Esc` |

---

## Architecture

```text
spheradian/
├── Cargo.toml          # Workspace manifest and hardened build profiles
├── Cargo.lock          # Pinned dependency graph
├── crates/
│   └── spheradian-core/
│       └── src/
│           ├── domain.rs       # Trust domains and window metadata
│           ├── focus.rs        # Focus tracking and navigation state
│           ├── galaxy.rs       # Galaxy clusters, universe and galaxy radii, demo universe
│           ├── planisphere.rs  # 2D planisphere projection and layout
│           └── search.rs       # Window and workspace search
├── docs/               # Project page, brand assets, design plan (docs/design/), wiki bundle (docs/wiki/), and browser demo (docs/demo/)
├── scripts/
│   ├── build-web.sh        # Builds the WebAssembly demo into docs/demo/pkg/
│   ├── build-design-html.py# Renders docs/design/00..19 into standalone HTML
│   ├── build-wiki.py       # Generates docs/wiki/ pages from architecture & design docs
│   └── sync-wiki.sh        # Publishes docs/wiki/ to the GitHub Wiki remote
└── src/
    ├── main.rs         # wgpu / winit setup, event loop, render pipelines, lockdown mode
    ├── camera.rs       # SphereCamera: damped spatial camera and NDC raycasting
    ├── galaxy.rs       # Re-exports spheradian_core::galaxy
    ├── warp.rs         # WarpGesture: left + right mouse chord and galaxy aiming
    ├── overview.rs     # CosmicOverview: universe orbit, galaxy picking, trust links
    ├── window3d.rs     # SphericalWindow: curved meshes, spherical raycasting, WindowSurfaceProvider
    ├── minimap.rs      # MiniGlobeHud: interactive, expandable overview globe
    ├── sphere_env.rs   # Geodesic grid and code rain volume generation
    ├── security.rs     # TrustDomain, SecureClipboardVault, SecurityPolicy, audit, SHA-256
    ├── wayland.rs      # Smithay Wayland surface integration (early work)
    └── shader.wgsl     # Grid, glyph, window, and trust-border shaders
```

The key extension point is the `WindowSurfaceProvider` trait in [`src/window3d.rs`](src/window3d.rs). Anything that can produce a title, a trust domain, dimensions, and an RGBA buffer can become a window on the sphere. The demo surfaces implement it today; real window sources are the next step.

---

## Roadmap

Planned work is tracked on the **[Spheradian Roadmap project board](https://github.com/orgs/spheradian/projects/1)**, grouped by phase, and in issues with the [`roadmap`](https://github.com/spheradian/spheradian/issues?q=is%3Aissue+is%3Aopen+label%3Aroadmap) label. The list below is a summary; the board is the source of truth for status.

Done:

- [x] Spherical workspace with 360° navigation and free flight
- [x] Curved windows with spherical raycasting, dragging, and radial depth
- [x] Interactive Mini-Globe overview with true-depth window rendering
- [x] Trust domains, clipboard vault, lockdown mode, and host audit
- [x] Volumetric code rain with reading cone and per-window shield
- [x] Galaxies of windows across a closed universe, with keyboard and space warp travel between them
- [x] Cosmic Zoom-Out overview of the universe with trust-domain links between galaxies
- [x] Live 2D Planisphere mode (`F2`), deterministic MRU `Alt+Tab`, and Universal Search (`Alt+Space`)
- [x] Pure `spheradian-core` crate, event-driven idle redraw (`ControlFlow::Wait`), and UV pointer routing
- [x] Early embedded Smithay Wayland server (`xdg_toplevel` + `wl_shm`) preserved across GPU device loss
- [x] CAD-grade Visual & Architectural Plan ([`docs/design/`](docs/design/00-design-charter.md) and [HTML viewer](https://spheradian.github.io/spheradian/design/))

Next:

- [ ] Live window capture through PipeWire, as the first real `WindowSurfaceProvider` ([#21](https://github.com/spheradian/spheradian/issues/21))
- [ ] Direct DRM/KMS Smithay compositor session, full window lifecycle (`xdg_popup`, resize, clipboard), and zero-copy DMA-BUF textures ([#22](https://github.com/spheradian/spheradian/issues/22))
- [ ] Per-domain process isolation, so trust domains map to real sandboxes ([#24](https://github.com/spheradian/spheradian/issues/24))
- [ ] Input routing to client surfaces through a trusted input path ([#23](https://github.com/spheradian/spheradian/issues/23))
- [ ] Polar docks and launchers on the upper and lower rings ([#25](https://github.com/spheradian/spheradian/issues/25))
- [ ] Spatial file manager, currently a concept prototype in [Spheradian Files](https://github.com/spheradian/files)
- [ ] Linux distribution packaging ([#29](https://github.com/spheradian/spheradian/issues/29))

---

## Ecosystem

- **[SpheradianOS](https://github.com/spheradian/spheradianos)**: Debian `sid`-based Linux distribution layer, boot splash (`Plymouth`), session supervisor (`spheradian-session`), procedural boot audio, and hardware budgets for running Spheradian on PCs and Raspberry Pi-class boards.
- **[Spheradian Files](https://github.com/spheradian/files)**: the file manager concept for Spheradian. Folders appear as a city whose structures show size and density, and a 3D sector map draws your route between folders and any pending copy or cut action. [Try the live demo](https://spheradian.github.io/files/) in your browser.

---

## Contributing

Spheradian is an early, open prototype, and the codebase is small enough that a first patch can land in an afternoon. We welcome contributions in:

- Rust and `wgpu` rendering, Wayland integration, security and sandboxing, UX research and usability testing, accessibility, documentation, and Linux packaging.
- **Test on your Linux system.** Non-Mesa drivers, multi-monitor, and HiDPI reports are all valuable.
- **Pick a roadmap item** from the [project board](https://github.com/orgs/spheradian/projects/1). PipeWire capture and the Smithay session are the two that unlock everything else; [`good first issue`](https://github.com/spheradian/spheradian/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22) items are smaller entry points.
- **Review the security model.** Design feedback from people who work on compositors, sandboxing, or hardened distributions is especially wanted. Use private reporting for anything sensitive.

Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request, and note the [Code of Conduct](CODE_OF_CONDUCT.md).

---

## Security

Please do not open public issues for security vulnerabilities. See [SECURITY.md](SECURITY.md) for private reporting.

---

## Acknowledgements

Spheradian is an independent project. It is inspired by, and not affiliated with or endorsed by, any of the following:

- **SphereXP**, the original spherical desktop, for the core idea.
- **Qubes OS**, for trust domains and compositor-owned window decorations.
- **secureblue** and **GrapheneOS**, for the hardened-by-default policy direction.
- **wgpu**, **winit**, and **Smithay**, for making a project like this feasible in safe Rust.

---

## License

Distributed under the Apache License, Version 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

The license does not grant rights to the Spheradian name. See [TRADEMARKS.md](TRADEMARKS.md) for how the name may be used.
