//! End-to-end tests for buttons and scrolling.

use super::client_tests::TestServer;
use super::pointer::{evdev_button, Scroll};
use super::test_client::{ScrollEvent, TestClient};
use wayland_client::protocol::wl_pointer::Axis;
use winit::dpi::PhysicalPosition;
use winit::event::{MouseButton, MouseScrollDelta, TouchPhase};

const RIGHT_BUTTON: u32 = 0x111;

/// A client whose window has the pointer over it.
pub fn pointed_window(name: &str) -> (TestServer, TestClient) {
    let mut server = TestServer::new(name);
    let mut client = server.connect();
    client.draw(20, 20, 0x00ff_0000);
    server.settle(&mut [&mut client]);
    server.server.send_pointer_motion(1, 5.0, 5.0);
    server.settle(&mut [&mut client]);
    (server, client)
}

#[test]
fn right_click_reaches_the_window() {
    let (mut server, mut a) = pointed_window("right-click");
    server.server.send_pointer_button(RIGHT_BUTTON, true);
    server.server.send_pointer_button(RIGHT_BUTTON, false);
    server.settle(&mut [&mut a]);
    assert_eq!(
        a.state.buttons,
        [(RIGHT_BUTTON, true), (RIGHT_BUTTON, false)]
    );
}

#[test]
fn release_of_a_button_the_client_never_saw_pressed_is_dropped() {
    let (mut server, mut a) = pointed_window("stray-release");
    server.server.send_pointer_button(RIGHT_BUTTON, false);
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.buttons, []);
}

#[test]
fn wheel_steps_down_and_right_are_positive() {
    let (mut server, mut a) = pointed_window("wheel");
    server.server.send_scroll(Scroll::Steps {
        right: 0.0,
        down: 2.0,
    });
    server.settle(&mut [&mut a]);
    assert_eq!(
        a.state.scrolls,
        [
            ScrollEvent::Steps(Axis::VerticalScroll, 2),
            ScrollEvent::Distance(Axis::VerticalScroll, 30.0),
        ]
    );
}

#[test]
fn finger_scroll_moves_by_pixels_and_then_stops() {
    let (mut server, mut a) = pointed_window("finger");
    server.server.send_scroll(Scroll::Pixels {
        right: 3.0,
        down: 0.0,
    });
    server.server.send_scroll(Scroll::Stop);
    server.settle(&mut [&mut a]);
    assert_eq!(
        a.state.scrolls,
        [
            ScrollEvent::Distance(Axis::HorizontalScroll, 3.0),
            ScrollEvent::Stop(Axis::HorizontalScroll),
            ScrollEvent::Stop(Axis::VerticalScroll),
        ]
    );
}

#[test]
fn host_scrolling_is_reversed_and_scaled_for_clients() {
    let steps = MouseScrollDelta::LineDelta(1.0, -2.0);
    assert_eq!(
        Scroll::from_host(steps, TouchPhase::Moved, 2.0),
        Scroll::Steps {
            right: -1.0,
            down: 2.0
        }
    );
    let pixels = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -10.0));
    assert_eq!(
        Scroll::from_host(pixels, TouchPhase::Moved, 2.0),
        Scroll::Pixels {
            right: 0.0,
            down: 5.0
        }
    );
    assert_eq!(
        Scroll::from_host(pixels, TouchPhase::Ended, 2.0),
        Scroll::Stop
    );
}

#[test]
fn only_the_three_main_buttons_are_forwarded() {
    assert_eq!(evdev_button(MouseButton::Left), Some(0x110));
    assert_eq!(evdev_button(MouseButton::Right), Some(0x111));
    assert_eq!(evdev_button(MouseButton::Middle), Some(0x112));
    assert_eq!(evdev_button(MouseButton::Back), None);
}
