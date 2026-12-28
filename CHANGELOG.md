# Changelog

All notable changes to this project are documented in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Spheradian is now a desktop for real Linux applications. It runs as a window on the desktop that you already use. Nothing isolates the applications yet.

### Added

- A fixed desktop with a menu bar, a taskbar, workspaces and windows, drawn with OpenGL ES through Smithay.
- Its own Wayland compositor, in Rust without `unsafe`. Applications such as `foot` and Firefox open in it, with their menus, their cursors and a shared clipboard. Only the application with the keyboard can read or change the clipboard.
- Windows move, resize, maximize and close with the mouse, and with `Alt+F10` and `Alt+F4`. A new window opens where it covers the least of the others.
- A search on `Alt+Space` finds windows, workspaces, applications and commands. One command hides all windows and empties the clipboard; it is not a screen lock.
- `Alt+Tab` switches windows, the last used one first.
- The taskbar shows the charge of the battery, on computers that have one.
- Every window has a badge that says what protects it. All of them show `NO ISOLATION` today. The compositor draws the badge, and the title that an application chooses cannot imitate one.
- The strip with the badge hides on applications that have their own title bar, such as Firefox. The menu bar then shows the badge of the window in use.
- A menu at the start of the menu bar, with the actions of the window in use, the command that hides all windows, and the settings.
- Settings, with a choice to keep that strip always on the screen.
- A Debian package for Debian 13, Ubuntu 24.04 and newer, built with `cargo deb`. It adds Spheradian to the menu of applications. CI installs it on Debian and opens the desktop.
- A tag such as `v0.1.0` on `main` publishes a release with the Debian package, the program in an archive, and their checksums.
- The project site, at <https://spheradian.github.io/>, with the development progress.
- Continuous integration with tests, tests with real applications, lints, dependency policy, code scanning and secret scanning.
- Contribution guide, code of conduct, issue forms, and pull request template.

### Changed

- The project is renamed from XSphereDE to Spheradian and now lives in the [spheradian](https://github.com/spheradian) GitHub organization.
- The license changes from MIT to Apache-2.0, which adds an explicit patent grant and states that the license does not cover the project's name. A `NOTICE` file and a trademark policy (`TRADEMARKS.md`) are added.
- The minimum supported Rust version is 1.88.

### Removed

- The spherical workspace of the prototype, with its camera, curved windows, Mini-Globe, code rain and `--mode=` options. The sphere stays only in the boot animation of SpheradianOS.
- The clipboard vault, the shader integrity check and the host audit of the prototype.

## [0.0.1]

### Added

- Spherical workspace with geodesic grid, damped camera, and free flight.
- Curved windows with spherical raycasting, dragging, and adjustable radial depth.
- Interactive, expandable Mini-Globe overview.
- Volumetric code rain shader with reading cone and per-window shield.
- Security engine: trust domains, inter-domain clipboard vault, lockdown mode, surface validation, shader integrity check, and host audit.
