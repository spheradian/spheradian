//! End-to-end tests for who draws the title bar of a window.

use super::client_tests::TestServer;
use super::test_client::TestClient;
use super::title_bars::TitleBars;
use wayland_client::WEnum;
use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use wayland_protocols_misc::server_decoration::client::org_kde_kwin_server_decoration::Mode as KdeMode;

const WINDOW: u64 = 1;

fn open_window(name: &str, title_bars: TitleBars) -> (TestServer, TestClient) {
    let mut server = TestServer::with_title_bars(name, title_bars);
    let mut client = server.connect();
    client.draw(20, 20, 0x00ff_0000);
    server.settle(&mut [&mut client]);
    (server, client)
}

#[test]
fn client_can_leave_its_title_bar_to_the_desktop_and_take_it_back() {
    let (mut server, mut a) = open_window("title-bar", TitleBars::Desktop);
    assert!(!server.server.needs_title_bar(WINDOW));

    let decoration = a.decorate();
    server.settle(&mut [&mut a]);
    assert!(server.server.needs_title_bar(WINDOW));

    decoration.set_mode(Mode::ClientSide);
    server.settle(&mut [&mut a]);
    assert!(!server.server.needs_title_bar(WINDOW));

    decoration.unset_mode();
    server.settle(&mut [&mut a]);
    assert!(server.server.needs_title_bar(WINDOW));
    let modes = [Mode::ServerSide, Mode::ClientSide, Mode::ServerSide];
    assert_eq!(a.state.decoration_modes, modes.map(WEnum::Value));
}

#[test]
fn client_can_leave_its_title_bar_to_the_desktop_like_in_kde() {
    let (mut server, mut a) = open_window("title-bar-kde", TitleBars::Desktop);
    let decoration = a.decorate_like_kde();
    decoration.request_mode(KdeMode::Server);
    server.settle(&mut [&mut a]);
    assert!(server.server.needs_title_bar(WINDOW));

    decoration.request_mode(KdeMode::Client);
    server.settle(&mut [&mut a]);
    assert!(!server.server.needs_title_bar(WINDOW));
}

#[test]
fn desktop_without_buttons_offers_no_title_bars() {
    let (_server, a) = open_window("title-bar-none", TitleBars::Clients);
    assert!(!a.is_offered_title_bars());
}
