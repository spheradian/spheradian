//! Tests with real applications: `foot`, a GTK application and Firefox.
//!
//! They need these programs, so they run only on request:
//! `cargo test real_app -- --ignored`

use super::image::Image;
use super::*;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

/// Firefox needs several seconds to start on a busy machine.
const PATIENCE: Duration = Duration::from_secs(60);
/// Codes from `<linux/input-event-codes.h>`.
const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
const ESCAPE: u32 = 1;
const ENTER: u32 = 28;
const CONTROL: u32 = 29;
const A: u32 = 30;
const SHIFT: u32 = 42;
const C: u32 = 46;
const V: u32 = 47;

/// A server with its own folder, in which applications find its socket and write files.
struct Desktop {
    server: WaylandServer,
    folder: PathBuf,
    windows: Vec<u64>,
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
        let server = WaylandServer::with_socket(socket, name.to_string()).expect("test server");
        Self {
            server,
            folder,
            windows: Vec::new(),
            applications: Vec::new(),
        }
    }

    /// Starts an application, waits for its window, focuses it and returns its id.
    fn open(&mut self, program: &str, arguments: &[&str]) -> u64 {
        let known = self.windows.len();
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
            let window = desktop.windows.get(known).copied();
            window.is_some_and(|id| desktop.image(id).is_some())
        });
        let id = self.windows[known];
        self.server.focus_window(Some(id));
        self.settle();
        id
    }

    fn poll(&mut self) {
        for event in self.server.dispatch() {
            match event {
                WaylandWindowEvent::Created { id, .. } => self.windows.push(id),
                WaylandWindowEvent::Destroyed { id } => self.windows.retain(|known| *known != id),
                WaylandWindowEvent::Rearranged | WaylandWindowEvent::DragRequested { .. } => {}
            }
        }
        self.server.frame_shown();
        std::thread::sleep(Duration::from_millis(5));
    }

    fn wait_until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(
                start.elapsed() < PATIENCE,
                "waited in vain for {what}. Windows: {:?}. Logs:\n{}",
                self.titles(),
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

    fn titles(&self) -> Vec<Option<String>> {
        let titles = self.windows.iter().map(|id| self.server.title(*id));
        titles.collect()
    }

    fn image(&mut self, window: u64) -> Option<Image> {
        self.server.window_image(window)
    }

    fn click(&mut self, window: u64, button: u32, (x, y): (f64, f64)) {
        self.server.send_pointer_motion(window, x, y);
        self.server.send_pointer_button(button, true);
        self.server.send_pointer_button(button, false);
        self.poll();
    }

    /// Presses a key while holding `modifiers`.
    fn press(&mut self, modifiers: &[u32], key: u32) {
        for modifier in modifiers {
            self.server.send_evdev_key(*modifier, true);
        }
        self.server.send_evdev_key(key, true);
        self.server.send_evdev_key(key, false);
        for modifier in modifiers {
            self.server.send_evdev_key(*modifier, false);
        }
        self.settle();
    }

    /// Pastes into a terminal that runs [`WRITE_LINE`], and returns the line it received.
    fn paste_into_terminal(&mut self, terminal: u64) -> String {
        self.server.focus_window(Some(terminal));
        self.settle();
        self.press(&[CONTROL, SHIFT], V);
        self.press(&[], ENTER);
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
        let before = self.image(window);
        self.click(window, RIGHT, position);
        self.wait_until("a menu", |desktop| {
            desktop.open_menus(window) == 1 && desktop.image(window) != before
        });
        self.settle();
        self.press(&[], ESCAPE);
        self.wait_until("the menu to close", |desktop| {
            desktop.open_menus(window) == 0
        });
    }

    fn check_resize(&mut self, window: u64, (width, height): (u16, u16)) {
        let size = (i32::from(width), i32::from(height));
        self.server.resize_window(window, size);
        self.wait_until("the new size", |desktop| {
            let image = desktop.image(window).expect("open window");
            (image.width, image.height) == (u32::from(width), u32::from(height))
        });
    }

    fn check_close(&mut self, window: u64) {
        self.server.close_window(window);
        self.wait_until("the window to close", |desktop| {
            !desktop.windows.contains(&window)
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

/// A point on that word. The desktop draws the title bar, so the text starts at the top.
const FIRST_WORD: (f64, f64) = (30.0, 10.0);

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
    desktop.press(&[CONTROL, SHIFT], C);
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
    desktop.press(&[CONTROL], C);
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
        let shown = desktop.server.title(firefox).expect("open window");
        shown.starts_with(title)
    };
    desktop.wait_until("the page", |desktop| has_title(desktop, "ready"));
    desktop.check_resize(firefox, (1000, 700));

    let text = (400.0, 400.0);
    desktop.click(firefox, LEFT, text);
    desktop.press(&[CONTROL], A);
    desktop.press(&[CONTROL], C);
    let foot = desktop.open("foot", &WRITE_LINE);
    assert_eq!(desktop.paste_into_terminal(foot), "from Firefox");

    desktop.click(foot, LEFT, FIRST_WORD);
    desktop.click(foot, LEFT, FIRST_WORD);
    desktop.settle();
    desktop.press(&[CONTROL, SHIFT], C);
    desktop.server.focus_window(Some(firefox));
    desktop.settle();
    desktop.press(&[CONTROL], A);
    desktop.press(&[CONTROL], V);
    desktop.wait_until("the pasted text", |desktop| {
        has_title(desktop, "typed Spheradian")
    });

    desktop.check_context_menu(firefox, text);
    desktop.check_close(firefox);
}
