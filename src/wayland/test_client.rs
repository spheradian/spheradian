//! A minimal Wayland client for testing the server end to end.

use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{delegate_noop, Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

#[derive(Default)]
pub struct State {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    seat: Option<wl_seat::WlSeat>,
    pub frames_done: u32,
    pub button_times: Vec<u32>,
}

pub struct TestClient {
    queue: EventQueue<State>,
    conn: Connection,
    surface: wl_surface::WlSurface,
    pub state: State,
}

impl TestClient {
    /// Connects and maps a toplevel. `pump` must run the server.
    pub fn connect(stream: UnixStream, pump: &mut dyn FnMut()) -> Self {
        let conn = Connection::from_socket(stream).expect("client connection");
        let mut queue = conn.new_event_queue();
        let qh = queue.handle();
        let _registry = conn.display().get_registry(&qh, ());
        let mut state = State::default();
        settle(&conn, &mut queue, &mut state, pump);

        let seat = state.seat.clone().expect("wl_seat");
        let _pointer = seat.get_pointer(&qh, ());
        let surface = state
            .compositor
            .as_ref()
            .expect("wl_compositor")
            .create_surface(&qh, ());
        let xdg = state
            .wm_base
            .as_ref()
            .expect("xdg_wm_base")
            .get_xdg_surface(&surface, &qh, ());
        let _toplevel = xdg.get_toplevel(&qh, ());
        surface.commit();
        settle(&conn, &mut queue, &mut state, pump);
        Self {
            queue,
            conn,
            surface,
            state,
        }
    }

    pub fn settle(&mut self, pump: &mut dyn FnMut()) {
        settle(&self.conn, &mut self.queue, &mut self.state, pump);
    }

    /// Attaches a solid `width` x `height` buffer and asks for a frame callback.
    pub fn draw(&mut self, width: i32, height: i32, xrgb: u32) {
        let qh = self.queue.handle();
        let len = width * height * 4;
        let path = std::env::temp_dir().join(format!(
            "spheradian-test-shm-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .expect("shm file");
        std::fs::remove_file(&path).expect("unlink shm file");
        file.write_all(&xrgb.to_ne_bytes().repeat((width * height) as usize))
            .expect("fill shm file");
        let shm = self.state.shm.as_ref().expect("wl_shm");
        let pool = shm.create_pool(file.as_fd(), len, &qh, ());
        let buffer = pool.create_buffer(
            0,
            width,
            height,
            width * 4,
            wl_shm::Format::Xrgb8888,
            &qh,
            (),
        );
        self.surface.attach(Some(&buffer), 0, 0);
        self.surface.damage_buffer(0, 0, width, height);
        self.surface.frame(&qh, ());
        self.surface.commit();
    }
}

/// Exchanges messages with the server until both sides are quiet.
fn settle(
    conn: &Connection,
    queue: &mut EventQueue<State>,
    state: &mut State,
    pump: &mut dyn FnMut(),
) {
    for _ in 0..4 {
        conn.flush().expect("flush");
        pump();
        if let Some(guard) = queue.prepare_read() {
            // `WouldBlock` only means that the server had nothing to say.
            let _ = guard.read();
        }
        queue.dispatch_pending(state).expect("dispatch");
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        let wl_registry::Event::Global {
            name, interface, ..
        } = event
        else {
            return;
        };
        match interface.as_str() {
            "wl_compositor" => state.compositor = Some(registry.bind(name, 4, qh, ())),
            "wl_shm" => state.shm = Some(registry.bind(name, 1, qh, ())),
            "xdg_wm_base" => state.wm_base = Some(registry.bind(name, 1, qh, ())),
            "wl_seat" => state.seat = Some(registry.bind(name, 5, qh, ())),
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_pointer::Event::Button { time, .. } = event {
            state.button_times.push(time);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for State {
    fn event(
        _: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for State {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.frames_done += 1;
        }
    }
}

delegate_noop!(State: wl_compositor::WlCompositor);
delegate_noop!(State: wl_shm_pool::WlShmPool);
delegate_noop!(State: ignore wl_shm::WlShm);
delegate_noop!(State: ignore wl_seat::WlSeat);
delegate_noop!(State: ignore wl_surface::WlSurface);
delegate_noop!(State: ignore wl_buffer::WlBuffer);
delegate_noop!(State: ignore xdg_wm_base::XdgWmBase);
delegate_noop!(State: ignore xdg_toplevel::XdgToplevel);
