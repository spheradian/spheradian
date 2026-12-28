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
cargo run --release --locked -- --spawn=foot
```

It opens as a window on the desktop you already use.

There is no package to download yet, but you can build one for Debian 13, Ubuntu 24.04 or newer. It adds Spheradian to your menu of applications:

```bash
cargo install cargo-deb --locked
cargo deb --locked --output spheradian.deb
sudo apt install ./spheradian.deb
```

| Action | Control |
| :--- | :--- |
| Search for a window, a workspace or an application, and open it | `Alt` + `Space` |
| Switch windows, the last used one first | `Alt` + `Tab` / `Alt` + `Shift` + `Tab` |
| Change workspace, or bring a window to the front | Click it in the taskbar |
| Move a window | Drag its title bar |
| Show the badge of an application that has its own title bar, such as Firefox | Hold `Super`, or rest the pointer at the top edge of a window that is not maximized |
| Resize a window | Drag one of its edges |
| Maximize or restore a window | `Alt` + `F10`, its button, or `Menu` |
| Close a window | `Alt` + `F4`, its button, or `Menu` |
| Change how the desktop looks | `Settings` in the menu, or search for it |
| Hide all windows and empty the clipboard | `Hide all windows` in the menu, or search for it, and for `Show all windows` to bring them back. This is not a screen lock |

If your own desktop already uses one of these shortcuts, it may keep it for itself.

---

## How it is meant to work

This is the design, and it arrives in steps from `v0.3` on. [ADR-020](https://github.com/spheradian/spheradianos/blob/main/docs/adr/ADR-020-one-container-per-application.md) explains the reasons and the costs.

- **One container per application.** A launcher starts each application in its own container, without root, under rules that the project writes and tests.
- **The badge states what is active.** An application cannot choose or change its badge. If a protection cannot be applied, the application does not open.
- **You decide what leaves.** An application gets only the file, camera or screen that you pick.
- **A desktop you already know.** Menu bar, taskbar and numbered workspaces, on modest hardware too. The sphere is only in the boot animation of SpheradianOS.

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

## The code

| Path | What it has |
| :--- | :--- |
| [`crates/spheradian-core/`](crates/spheradian-core) | Rules that do not depend on the renderer: placement, workspaces, focus, search, safe titles |
| [`src/wayland/`](src/wayland) | The Wayland server, on top of [Smithay](https://github.com/Smithay/smithay), and its tests with real clients |
| [`src/gles_desktop/`](src/gles_desktop) | The fixed desktop: windows, title bars, taskbar, search |
| [`src/`](src) | The program itself, and the painting of text and bars |
| [`docs/design/`](docs/design/00-design-charter.md) | The first design plan, in 20 documents, written for a 3D desktop. The ADRs replace what it says about the sphere |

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
- **Smithay** and **winit**, for making a project like this feasible in safe Rust.

---

## License

Distributed under the Apache License, Version 2.0. See [LICENSE](LICENSE) and [NOTICE](NOTICE).

The license does not grant rights to the Spheradian name. See [TRADEMARKS.md](TRADEMARKS.md) for how the name may be used.
