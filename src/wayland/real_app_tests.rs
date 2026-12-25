//! Tests with real applications: `foot`, a GTK application and Firefox.
//!
//! They need these programs, so they run only on request:
//! `cargo test real_app -- --ignored`

use super::pointer::evdev_button;
use super::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use winit::event::MouseButton;

/// Firefox needs several seconds to start on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);
const LEFT: MouseButton = MouseButton::Left;
const RIGHT: MouseButton = MouseButton::Right;

/// What the desktop last heard of a window.
#[derive(Default)]
struct Shown {
    title: String,
    size: (u32, u32),
    rgba: Vec<u8>,
}

impl std::fmt::Debug for Shown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?} {:?}", self.title, self.size)
    }
}

/// A server with its own folder, in which applications find its socket and write files.
struct Desktop {
    server: WaylandServer,
    folder: PathBuf,
    shown: Vec<(u64, Shown)>,
    applications: Vec<Child>,
}

impl Desktop {
    fn new(name: &str) -> Self {
        use std::os::unix::fs::DirBuilderExt;
        let folder =
            std::env::temp_dir().join(format!("spheradian-real-{name}-{}", std::process::id()));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700).create(&folder).expect("test folder");
        let socket = ListeningSocket::bind_absolute(folder.join("wayland-test")).expect("socket");
        let server = WaylandServer::with_socket(socket, name.to_string(), TitleBars::Clients)
            .expect("test server");
        Self {
            server,
            folder,
            shown: Vec::new(),
            applications: Vec::new(),
        }
    }

    /// Starts an application, waits for its window, focuses it and returns its id.
    fn open(&mut self, program: &str, arguments: &[&str]) -> u64 {
        let known = self.shown.len();
        let log = std::fs::File::create(self.folder.join(format!("{known}.log"))).expect("log");
        let application = Command::new(program)
            .args(arguments)
            .current_dir(&self.folder)
            .env("XDG_RUNTIME_DIR", &self.folder)
            .env("HOME", &self.folder)
            .env("WAYLAND_DISPLAY", "wayland-test")
            .env("GDK_BACKEND", "wayland")
            .env("MOZ_ENABLE_WAYLAND", "1")
            .env("NO_AT_BRIDGE", "1")
            .env("LC_ALL", "C.UTF-8")
            .env_remove("DISPLAY")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(log)
            .spawn()
            .unwrap_or_else(|err| panic!("{program} did not start: {err}"));
        self.applications.push(application);
        self.wait_until("a window with content", |desktop| {
            desktop.shown.len() > known && desktop.shown[known].1.size != (0, 0)
        });
        let id = self.shown[known].0;
        self.server.focus_window(Some(id));
        self.settle();
        id
    }

    fn poll(&mut self) {
        for event in self.server.poll_events() {
            match event {
                WaylandWindowEvent::Created { id, .. } => self.shown.push((id, Shown::default())),
                WaylandWindowEvent::Committed {
                    id,
                    title,
                    width,
                    height,
                    rgba,
                } => {
                    let window = self.shown.iter_mut().find(|(known, _)| *known == id);
                    window.expect("an open window").1 = Shown {
                        title,
                        size: (width, height),
                        rgba,
                    };
                }
                WaylandWindowEvent::Destroyed { id } => {
                    self.shown.retain(|(known, _)| *known != id)
                }
                WaylandWindowEvent::Rearranged | WaylandWindowEvent::DragRequested { .. } => {}
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    fn wait_until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(
                start.elapsed() < PATIENCE,
                "waited in vain for {what}. Windows: {:?}. Logs:\n{}",
                self.shown,
                self.logs()
            );
            self.poll();
        }
    }

    /// Gives applications time to react to input whose effect cannot be seen from outside.
    fn settle(&mut self) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(700) {
            self.poll();
        }
    }

    fn logs(&self) -> String {
        (0..self.applications.len())
            .filter_map(|n| std::fs::read_to_string(self.folder.join(format!("{n}.log"))).ok())
            .collect()
    }

    fn window(&self, id: u64) -> Option<&Shown> {
        let window = self.shown.iter().find(|(known, _)| *known == id);
        window.map(|(_, shown)| shown)
    }

    fn click(&mut self, window: u64, button: MouseButton, (x, y): (f64, f64)) {
        let code = evdev_button(button).expect("a button that clients know");
        self.server.send_pointer_motion(window, x, y);
        self.server.send_pointer_button(code, true);
        self.server.send_pointer_button(code, false);
        self.poll();
    }

    /// Presses a key while holding `modifiers`.
    fn press(&mut self, modifiers: &[KeyCode], key: KeyCode) {
        for modifier in modifiers {
            self.server.send_key(*modifier, true);
        }
        self.server.send_key(key, true);
        self.server.send_key(key, false);
        for modifier in modifiers {
            self.server.send_key(*modifier, false);
        }
        self.settle();
    }

    /// Pastes into a terminal that runs [`WRITE_LINE`], and returns the line it received.
    fn paste_into_terminal(&mut self, terminal: u64) -> String {
        self.server.focus_window(Some(terminal));
        self.settle();
        self.press(&[KeyCode::ControlLeft, KeyCode::ShiftLeft], KeyCode::KeyV);
        self.press(&[], KeyCode::Enter);
        self.wait_until("the pasted line", |desktop| {
            desktop.folder.join("done").exists()
        });
        std::fs::read_to_string(self.folder.join("line")).expect("the pasted line")
    }

    fn open_menus(&self, window: u64) -> usize {
        let surface = self.server.state.surface_by_id(window);
        surface.map_or(0, |surface| {
            self.server.state.popups.of_window(&surface).len()
        })
    }

    /// Checks that a right click opens a menu that changes the image, and `Escape` closes it.
    fn check_context_menu(&mut self, window: u64, position: (f64, f64)) {
        let before = self.window(window).expect("open window").rgba.clone();
        self.click(window, RIGHT, position);
        self.wait_until("a menu", |desktop| {
            let image = &desktop.window(window).expect("open window").rgba;
            desktop.open_menus(window) == 1 && *image != before
        });
        self.settle();
        self.press(&[], KeyCode::Escape);
        self.wait_until("the menu to close", |desktop| {
            desktop.open_menus(window) == 0
        });
    }

    fn check_resize(&mut self, window: u64, (width, height): (u16, u16)) {
        let size = (i32::from(width), i32::from(height));
        self.server.resize_window(window, size);
        self.wait_until("the new size", |desktop| {
            desktop.window(window).expect("open window").size
                == (u32::from(width), u32::from(height))
        });
    }

    fn check_close(&mut self, window: u64) {
        self.server.close_window(window);
        self.wait_until("the window to close", |desktop| {
            desktop.window(window).is_none()
        });
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        for application in &mut self.applications {
            // An application that already ended cannot be stopped again.
            let _ = application.kill();
            let _ = application.wait();
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Shows a word and then writes the first line it receives to the file `line`.
const WRITE_LINE: [&str; 3] = [
    "sh",
    "-c",
    "echo Spheradian; read -r line; printf %s \"$line\" > line; touch done; read -r end",
];

/// A point on that word, below the title bar.
const FIRST_WORD: (f64, f64) = (30.0, 36.0);

const PAGE: &str = r#"<!doctype html><title>ready</title>
<textarea autofocus style="width: 90vw; height: 80vh"
  oninput="document.title = 'typed ' + value">from Firefox</textarea>"#;

/// Settings that skip the welcome screens of a new Firefox profile and most of its
/// background requests.
const FIREFOX_SETTINGS: &str = r#"user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.preonboarding.enabled", false);
user_pref("termsofuse.bypassNotification", true);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("app.normandy.enabled", false);
user_pref("dom.push.connection.enabled", false);
user_pref("services.settings.server", "data:,");
"#;

/// Writes the test page and a Firefox profile into `folder`, and returns the page's address.
fn write_page(folder: &Path) -> String {
    let page = folder.join("page.html");
    std::fs::write(&page, PAGE).expect("test page");
    std::fs::write(folder.join("user.js"), FIREFOX_SETTINGS).expect("profile");
    format!("file://{}", page.display())
}

#[test]
#[ignore = "needs foot"]
fn real_app_foot_copies_pastes_resizes_and_closes() {
    let mut desktop = Desktop::new("foot");
    let foot = desktop.open("foot", &WRITE_LINE);
    desktop.check_resize(foot, (800, 500));

    // A double click selects the word in the first line.
    desktop.click(foot, LEFT, FIRST_WORD);
    desktop.click(foot, LEFT, FIRST_WORD);
    desktop.settle();
    desktop.press(&[KeyCode::ControlLeft, KeyCode::ShiftLeft], KeyCode::KeyC);
    assert_eq!(desktop.paste_into_terminal(foot), "Spheradian");
    desktop.check_close(foot);
}

#[test]
#[ignore = "needs foot and gtk3-widget-factory"]
fn real_app_gtk_shows_a_menu_copies_resizes_and_closes() {
    let mut desktop = Desktop::new("gtk");
    let gtk = desktop.open("gtk3-widget-factory", &[]);
    desktop.check_resize(gtk, (1400, 900));

    // The first text field has the focus and its text is selected.
    desktop.press(&[KeyCode::ControlLeft], KeyCode::KeyC);
    let foot = desktop.open("foot", &WRITE_LINE);
    assert_eq!(desktop.paste_into_terminal(foot), "comboboxentry");

    desktop.server.focus_window(Some(gtk));
    desktop.check_context_menu(gtk, (100.0, 72.0));
    desktop.check_close(gtk);
}

#[test]
#[ignore = "needs foot and Firefox"]
fn real_app_firefox_shows_a_menu_copies_pastes_resizes_and_closes() {
    let mut desktop = Desktop::new("firefox");
    let page = write_page(&desktop.folder);
    let firefox = desktop.open("firefox", &["--no-remote", "--profile", ".", &page]);
    let has_title = |desktop: &Desktop, title: &str| {
        let window = desktop.window(firefox).expect("open window");
        window.title.starts_with(title)
    };
    desktop.wait_until("the page", |desktop| has_title(desktop, "ready"));
    desktop.check_resize(firefox, (1000, 700));

    let text = (400.0, 400.0);
    desktop.click(firefox, LEFT, text);
    desktop.press(&[KeyCode::ControlLeft], KeyCode::KeyA);
    desktop.press(&[KeyCode::ControlLeft], KeyCode::KeyC);
    let foot = desktop.open("foot", &WRITE_LINE);
    assert_eq!(desktop.paste_into_terminal(foot), "from Firefox");

    desktop.click(foot, LEFT, FIRST_WORD);
    desktop.click(foot, LEFT, FIRST_WORD);
    desktop.settle();
    desktop.press(&[KeyCode::ControlLeft, KeyCode::ShiftLeft], KeyCode::KeyC);
    desktop.server.focus_window(Some(firefox));
    desktop.settle();
    desktop.press(&[KeyCode::ControlLeft], KeyCode::KeyA);
    desktop.press(&[KeyCode::ControlLeft], KeyCode::KeyV);
    desktop.wait_until("the pasted text", |desktop| {
        has_title(desktop, "typed Spheradian")
    });

    desktop.check_context_menu(firefox, text);
    desktop.check_close(firefox);
}
