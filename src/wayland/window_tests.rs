//! End-to-end tests for the size, maximizing and closing of windows.

use super::client_tests::{last_image, pixel, TestServer, BLUE, RED};
use super::test_client::{TestClient, WindowConfigure};
use wayland_protocols::xdg::shell::client::xdg_toplevel::{State, WmCapabilities};

const WINDOW: u64 = 1;

fn open_window(name: &str) -> (TestServer, TestClient) {
    let mut server = TestServer::new(name);
    let mut client = server.connect();
    client.draw(20, 20, 0x00ff_0000);
    server.settle(&mut [&mut client]);
    (server, client)
}

fn last_configure(client: &TestClient) -> &WindowConfigure {
    let configures = &client.state.window_configures;
    configures.last().expect("the window was configured")
}

fn is_maximized(client: &TestClient) -> bool {
    last_configure(client).states.contains(&State::Maximized)
}

#[test]
fn window_is_asked_for_a_new_size_only_when_it_changes() {
    let (mut server, mut a) = open_window("resize");
    a.state.window_configures.clear();
    server.server.resize_window(WINDOW, (640, 400));
    server.server.resize_window(WINDOW, (640, 400));
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.window_configures.len(), 1);
    assert_eq!(last_configure(&a).size, (640, 400));
}

#[test]
fn client_can_maximize_and_restore_its_window() {
    let (mut server, mut a) = open_window("maximize-request");
    a.toplevel.set_maximized();
    server.settle(&mut [&mut a]);
    assert!(is_maximized(&a));
    assert!(server.server.is_maximized(WINDOW));

    a.toplevel.unset_maximized();
    server.settle(&mut [&mut a]);
    assert!(!is_maximized(&a));
    assert!(!server.server.is_maximized(WINDOW));
}

#[test]
fn repeated_maximize_request_is_still_answered() {
    let (mut server, mut a) = open_window("maximize-twice");
    a.toplevel.set_maximized();
    server.settle(&mut [&mut a]);
    let answered = a.state.window_configures.len();
    a.toplevel.set_maximized();
    server.settle(&mut [&mut a]);
    assert!(a.state.window_configures.len() > answered);
}

#[test]
fn desktop_can_maximize_and_restore_a_window() {
    let (mut server, mut a) = open_window("maximize-toggle");
    server.server.toggle_maximized(WINDOW);
    server.settle(&mut [&mut a]);
    assert!(is_maximized(&a));
    server.server.toggle_maximized(WINDOW);
    server.settle(&mut [&mut a]);
    assert!(!is_maximized(&a));
}

#[test]
fn only_the_closed_window_is_asked_to_close() {
    let (mut server, mut a) = open_window("close");
    let mut b = server.connect();
    server.server.close_window(WINDOW);
    server.settle(&mut [&mut a, &mut b]);
    assert_eq!((a.state.close_requests, b.state.close_requests), (1, 0));
}

#[test]
fn clients_learn_what_the_desktop_offers_and_that_it_draws_the_frame() {
    let (_server, a) = open_window("offers");
    assert_eq!(a.state.capabilities, [WmCapabilities::Maximize]);
    let states = &last_configure(&a).states;
    assert!(states.contains(&State::TiledLeft) && states.contains(&State::TiledTop));
}

#[test]
fn shadow_around_the_window_is_not_shown() {
    let (mut server, mut a) = open_window("shadow");
    let (child, _role) = a.add_subsurface(4, 3);
    a.draw_on(&child, 1, 1, 0x0000_00ff);
    a.set_window_geometry([4, 3, 10, 8]);
    server.settle(&mut [&mut a]);
    let (width, rgba) = last_image(&server);
    assert_eq!((width, rgba.len()), (10, 10 * 8 * 4));
    assert_eq!(pixel((width, rgba), 0, 0), BLUE);
    assert_eq!(pixel((width, rgba), 1, 0), RED);
}

#[test]
fn window_that_only_changes_its_shadow_is_shown_in_its_new_size() {
    let (mut server, mut a) = open_window("shadow-size");
    a.set_window_geometry([0, 0, 10, 8]);
    server.settle(&mut [&mut a]);
    assert_eq!(last_image(&server).0, 10);
}

#[test]
fn pointer_position_counts_from_the_surface_and_not_from_the_window() {
    let (mut server, mut a) = open_window("shadow-pointer");
    a.set_window_geometry([4, 3, 10, 8]);
    server.settle(&mut [&mut a]);
    server.server.send_pointer_motion(WINDOW, 1.0, 1.0);
    server.settle(&mut [&mut a]);
    let (_, x, y) = a.state.pointer_at.clone().expect("the pointer is over it");
    assert_eq!((x, y), (5.0, 4.0));
}
