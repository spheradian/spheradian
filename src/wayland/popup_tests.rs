//! End-to-end tests for application menus.

use super::client_tests::{last_image, pixel, TestServer, BLUE, RED};
use super::test_client::{MenuSpec, Parent, TestClient};

const XRGB_RED: u32 = 0x00ff_0000;
const XRGB_BLUE: u32 = 0x0000_00ff;
const XRGB_GREEN: u32 = 0x0000_ff00;
const GREEN: [u8; 3] = [0, 0xff, 0];
const LEFT_BUTTON: u32 = 0x110;

/// A focused client with a red 20 x 20 window.
fn window(name: &str) -> (TestServer, TestClient) {
    let mut server = TestServer::new(name);
    let mut client = server.connect();
    client.draw(20, 20, XRGB_RED);
    server.focus(Some(1), &mut [&mut client]);
    (server, client)
}

fn menu_at(x: i32, y: i32) -> MenuSpec {
    MenuSpec {
        x,
        y,
        width: 6,
        height: 5,
        grab: true,
    }
}

/// Opens a menu and fills it with `xrgb`. Returns its index in the client.
fn open_menu(
    server: &mut TestServer,
    client: &mut TestClient,
    parent: Parent,
    spec: MenuSpec,
    xrgb: u32,
) -> usize {
    let menu = client.open_menu(parent, spec);
    server.settle(&mut [client]);
    let surface = client.menus[menu].surface.clone();
    client.draw_on(&surface, spec.width, spec.height, xrgb);
    server.settle(&mut [client]);
    menu
}

#[test]
fn menu_is_configured_and_drawn_over_its_window() {
    let (mut server, mut a) = window("menu-drawn");
    open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(3, 4),
        XRGB_BLUE,
    );

    assert_eq!(a.state.menu_configures, [(0, [3, 4, 6, 5])]);
    let image = last_image(&mut server);
    assert_eq!(pixel(&image, 2, 4), RED);
    assert_eq!(pixel(&image, 3, 4), BLUE);
    assert_eq!(pixel(&image, 8, 8), BLUE);
    assert_eq!(pixel(&image, 9, 8), RED);
}

#[test]
fn menu_near_the_edge_is_moved_inside_its_window() {
    let (mut server, mut a) = window("menu-edge");
    open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(18, 17),
        XRGB_BLUE,
    );

    assert_eq!(a.state.menu_configures, [(0, [14, 15, 6, 5])]);
    assert_eq!(pixel(&last_image(&mut server), 19, 19), BLUE);
}

#[test]
fn submenu_is_placed_relative_to_its_menu() {
    let (mut server, mut a) = window("submenu");
    let menu = open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(2, 2),
        XRGB_BLUE,
    );
    let spec = menu_at(4, 3);
    open_menu(&mut server, &mut a, Parent::Menu(menu), spec, XRGB_GREEN);

    let image = last_image(&mut server);
    assert_eq!(pixel(&image, 5, 5), BLUE);
    assert_eq!(pixel(&image, 6, 5), GREEN);
    assert_eq!(pixel(&image, 11, 9), GREEN);
    assert_eq!(pixel(&image, 12, 9), RED);
}

#[test]
fn closed_menu_uncovers_the_window() {
    let (mut server, mut a) = window("menu-closed");
    let menu = open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(0, 0),
        XRGB_BLUE,
    );
    assert_eq!(pixel(&last_image(&mut server), 0, 0), BLUE);

    a.close_menu(menu);
    server.settle(&mut [&mut a]);
    assert_eq!(pixel(&last_image(&mut server), 0, 0), RED);
}

#[test]
fn repositioned_menu_moves() {
    let (mut server, mut a) = window("menu-reposition");
    let menu = open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(0, 0),
        XRGB_BLUE,
    );

    a.reposition_menu(menu, menu_at(10, 10));
    server.settle(&mut [&mut a]);
    a.commit_menu(menu);
    server.settle(&mut [&mut a]);

    assert_eq!(a.state.menu_repositions, [(menu, 7)]);
    let image = last_image(&mut server);
    assert_eq!(pixel(&image, 0, 0), RED);
    assert_eq!(pixel(&image, 10, 10), BLUE);
}

#[test]
fn pointer_reaches_the_menu_and_the_window_around_it() {
    let (mut server, mut a) = window("menu-pointer");
    let menu = open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(3, 4),
        XRGB_BLUE,
    );

    server.server.send_pointer_motion(1, 5.0, 6.0);
    server.settle(&mut [&mut a]);
    assert_eq!(
        a.state.pointer_at,
        Some((a.menu_surface_id(menu), 2.0, 2.0))
    );

    server.server.send_pointer_motion(1, 1.0, 1.0);
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.pointer_at, Some((a.window_surface_id(), 1.0, 1.0)));
}

#[test]
fn menu_holds_the_keyboard_until_it_closes() {
    let (mut server, mut a) = window("menu-keyboard");
    let menu = open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(3, 4),
        XRGB_BLUE,
    );
    assert_eq!(a.state.keyboard_on, Some(a.menu_surface_id(menu)));

    // A click inside the same window focuses the window again. The menu stays in charge.
    server.focus(Some(1), &mut [&mut a]);
    assert_eq!(a.state.keyboard_on, Some(a.menu_surface_id(menu)));

    a.close_menu(menu);
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.keyboard_on, Some(a.window_surface_id()));
}

#[test]
fn leaving_the_window_dismisses_its_menus_from_the_top() {
    let (mut server, mut a) = window("menu-dismiss");
    let spec = menu_at(2, 2);
    let menu = open_menu(&mut server, &mut a, Parent::Window, spec, XRGB_BLUE);
    let submenu = open_menu(&mut server, &mut a, Parent::Menu(menu), spec, XRGB_GREEN);

    server.focus(None, &mut [&mut a]);
    assert_eq!(a.state.menus_dismissed, [submenu, menu]);
    assert_eq!(pixel(&last_image(&mut server), 3, 3), RED);
}

#[test]
fn press_outside_every_surface_dismisses_the_menu() {
    let (mut server, mut a) = window("menu-outside");
    let menu = open_menu(
        &mut server,
        &mut a,
        Parent::Window,
        menu_at(3, 4),
        XRGB_BLUE,
    );
    server.server.send_pointer_motion(1, 50.0, 50.0);
    server.server.send_pointer_button(LEFT_BUTTON, true);
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.menus_dismissed, [menu]);
}

#[test]
fn unfocused_client_cannot_open_a_grabbing_menu() {
    let (mut server, mut a) = window("menu-unfocused");
    let mut b = server.connect();
    b.draw(20, 20, XRGB_RED);
    server.settle(&mut [&mut a, &mut b]);

    let menu = b.open_menu(Parent::Window, menu_at(3, 4));
    server.settle(&mut [&mut a, &mut b]);
    assert_eq!(b.state.menus_dismissed, [menu]);
    assert_eq!(a.state.keyboard_on, Some(a.window_surface_id()));
}

#[test]
fn closing_a_menu_dismisses_the_submenus_left_behind() {
    let (mut server, mut a) = window("menu-orphan");
    let spec = menu_at(2, 2);
    let menu = open_menu(&mut server, &mut a, Parent::Window, spec, XRGB_BLUE);
    let submenu = open_menu(&mut server, &mut a, Parent::Menu(menu), spec, XRGB_GREEN);

    a.close_menu(menu);
    server.settle(&mut [&mut a]);
    assert_eq!(a.state.menus_dismissed, [submenu]);
    assert_eq!(pixel(&last_image(&mut server), 5, 5), RED);
}
