# Changelog

All notable changes to this project are documented in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- A Debian package for Debian 13, Ubuntu 24.04 and newer, built with `cargo deb`. It adds Spheradian to the menu of applications. CI installs it on Debian and opens the desktop.
- A tag such as `v0.1.0` publishes a release with the Debian package, the program in an archive, and their checksums.
- `--mode=2d` opens the fixed 2D desktop, drawn with Smithay's OpenGL ES renderer: a menu bar, a taskbar, and a search that finds windows, workspaces and applications and can hide all windows. The flat view of the sphere stays in `--mode=planisphere`.
- The project site moved to <https://spheradian.github.io/>, with the development progress. The old addresses lead there.
- Embedded Smithay (`0.7`) Wayland compositor server (`src/wayland.rs`) in `#![forbid(unsafe_code)]` Rust: binds `wayland-1+`, handles `wl_compositor`, `wl_shm` (via `PixmanRenderer`), `xdg_toplevel` surfaces mapped onto 3D `SphericalWindow` meshes, `wl_seat` keyboard/pointer forwarding, `Ctrl+Alt+T` terminal launch, and `SPHERADIAN_AUTO_SPAWN=1` startup. Still runs inside the `winit` backend; direct DRM/KMS (`seatd`/`libinput`) and zero-copy `DMA-BUF` texture import remain under `#22`.
- Clipboard for Wayland clients (`wl_data_device_manager`): applications can copy and paste between each other, and `foot` starts. Only the client with keyboard focus can read or set the clipboard, and lockdown clears it.
- Subsurfaces of Wayland clients are drawn as part of their window, and never outside it.
- The cursor changes to the one a Wayland client asks for while it is over that client's window. Images larger than 64 × 64 pixels are refused.
- The trust border no longer hides the edge of a window's content, and its glow no longer tints it. The pointer reaches a client only inside the border.
- `Alt+F4` closes the focused Wayland window, and `Alt+F10` or its own button maximizes it in the planisphere. There, applications draw themselves in the size their window has on the screen, so text is no longer scaled.
- The shadow that Wayland clients draw around their windows is left out, so their content reaches the trust border. Title bars that they draw in a surface of their own, as `foot` does, are shown.
- In the planisphere, windows keep their own place and size and may overlap, instead of following a grid. A new window opens where it covers the least of the others, and the focused one is in front.
- In the planisphere, windows move by their top border and resize by the other ones. A Wayland client can start the same from its own title bar, but only while it is being pressed.
- In the planisphere, the right and middle buttons and the scroll wheel or touchpad act on the Wayland window below the cursor. The sphere keeps them for the camera.
- The titles that Wayland clients choose cannot imitate a trust badge: square brackets, double slashes, invisible characters and changes of text direction are replaced or left out, and a title has at most 80 characters.
- In the planisphere, the trust border has the same thickness on every window: 4 pixels, and 24 pixels at the top, where the domain badge and the title will go. Before, it grew with the window.
- In the planisphere, every window has a strip at the top with the badge of its trust domain and its title. The compositor draws it with its own font, so an application cannot change or cover the badge.
- The planisphere has a menu bar at the top, with the current workspace and the local time. Windows open, move and maximize below it.
- The planisphere has a taskbar at the bottom, with the workspaces and the open windows of the current one. A click goes to a workspace or focuses a window. The symbol of the trust domain comes before each title.
- Application menus and submenus (`xdg_popup`). A menu stays inside its window, takes the keyboard only while that window has focus, and closes when the focus moves elsewhere.
- Galaxies: windows are grouped into clusters, each with its own center and wireframe halo, inside a larger universe bounded by the outer sphere. The demo universe has four galaxies.
- Intergalactic travel with `Ctrl` + `PageUp` / `PageDown` or `Ctrl` + `1` … `9`, using an eased camera flight. Keyboard focus is cleared on arrival.
- Cosmic Zoom-Out (`U`): an overview of the whole universe. The camera pulls back and orbits all galaxies, showing their windows and linking windows of the same trust domain across galaxies. Hovering a galaxy spotlights it and its links. Clicking a galaxy dives into it, clicking a window dives in and focuses it, and dragging a window onto another galaxy moves it there.
- Inside a galaxy, other galaxies and the universe boundary are hidden. They appear as faint outlines while aiming a warp, during a flight, or in deep space, and windows that are not drawn cannot be hovered or clicked.
- Space warp: hold the left and right mouse buttons and drag to aim at another galaxy's halo, then release to travel there. The chord must be dragged before it can fire, and `Esc` or losing window focus cancels it. Starting the chord while dragging a window carries that window to the destination galaxy.
- Browser build of the demo: the prototype compiles to WebAssembly (WebGPU with a WebGL2 fallback) with its page in `web/demo/`. It is an experiment, and it is not published. Build it with `scripts/build-web.sh`.
- Automated code and security review tooling: CodeQL analysis (`rust` and `actions`), `cargo-deny` policy checks, `zizmor` workflow auditing, pull request dependency review, OpenSSF Scorecard, stricter Clippy lints, static WGSL validation in unit tests, `CODEOWNERS`, and CodeRabbit configuration.
- Continuous integration: formatting, lints, tests, minimum supported Rust version check, and dependency advisory audit.
- Contribution guide, code of conduct, issue forms, and pull request template.
- `Cargo.lock` is now tracked for reproducible builds.
- Screenshot of the prototype in the README.
- Public roadmap project board and `roadmap` issues, linked from the README.

### Changed

- The browser demo shows the current state of the desktop, and `scripts/build-web.sh` no longer writes the paths of the computer that builds it into the bundle. CI refuses files that contain a path inside a home directory.
- Applications show the new badge `NO ISOLATION`, in grey, instead of `TRUSTED // VERIFIED`, because nothing isolates them yet. It is the lowest of now six levels.
- While a Wayland client has focus, `Ctrl+Shift+C` and `Ctrl+Shift+V` go to that client instead of the inter-domain vault, because all clients share one trust domain today. Lockdown still blocks both.
- The project is renamed from XSphereDE to Spheradian and now lives in the [spheradian](https://github.com/spheradian) GitHub organization.
- The license changes from MIT to Apache-2.0, which adds an explicit patent grant and states that the license does not cover the project's name. A `NOTICE` file and a trademark policy (`TRADEMARKS.md`) are added.
- Contributing is simpler: commits need no sign-off, and small fixes need no issue first.
- The Mini-Globe shows the current galaxy, and `R` / `Home` recenters on the current galaxy.
- The code rain shields the four windows closest to the camera instead of the first four windows.
- README rewritten with an explicit project status, platform support table, and roadmap.
- Minimum supported Rust version declared as 1.88.
- The host audit reports Linux-specific kernel settings as `n/a` on systems that do not expose them, instead of `0`.
- Updated `glam` to 0.34, `wgpu` to 31, and `pollster` to 1.0.

### Fixed

- Content drawn by Wayland clients now appears in their windows, and clients receive frame callbacks, so they keep repainting.
- Input timestamps sent to Wayland clients follow real time, so separate clicks are no longer read as double clicks. Held keys are no longer sent twice.
- The middle mouse button no longer reports itself as the right button. It still rotates the view, but it can no longer complete the left + right chord.
- A lost rendering surface is now recreated instead of only being reconfigured.
- A lost GPU device no longer leaves the renderer unusable: all GPU resources are rebuilt on a new device and the session (camera, window placement, Mini-Globe, lockdown, clipboard vault) carries over.

## [0.0.1]

### Added

- Spherical workspace with geodesic grid, damped camera, and free flight.
- Curved windows with spherical raycasting, dragging, and adjustable radial depth.
- Interactive, expandable Mini-Globe overview.
- Volumetric code rain shader with reading cone and per-window shield.
- Security engine: trust domains, inter-domain clipboard vault, lockdown mode, surface validation, shader integrity check, and host audit.
