//! End-to-end tests for windows that ask to follow the pointer.

use super::client_tests::TestServer;
use super::pointer_tests::pointed_window;
use super::WaylandWindowEvent;
use spheradian_core::desktop::Edges;
use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge;

const LEFT_BUTTON: u32 = 0x110;

fn drags(server: &TestServer) -> Vec<(u64, Edges)> {
    let requested = server.events.iter().filter_map(|event| match event {
        WaylandWindowEvent::DragRequested { id, edges } => Some((*id, *edges)),
        _ => None,
    });
    requested.collect()
}

#[test]
fn window_can_ask_to_move_and_resize_while_it_is_pressed() {
    let (mut server, mut a) = pointed_window("drag");
    server.server.send_pointer_button(LEFT_BUTTON, true);
    server.settle(&mut [&mut a]);
    a.request_move();
    a.request_resize(ResizeEdge::BottomRight);
    server.settle(&mut [&mut a]);
    let bottom_right = Edges {
        right: true,
        bottom: true,
        ..Edges::default()
    };
    assert_eq!(drags(&server), [(1, Edges::default()), (1, bottom_right)]);
}

#[test]
fn window_cannot_move_without_a_held_press() {
    let (mut server, mut a) = pointed_window("drag-released");
    a.request_move();
    server.server.send_pointer_button(LEFT_BUTTON, true);
    server.server.send_pointer_button(LEFT_BUTTON, false);
    server.settle(&mut [&mut a]);
    a.request_move();
    server.settle(&mut [&mut a]);
    assert_eq!(drags(&server), []);
}

#[test]
fn window_cannot_move_because_another_one_is_pressed() {
    let (mut server, mut a) = pointed_window("drag-other");
    let mut b = server.connect();
    server.server.send_pointer_button(LEFT_BUTTON, true);
    server.settle(&mut [&mut a, &mut b]);
    b.guess_press_serial_of(&a);
    b.request_move();
    server.settle(&mut [&mut a, &mut b]);
    assert_eq!(drags(&server), []);
}

#[test]
fn dragged_window_loses_the_pointer_and_sees_no_release() {
    let (mut server, mut a) = pointed_window("drag-pointer");
    server.server.send_pointer_button(LEFT_BUTTON, true);
    server.server.take_pointer();
    server.server.send_pointer_button(LEFT_BUTTON, false);
    server.settle(&mut [&mut a]);
    assert!(a.state.pointer_at.is_none());
    assert_eq!(a.state.buttons, [(LEFT_BUTTON, true)]);
}
