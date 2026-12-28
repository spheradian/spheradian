//! Runs the fixed desktop on a virtual screen and uses applications on it, as a person would.
//!
//! It needs these programs, so it runs only on request:
//! `cargo test real_app -- --ignored`

#![cfg(target_os = "linux")]

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(30);
const SCREEN: (usize, usize) = (1366, 840);
/// The line and the badge of a window that has the keyboard and no isolation.
const BRIGHT_LINE: [u8; 3] = [137, 144, 153];
const MENU_BAR: usize = 28;
const TASKBAR: usize = 36;

/// Writes the first line that the terminal receives to the file `line`.
const TERMINAL: &str = r#"#!/bin/sh
exec foot sh -c 'read -r line; printf %s "$line" > line; touch done; read -r end'
"#;

const WIDGETS: &str = "#!/bin/sh\nexec gtk3-widget-factory\n";
const BROWSER: &str = "#!/bin/sh\nexec firefox --no-remote --profile . about:blank\n";

/// The top left corner of a window, and its right edge.
#[derive(Copy, Clone, Debug, PartialEq)]
struct Window {
    left: usize,
    right: usize,
    top: usize,
}

struct Screen {
    folder: PathBuf,
    display: String,
    running: Vec<Child>,
}

impl Screen {
    fn new(name: &str) -> Self {
        use std::os::unix::fs::DirBuilderExt;
        let folder =
            std::env::temp_dir().join(format!("spheradian-gles-{name}-{}", std::process::id()));
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700).create(&folder).expect("test folder");

        let size = format!("{}x{}x24", SCREEN.0, SCREEN.1);
        let mut server = Command::new("Xvfb")
            .args(["-displayfd", "1", "-screen", "0", &size, "-nolisten", "tcp"])
            .arg("-fbdir")
            .arg(&folder)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("Xvfb");
        let mut number = String::new();
        let output = server.stdout.take().expect("output of Xvfb");
        let read = BufReader::new(output).read_line(&mut number);
        read.expect("the number of the display");
        Self {
            folder,
            display: format!(":{}", number.trim()),
            running: vec![server],
        }
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(&self.folder)
            .env("DISPLAY", &self.display)
            .env("XDG_RUNTIME_DIR", &self.folder)
            .env("HOME", &self.folder)
            .env("LC_ALL", "C.UTF-8")
            .env("LIBGL_ALWAYS_SOFTWARE", "1")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("XDG_CONFIG_HOME");
        command
    }

    /// Opens the desktop with an application, which a script starts.
    fn open_desktop(&mut self, script: &str) {
        use std::os::unix::fs::PermissionsExt;
        let application = self.folder.join("application");
        std::fs::write(&application, script).expect("script");
        std::fs::set_permissions(&application, PermissionsExt::from_mode(0o700)).expect("script");
        let log = std::fs::File::create(self.folder.join("log")).expect("log");
        let desktop = self
            .command(env!("CARGO_BIN_EXE_spheradian"))
            .arg(format!("--spawn={}", application.display()))
            .stderr(log)
            .spawn()
            .expect("the desktop");
        self.running.push(desktop);
    }

    fn check_desktop_is_open(&mut self) {
        let desktop = self.running.last_mut().expect("the desktop");
        let ended = desktop.try_wait().expect("the state of the desktop");
        assert_eq!(ended, None, "the desktop stays open without windows");
    }

    /// Moves the pointer and presses keys and buttons.
    fn act(&self, arguments: &str) {
        let arguments = arguments.split_whitespace();
        let status = self.command("xdotool").args(arguments).status();
        assert!(status.expect("xdotool").success());
    }

    /// The colours on the screen, which Xvfb keeps in a file in the format of `xwd`.
    fn row(&self, y: usize) -> Vec<[u8; 3]> {
        let file = std::fs::read(self.folder.join("Xvfb_screen0")).expect("the screen");
        let field = |index: usize| {
            let bytes = file[index * 4..][..4].try_into().expect("four bytes");
            u32::from_be_bytes(bytes) as usize
        };
        let (header, line, colors) = (field(0), field(12), field(19));
        let pixels = &file[header + colors * 12 + y * line..][..SCREEN.0 * 4];
        let (pixels, _) = pixels.as_chunks::<4>();
        pixels.iter().map(|[b, g, r, _]| [*r, *g, *b]).collect()
    }

    /// The window with the keyboard, found by the line and the badge at its top.
    fn window(&self) -> Option<Window> {
        self.outline()
            .filter(|at| self.row(at.top + 3)[at.left + 3] == BRIGHT_LINE)
    }

    /// The window with the keyboard, found by the line at its top alone.
    fn outline(&self) -> Option<Window> {
        (MENU_BAR..SCREEN.1 - TASKBAR).find_map(|top| {
            let row = self.row(top);
            let is_line = |color: &[u8; 3]| *color == BRIGHT_LINE;
            let left = row.iter().position(is_line)?;
            let right = row.iter().rposition(is_line)?;
            // The screen may be read while it is drawn, so a row in the middle can come first.
            // Only the top and the bottom have a line without gaps.
            let is_line = right - left > 200 && row[left..=right].iter().all(is_line);
            is_line.then_some(Window { left, right, top })
        })
    }

    fn wait_until<T>(&self, what: &str, done: impl Fn(&Self) -> Option<T>) -> T {
        let start = Instant::now();
        loop {
            if let Some(result) = done(self) {
                return result;
            }
            let log = || std::fs::read_to_string(self.folder.join("log")).unwrap_or_default();
            assert!(
                start.elapsed() < PATIENCE,
                "waited in vain for {what}. The window is at {:?}. Log:\n{}",
                self.window(),
                log()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        for program in self.running.iter_mut().rev() {
            // A program that already ended cannot be stopped again.
            let _ = program.kill();
            let _ = program.wait();
        }
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

#[test]
#[ignore = "needs Xvfb, xdotool and foot"]
fn real_app_on_the_gles_desktop_is_typed_into_moved_and_closed() {
    let mut screen = Screen::new("terminal");
    screen.open_desktop(TERMINAL);
    let window = screen.wait_until("the window of the terminal", Screen::window);

    // Without a window manager, the desktop does not get the keyboard by itself.
    screen.act("search --name ^Spheradian$ windowfocus --sync");
    let (x, y) = (window.left + 300, window.top + 200);
    screen.act(&format!("mousemove {x} {y} click 1"));
    screen.act("type --delay 20 Spheradian");
    screen.act("key Return");
    screen.wait_until("the typed line", |screen| {
        screen.folder.join("done").exists().then_some(())
    });
    let line = std::fs::read_to_string(screen.folder.join("line")).expect("the typed line");
    assert_eq!(line, "Spheradian");

    let (x, y) = (window.left + 400, window.top + 12);
    screen.act(&format!("mousemove {x} {y} mousedown 1"));
    screen.act(&format!("mousemove {} {} mouseup 1", x - 120, y + 50));
    let moved = Window {
        left: window.left - 120,
        right: window.right - 120,
        top: window.top + 50,
    };
    screen.wait_until("the window to follow the pointer", |screen| {
        (screen.window() == Some(moved)).then_some(())
    });

    // The keyboard maximizes the window, and the first action of the menu gives it its size back.
    screen.act("key alt+F10");
    screen.wait_until("the window to fill the screen", |screen| {
        let window = screen.window()?;
        (window.right - window.left + 1 == SCREEN.0).then_some(())
    });
    screen.act("mousemove 20 14 click 1");
    screen.act("key Return");
    screen.wait_until("the window to get its size back", |screen| {
        (screen.window() == Some(moved)).then_some(())
    });

    // The button at the right end of the title strip closes the window.
    let (x, y) = (moved.right - 15, moved.top + 12);
    screen.act(&format!("mousemove {x} {y} click 1"));
    screen.wait_until("the window to close", |screen| {
        screen.window().is_none().then_some(())
    });
    screen.check_desktop_is_open();
}

/// The window of a client with a title bar of its own. The strip shows itself with the window,
/// hides, and comes back when it is asked for. The line stays.
fn check_strip_hides_and_window_closes(name: &str, script: &str) {
    let mut screen = Screen::new(name);
    screen.open_desktop(script);
    screen.wait_until("the window with its badge", Screen::window);
    let hidden = |screen: &Screen| screen.window().is_none().then(|| screen.outline())?;
    screen.wait_until("the strip to hide", hidden);
    screen.act("search --name ^Spheradian$ windowfocus --sync");
    screen.act("keydown super");
    screen.wait_until("the strip while Super is held", Screen::window);
    screen.act("keyup super");
    let window = screen.wait_until("the strip to hide again", hidden);
    // On the first rows of the content, where the cursor does not cover the line.
    screen.act(&format!(
        "mousemove {} {}",
        window.left + 300,
        window.top + 2
    ));
    if window.top == MENU_BAR {
        // Without room above the window, the strip would cover the tabs of the client.
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(screen.window(), None, "the pointer brings no strip there");
    } else {
        screen.wait_until("the strip below the pointer", Screen::window);
    }
    screen.act(&format!(
        "mousemove {} {}",
        window.left + 300,
        window.top + 200
    ));
    screen.wait_until("the strip to hide without the pointer", hidden);
    screen.act("mousemove 5 5");
    screen.act("key alt+space");
    screen.act("type --delay 20 settings");
    // Opens the settings, and chooses the first one there.
    screen.act("key Return");
    screen.act("key Return");
    screen.wait_until("the choice in its file", |screen| {
        let file = screen.folder.join(".config/spheradian/settings.toml");
        let text = std::fs::read_to_string(file).ok()?;
        text.contains("\"always\"").then_some(())
    });
    screen.act("key Escape");
    // Longer than the strip would stay by itself.
    std::thread::sleep(Duration::from_secs(3));
    screen.wait_until("the strip that always stays", Screen::window);
    screen.act("key alt+F4");
    screen.wait_until("the window to close", |screen| {
        screen.outline().is_none().then_some(())
    });
    screen.check_desktop_is_open();
}

#[test]
#[ignore = "needs Xvfb, xdotool and gtk3-widget-factory"]
fn real_app_gtk_opens_and_closes_on_the_gles_desktop() {
    check_strip_hides_and_window_closes("gtk", WIDGETS);
}

#[test]
#[ignore = "needs Xvfb, xdotool and Firefox"]
fn real_app_firefox_opens_and_closes_on_the_gles_desktop() {
    check_strip_hides_and_window_closes("firefox", BROWSER);
}
