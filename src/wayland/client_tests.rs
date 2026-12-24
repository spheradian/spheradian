//! End-to-end tests: real Wayland clients connected to `WaylandServer`.

use super::test_client::{read_all, TestClient};
use super::*;

struct TestServer {
    server: WaylandServer,
    path: std::path::PathBuf,
    events: Vec<WaylandWindowEvent>,
}

impl TestServer {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("spheradian-{name}-{}.sock", std::process::id()));
        let socket = ListeningSocket::bind_absolute(path.clone()).expect("bind test socket");
        let server = WaylandServer::with_socket(socket, name.to_string()).expect("test server");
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

    fn connect(&mut self) -> TestClient {
        let stream = std::os::unix::net::UnixStream::connect(&self.path).expect("connect");
        TestClient::connect(stream, &mut || self.pump())
    }

    fn focus(&mut self, id: Option<u64>, clients: &mut [&mut TestClient]) {
        self.server.focus_window(id);
        self.settle(clients);
    }

    fn settle(&mut self, clients: &mut [&mut TestClient]) {
        for _ in 0..2 {
            for client in clients.iter_mut() {
                client.settle(&mut || self.pump());
            }
        }
    }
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
