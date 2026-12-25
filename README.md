<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/spheradian-logo-transparent.svg">
    <img src="docs/brand/spheradian-logo-light.svg" alt="Spheradian logo: a wireframe sphere with a curved window whose solid angle is drawn back to the viewer at its center" width="160">
  </picture>
</p>

# Spheradian

**The Linux desktop that shows what you can trust.**

[![CI](https://github.com/spheradian/spheradian/actions/workflows/ci.yml/badge.svg)](https://github.com/spheradian/spheradian/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)
[![MSRV](https://img.shields.io/badge/rustc-1.88%2B-orange.svg)](Cargo.toml)
[![unsafe: forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)](Cargo.toml)
[![Status: prototype](https://img.shields.io/badge/status-prototype-yellow.svg)](#project-status)

**[Website](https://spheradian.github.io/)** · **[Development progress](https://spheradian.github.io/progress/)**

Spheradian is a desktop for Linux workstations, in development and written in safe Rust, with its own Wayland compositor. Every window carries a badge drawn by the desktop, never by the application. The goal is one container per application, and a badge that says what really protects it. **Nothing is isolated yet.**

![The Spheradian desktop with Firefox and a terminal open. The terminal has a grey badge that reads NO ISOLATION. A menu bar with the settings is at the top and a taskbar at the bottom.](docs/desktop.webp)

*Real capture, on a virtual screen: Firefox and the foot terminal. Today every application gets the same badge. Firefox has a title bar of its own, so its badge is in the menu bar while you use it.*

---

## Project status

**Early prototype. Not for daily use, and not a security boundary.** There is no release yet, so it has to be compiled.

| Works today | Does not work yet |
| :--- | :--- |
| Real applications: foot, Firefox and a GTK application are tested in CI | Isolation of applications |
| Windows that overlap, move, resize, maximize and close | Its own session at the login screen: it runs as a window on your existing desktop |
| Menu bar with the clock, taskbar, workspaces | Packages to install ([#29](https://github.com/spheradian/spheradian/issues/29)) |
| Search for windows, workspaces and installed applications | X11 applications and screen capture |
| Copy and paste of text, application menus, scrolling | Middle-click paste, and icons while dragging from one application to another |

- **The badges protect nothing today.** Every application shows `NO ISOLATION`, runs as your user, and can reach your files and the network.
- **It was only tested with software rendering**, on a virtual screen. Reports from real graphics cards are welcome.
- **The fixed desktop is still behind an option**, `--mode=2d`. Without it, the older [experimental sphere](#the-experimental-sphere) opens.
- Interfaces, shortcuts and files can change without notice until `v0.1.0`.

---

## Try it

You need Linux, a graphics driver with OpenGL ES, and Rust 1.88 or newer. On Debian or Ubuntu, install the libraries and the terminal that the example opens:

```bash
sudo apt install build-essential pkg-config libpixman-1-dev libxkbcommon-dev foot
```

Then:

```bash
git clone https://github.com/spheradian/spheradian.git
cd spheradian
cargo run --release --locked -- --mode=2d --spawn=foot
```

It opens as a window on the desktop you already use.

| Action | Control |
| :--- | :--- |
| Search for a window, a workspace or an application, and open it | `Alt` + `Space` |
| Switch windows, the last used one first | `Alt` + `Tab` / `Alt` + `Shift` + `Tab` |
| Change workspace, or bring a window to the front | Click it in the taskbar |
| Move a window | Drag its title bar |
| Show the badge of an application that has its own title bar, such as Firefox | Hold `Super`, or rest the pointer at the top edge of a window that is not maximized |
| Resize a window | Drag one of its edges |
| Maximize or restore a window | `Alt` + `F10`, or its button |
| Close a window | `Alt` + `F4`, or its button |
| Change how the desktop looks | `Settings` in the menu bar, or search for it |
| Hide all windows and empty the clipboard | Search for `Hide all windows`, and for `Show all windows` to bring them back. This is not a screen lock |

If your own desktop already uses one of these shortcuts, it may keep it for itself.

---

## How it is meant to work

This is the design, and it arrives in steps from `v0.3` on. [ADR-020](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-020-one-container-per-application.md) explains the reasons and the costs.

- **One container per application.** A launcher starts each application in its own container, without root, under rules that the project writes and tests.
- **The badge states what is active.** An application cannot choose or change its badge. If a protection cannot be applied, the application does not open.
- **You decide what leaves.** An application gets only the file, camera or screen that you pick.
- **A desktop you already know.** Menu bar, taskbar and numbered workspaces, on modest hardware too. The sphere remains in the short transitions between places ([ADR-019](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-019-fixed-desktop-spherical-transitions.md)).

Containers share the kernel of the system. That is weaker than the virtual machines of Qubes OS, and lighter on older computers.

---

## Roadmap

A release comes out only when it passes its exit gate. The [progress page](https://spheradian.github.io/progress/) shows the state of each item, and [ADR-016](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-016-first-usable-build-roadmap.md) the gates.

| Release | What it brings |
| :--- | :--- |
| `v0.1` | Real applications in a window, on the fixed desktop ([#95](https://github.com/spheradian/spheradian/issues/95)), with a `.deb` package |
| `v0.2` | A session for daily use, chosen at the login screen ([#22](https://github.com/spheradian/spheradian/issues/22)) |
| `v0.3` | One container per application, with the first three levels of protection ([#24](https://github.com/spheradian/spheradian/issues/24)) |
| `v0.4` | [SpheradianOS](https://github.com/spheradian/spheradianos) from a USB stick, without installing |
| `v0.5` | SpheradianOS installed, with signed updates |

Tasks are in the [open issues](https://github.com/spheradian/spheradian/issues) and on the [project board](https://github.com/orgs/spheradian/projects/1).

---

## The experimental sphere

Spheradian began as a 3D desktop, where windows float inside a sphere. That mode is still in the code as an experiment, and it is what opens without `--mode=2d`:

```bash
cargo run --release --locked
```

It takes `--mode=planisphere` to start in its flat view, `--reduced-motion`, and `--spawn=foot` to open an application. It also has a demo of a clipboard vault between trust domains, a key that blanks all windows, and a read-only report on the security settings of the system.

<details>
<summary>Controls of the sphere</summary>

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

</details>

It also builds for the browser, with WebGPU or WebGL2. That build is not published. To make it in `web/demo/pkg/`:

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --locked --version 0.2.130   # must match wasm-bindgen in Cargo.lock
./scripts/build-web.sh
python3 -m http.server 8000                                  # then open http://localhost:8000/web/demo/
```

---

## The code

| Path | What it has |
| :--- | :--- |
| [`crates/spheradian-core/`](crates/spheradian-core) | Rules that do not depend on the renderer: placement, focus, search, trust domains, safe titles |
| [`src/wayland/`](src/wayland) | The Wayland server, on top of [Smithay](https://github.com/Smithay/smithay), and its tests with real clients |
| [`src/gles_desktop/`](src/gles_desktop) | The fixed desktop: windows, title bars, taskbar, search |
| [`src/main.rs`](src/main.rs) and the other files of `src/` | The experimental sphere, drawn with `wgpu`, and parts that both desktops use |
| [`docs/design/`](docs/design/00-design-charter.md) | The design plan, in 20 documents. Where it differs from the ADRs, the ADRs are newer |
| [`web/demo/`](web/demo) | The page of the browser demo |

Run the tests with:

```bash
cargo test --workspace --locked
```

The project forbids `unsafe` code of its own. Large decisions are written down in the [decision records](https://github.com/spheradian/spheradianos/tree/main/docs/adr), which live in the SpheradianOS repository.

---

## Related projects

- **[SpheradianOS](https://github.com/spheradian/spheradianos)**: the Linux system that will start in this desktop.
- **[Spheradian Files](https://github.com/spheradian/files)**: a concept for a file manager.

---

## Contributing

Small fixes can go straight to a pull request. The most useful help right now:

- **Run it on your computer** and report what happens, above all with a real graphics card, a HiDPI screen or a driver other than Mesa.
- **Pick an issue**, starting with a [`good first issue`](https://github.com/spheradian/spheradian/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22).
- **Review the design**, if you work on compositors, sandboxes or hardened distributions.

Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md) first.

## Security

Please do not open public issues for vulnerabilities. [SECURITY.md](SECURITY.md) explains how to report them privately.

## The name

*Spheradian* joins *sphere* with *radian*, after the steradian, the unit of solid angle. The project was called XSphereDE before.

## Acknowledgements

Spheradian is an independent project. It is inspired by, and not affiliated with or endorsed by, any of the following:

- **SphereXP**, the original spherical desktop, for the idea that started the project.
- **Qubes OS**, for trust domains and window borders that applications cannot draw.
- **secureblue** and **GrapheneOS**, for the hardened-by-default policy direction.
- **wgpu**, **winit**, and **Smithay**, for making a project like this feasible in safe Rust.

---

## License

Distributed under the Apache License, Version 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

The license does not grant rights to the Spheradian name. See [TRADEMARKS.md](TRADEMARKS.md) for how the name may be used.
