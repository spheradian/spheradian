//! End-to-end tests for the cursors that clients ask for.

use super::cursor::ClientCursor;
use super::image::Image;
use super::pointer_tests::pointed_window;
use smithay::reexports::winit::window::CursorIcon;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

const XRGB_BLUE: u32 = 0x0000_00ff;

#[test]
fn client_can_ask_for_a_named_cursor() {
    let (mut server, mut a) = pointed_window("cursor-name");
    a.set_cursor_shape(Shape::Text);
    server.settle(&mut [&mut a]);
    assert_eq!(
        server.server.cursor(),
        &ClientCursor::Named(CursorIcon::Text)
    );
}

#[test]
fn client_can_draw_its_own_cursor() {
    let (mut server, mut a) = pointed_window("cursor-image");
    a.set_cursor_image((2, 3), XRGB_BLUE, (1, 2));
    server.settle(&mut [&mut a]);
    let image = Image {
        width: 2,
        height: 3,
        rgba: [0, 0, 255, 255].repeat(6),
    };
    let expected = ClientCursor::Image {
        image,
        hotspot: (1, 2),
    };
    assert_eq!(server.server.cursor(), &expected);
}

#[test]
fn client_can_hide_the_cursor() {
    let (mut server, mut a) = pointed_window("cursor-hidden");
    a.hide_cursor();
    server.settle(&mut [&mut a]);
    assert_eq!(server.server.cursor(), &ClientCursor::Hidden);
}

#[test]
fn cursor_too_large_to_be_one_is_refused() {
    let (mut server, mut a) = pointed_window("cursor-large");
    a.set_cursor_image((65, 8), XRGB_BLUE, (0, 0));
    server.settle(&mut [&mut a]);
    assert_eq!(server.server.cursor(), &ClientCursor::default());
}

#[test]
fn hotspot_outside_the_image_is_moved_to_its_edge() {
    let (mut server, mut a) = pointed_window("cursor-hotspot");
    a.set_cursor_image((4, 4), XRGB_BLUE, (-50, 900));
    server.settle(&mut [&mut a]);
    let ClientCursor::Image { hotspot, .. } = server.server.cursor() else {
        panic!("expected an image cursor");
    };
    assert_eq!(*hotspot, (0, 3));
}

#[test]
fn cursor_of_one_client_does_not_stay_over_another() {
    let (mut server, mut a) = pointed_window("cursor-leave");
    let mut b = server.connect();
    b.draw(20, 20, XRGB_BLUE);
    a.hide_cursor();
    server.settle(&mut [&mut a, &mut b]);

    server.server.send_pointer_motion(2, 5.0, 5.0);
    server.settle(&mut [&mut a, &mut b]);
    assert_eq!(server.server.cursor(), &ClientCursor::default());

    // The pointer is no longer over `a`, so it may not change the cursor.
    a.hide_cursor();
    server.settle(&mut [&mut a, &mut b]);
    assert_eq!(server.server.cursor(), &ClientCursor::default());
}

#[test]
fn cursor_changes_without_copies_of_the_windows() {
    let (mut server, mut a) = pointed_window("cursor-dispatch");
    a.set_cursor_shape(Shape::Text);
    a.settle(&mut || drop(server.server.dispatch()));
    let expected = ClientCursor::Named(CursorIcon::Text);
    assert_eq!(server.server.cursor(), &expected);
}
