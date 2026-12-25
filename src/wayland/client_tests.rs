//! End-to-end tests: real Wayland clients connected to `WaylandServer`.

use super::test_client::{read_all, TestClient};
use super::*;

pub struct TestServer {
    pub server: WaylandServer,
    path: std::path::PathBuf,
    pub events: Vec<WaylandWindowEvent>,
}

impl TestServer {
    pub fn new(name: &str) -> Self {
        Self::with_title_bars(name, TitleBars::Clients)
    }

    pub fn with_title_bars(name: &str, title_bars: TitleBars) -> Self {
        let path =
            std::env::temp_dir().join(format!("spheradian-{name}-{}.sock", std::process::id()));
        let socket = ListeningSocket::bind_absolute(path.clone()).expect("bind test socket");
        let server =
            WaylandServer::with_socket(socket, name.to_string(), title_bars).expect("test server");
        Self {
            server,
            path,
            events: Vec::new(),
        }
    }

    fn pump(&mut self) {
        let events = self.server.poll_events();
        self.events.extend(events);
    }

    pub fn connect(&mut self) -> TestClient {
        let stream = std::os::unix::net::UnixStream::connect(&self.path).expect("connect");
        TestClient::connect(stream, &mut || self.pump())
    }

    pub fn focus(&mut self, id: Option<u64>, clients: &mut [&mut TestClient]) {
        self.server.focus_window(id);
        self.settle(clients);
    }

    pub fn settle(&mut self, clients: &mut [&mut TestClient]) {
        for _ in 0..2 {
            for client in clients.iter_mut() {
                client.settle(&mut || self.pump());
            }
        }
    }
}

/// The last image delivered for a window, as its width and RGBA bytes.
pub fn last_image(server: &TestServer) -> (u32, &[u8]) {
    let image = server.events.iter().rev().find_map(|event| match event {
        WaylandWindowEvent::Committed { width, rgba, .. } => Some((*width, rgba.as_slice())),
        _ => None,
    });
    image.expect("an image was delivered")
}

/// The last title delivered for a window.
pub fn last_title(server: &TestServer) -> &str {
    let title = server.events.iter().rev().find_map(|event| match event {
        WaylandWindowEvent::Committed { title, .. } => Some(title.as_str()),
        _ => None,
    });
    title.expect("a title was delivered")
}

pub fn pixel((width, rgba): (u32, &[u8]), x: u32, y: u32) -> [u8; 3] {
    let start = ((y * width + x) * 4) as usize;
    [rgba[start], rgba[start + 1], rgba[start + 2]]
}

pub const RED: [u8; 3] = [0xff, 0, 0];
pub const BLUE: [u8; 3] = [0, 0, 0xff];

#[test]
fn subsurface_is_drawn_at_its_place_in_the_window() {
    let mut server = TestServer::new("subsurface");
    let mut a = server.connect();
    a.draw(8, 8, 0x00ff_0000);
    let (child, _role) = a.add_subsurface(2, 3);
    a.draw_on(&child, 2, 2, 0x0000_00ff);
    server.settle(&mut [&mut a]);

    let image = last_image(&server);
    assert_eq!(pixel(image, 1, 3), RED);
    assert_eq!(pixel(image, 2, 3), BLUE);
    assert_eq!(pixel(image, 3, 4), BLUE);
    assert_eq!(pixel(image, 4, 4), RED);
}

#[test]
fn removed_subsurface_uncovers_the_window() {
    let mut server = TestServer::new("subsurface-removed");
    let mut a = server.connect();
    a.draw(4, 4, 0x00ff_0000);
    let (child, role) = a.add_subsurface(0, 0);
    a.draw_on(&child, 2, 2, 0x0000_00ff);
    server.settle(&mut [&mut a]);
    assert_eq!(pixel(last_image(&server), 0, 0), BLUE);

    role.destroy();
    child.destroy();
    server.settle(&mut [&mut a]);
    assert_eq!(pixel(last_image(&server), 0, 0), RED);
}

#[test]
fn unchanged_window_is_not_delivered_again() {
    let mut server = TestServer::new("unchanged");
    let mut a = server.connect();
    a.draw(4, 4, 0x00ff_0000);
    server.settle(&mut [&mut a]);
    server.events.clear();

    a.commit_unchanged();
    server.settle(&mut [&mut a]);
    assert!(server.events.is_empty());
}

#[test]
fn committed_buffer_reaches_the_renderer_and_frame_callback_is_answered() {
    let mut server = TestServer::new("commit");
    let mut a = server.connect();
    a.draw(4, 2, 0x0011_2233);
    server.settle(&mut [&mut a]);
    std::thread::sleep(FRAME_CALLBACK_INTERVAL);
    server.settle(&mut [&mut a]);

    let committed = server.events.iter().find_map(|event| match event {
        WaylandWindowEvent::Committed {
            width,
            height,
            rgba,
            ..
        } => Some((*width, *height, rgba.clone())),
        _ => None,
    });
    let (width, height, rgba) = committed.expect("the drawn buffer is delivered");
    assert_eq!((width, height), (4, 2));
    assert_eq!(rgba[..3], [0x11, 0x22, 0x33]);
    assert_eq!(a.state.frames_done, 1);
}

#[test]
fn input_timestamps_follow_real_time() {
    let mut server = TestServer::new("timestamps");
    let mut a = server.connect();
    a.draw(4, 4, 0x00ff_0000);
    server.settle(&mut [&mut a]);
    let pause = Duration::from_millis(60);
    server.server.send_pointer_motion(1, 1.0, 1.0);
    server.server.send_pointer_button(0x110, true);
    std::thread::sleep(pause);
    server.server.send_pointer_button(0x110, false);
    server.settle(&mut [&mut a]);

    let [pressed, released] = a.state.button_times[..] else {
        panic!("expected two button events, got {:?}", a.state.button_times);
    };
    assert!(released - pressed >= pause.as_millis() as u32);
}

#[test]
fn clipboard_moves_text_between_clients_that_hold_focus() {
    let mut server = TestServer::new("clipboard");
    let mut a = server.connect();
    let mut b = server.connect();

    server.focus(Some(1), &mut [&mut a, &mut b]);
    a.copy("copied in a");
    server.settle(&mut [&mut a, &mut b]);
    assert!(
        !b.has_offer(),
        "an unfocused client must not see the clipboard"
    );

    server.focus(Some(2), &mut [&mut a, &mut b]);
    assert!(b.has_offer(), "the focused client is offered the clipboard");
    let reader = b.request_paste();
    server.settle(&mut [&mut a, &mut b]);
    assert_eq!(read_all(reader), "copied in a");
}

#[test]
fn unfocused_client_cannot_replace_the_clipboard() {
    let mut server = TestServer::new("clipboard-focus");
    let mut a = server.connect();
    let mut b = server.connect();

    server.focus(Some(2), &mut [&mut a, &mut b]);
    server.focus(None, &mut [&mut a, &mut b]);
    a.copy("never focused");
    b.copy("lost focus");
    server.settle(&mut [&mut a, &mut b]);
    server.focus(Some(1), &mut [&mut a, &mut b]);
    assert!(!a.has_offer());
}

#[test]
fn clearing_the_clipboard_withdraws_the_offer() {
    let mut server = TestServer::new("clipboard-clear");
    let mut a = server.connect();
    server.focus(Some(1), &mut [&mut a]);
    a.copy("secret");
    server.settle(&mut [&mut a]);
    assert!(a.has_offer());

    server.server.clear_clipboard();
    server.settle(&mut [&mut a]);
    assert!(!a.has_offer());
}

#[test]
fn client_that_lost_focus_is_not_told_about_clipboard_changes() {
    let mut server = TestServer::new("clipboard-leave");
    let mut a = server.connect();
    server.focus(Some(1), &mut [&mut a]);
    a.copy("copied while focused");
    server.settle(&mut [&mut a]);
    let seen = a.state.selection_events;

    server.focus(None, &mut [&mut a]);
    server.server.clear_clipboard();
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.selection_events, seen);
}

#[test]
fn keys_that_are_down_can_be_released_at_once() {
    const LEFT_SHIFT: u32 = 42;
    let mut server = TestServer::new("release-keys");
    let mut a = server.connect();
    a.draw(8, 8, 0x00ff_0000);
    server.settle(&mut [&mut a]);
    server.focus(Some(1), &mut [&mut a]);
    server.server.send_evdev_key(LEFT_SHIFT, true);
    server.server.release_keys();
    server.server.release_keys();
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.keys, [(LEFT_SHIFT, true), (LEFT_SHIFT, false)]);
}
