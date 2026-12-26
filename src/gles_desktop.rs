//! The fixed desktop, drawn with Smithay's GLES renderer in a window of the host.
//!
//! Nothing is drawn while nothing changes.

mod applications;
mod buttons;
mod colors;
mod cursor;
mod drag;
mod frame;
mod hit;
mod input;
mod lockdown;
mod search;
mod search_panel;
mod settings;
mod settings_menu;
mod strip_reveal;
mod switcher;
mod taskbar;
mod window_keys;
mod windows;

use crate::battery::Battery;
use crate::menu_bar::{self, local_clock};
use crate::text::{load_font, Painting, UiFont};
use crate::wayland::elements::ClientElement;
use crate::wayland::WaylandServer;
use colors::Rgb;
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::memory::{
    MemoryRenderBuffer, MemoryRenderBufferRenderElement,
};
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::{render_elements, Kind};
use smithay::backend::renderer::gles::{GlesError, GlesRenderer};
use smithay::backend::winit::{self, WinitEvent, WinitGraphicsBackend};
use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{EventLoop, Interest, Mode, PostAction};
use smithay::reexports::winit::dpi::PhysicalSize;
use smithay::reexports::winit::window::Window;
use smithay::utils::{Buffer, Physical, Point, Rectangle, Size, Transform};
use spheradian_core::desktop::Desktop;
use spheradian_core::domain::WorkspaceId;
use spheradian_core::focus::FocusHistory;
use spheradian_core::workspace::{self, Workspace, FIRST_WORKSPACE};
use std::error::Error;
use std::time::{Duration, Instant};
use windows::ClientWindow;

/// Shortest time between two frames (about 60 Hz). Clients draw after every frame, so without
/// it they would keep each other and the desktop busy.
const FRAME_INTERVAL: Duration = Duration::from_millis(16);

type Picture = MemoryRenderBuffer;

render_elements! {
    /// Everything that the desktop is made of. All of it is measured in pixels.
    DesktopElement<=GlesRenderer>;
    Client=ClientElement,
    Picture=MemoryRenderBufferRenderElement<GlesRenderer>,
    Solid=SolidColorRenderElement,
}

/// Opens the desktop and runs it until its window is closed.
pub fn run(spawn_command: Option<&str>) -> Result<(), Box<dyn Error>> {
    let attributes = Window::default_attributes()
        .with_title("Spheradian")
        .with_inner_size(PhysicalSize::new(1366, 840));
    let (backend, host) = winit::init_from_attributes::<GlesRenderer>(attributes)?;
    let mut desktop = GlesDesktop {
        tracker: tracker(backend.window_size()),
        backend,
        wayland: WaylandServer::start()?,
        font: load_font()?,
        workspaces: workspace::first_session(),
        workspace: FIRST_WORKSPACE,
        menu_bar: None,
        taskbar: None,
        battery: Battery::read(),
        windows: Vec::new(),
        places: Desktop::default(),
        focus_history: FocusHistory::new(),
        pointer: input::Pointer::default(),
        cursor: cursor::Cursor::default(),
        switcher: switcher::Switcher::default(),
        window_keys: window_keys::WindowKeys::default(),
        search: search::Search::default(),
        reveal: strip_reveal::Reveal::default(),
        settings: settings::Settings::load(),
        locked_down: false,
        last_frame: None,
        changed: true,
        closed: false,
    };
    desktop.arrange_windows();
    if let Some(command) = spawn_command {
        desktop.wayland.spawn(command);
    }

    let mut event_loop = EventLoop::<GlesDesktop>::try_new()?;
    let handle = event_loop.handle();
    handle.insert_source(host, |event, (), desktop| desktop.host_event(&event))?;
    for source in desktop.wayland.wake_sources()? {
        let readable = Generic::new(source, Interest::READ, Mode::Level);
        handle.insert_source(readable, |_, _, desktop| {
            desktop.serve_clients();
            Ok(PostAction::Continue)
        })?;
    }
    handle.insert_source(
        Timer::from_duration(until_next_minute()),
        |_, (), desktop| {
            desktop.battery = Battery::read();
            desktop.changed = true;
            TimeoutAction::ToDuration(until_next_minute())
        },
    )?;
    while !desktop.closed {
        let now = Instant::now();
        desktop.update_strips(now);
        let frame = desktop.draw_if_due()?;
        let strip = desktop.reveal.next_change(now);
        event_loop.dispatch(frame.into_iter().chain(strip).min(), &mut desktop)?;
    }
    Ok(())
}

/// Time until the clock shows something else.
fn until_next_minute() -> Duration {
    let second = jiff::ZonedDateTime::now().second().unsigned_abs();
    Duration::from_secs(60_u64.saturating_sub(second.into()).max(1))
}

/// Finds out which parts of the screen changed.
fn tracker(screen: Size<i32, Physical>) -> OutputDamageTracker {
    // Pictures start at the top and the window system's buffer starts at the bottom.
    OutputDamageTracker::new(screen, 1.0, Transform::Flipped180)
}

struct GlesDesktop {
    backend: WinitGraphicsBackend<GlesRenderer>,
    tracker: OutputDamageTracker,
    wayland: WaylandServer,
    font: UiFont,
    workspaces: Vec<Workspace>,
    /// The workspace whose windows are on the screen.
    workspace: WorkspaceId,
    /// What the menu bar shows, and its picture.
    menu_bar: Option<(menu_bar::Content, Picture)>,
    taskbar: Option<taskbar::Shown>,
    /// The charge, read again every minute.
    battery: Option<Battery>,
    windows: Vec<ClientWindow>,
    places: Desktop,
    focus_history: FocusHistory,
    pointer: input::Pointer,
    cursor: cursor::Cursor,
    switcher: switcher::Switcher,
    window_keys: window_keys::WindowKeys,
    search: search::Search,
    reveal: strip_reveal::Reveal,
    settings: settings::Settings,
    /// Whether the windows of all applications are hidden.
    locked_down: bool,
    last_frame: Option<Instant>,
    /// Whether something happened that the screen may have to show.
    changed: bool,
    closed: bool,
}

impl GlesDesktop {
    fn host_event(&mut self, event: &WinitEvent) {
        match event {
            WinitEvent::Resized { size, .. } => {
                self.tracker = tracker(*size);
                self.arrange_windows();
                self.changed = true;
            }
            WinitEvent::Redraw => {
                // The host may have lost the picture, so all of it is drawn again.
                self.tracker = tracker(self.backend.window_size());
                self.changed = true;
            }
            WinitEvent::CloseRequested => self.closed = true,
            // The host keeps the releases to itself while another window has the keyboard.
            WinitEvent::Focus(false) => {
                self.wayland.release_keys();
                self.end_switch();
                self.reveal.by_key = false;
                self.forget_kept_keys();
                self.end_drag();
            }
            WinitEvent::Focus(true) => {}
            WinitEvent::Input(event) => self.input(event),
        }
    }

    fn serve_clients(&mut self) {
        for event in self.wayland.dispatch() {
            self.window_event(event);
        }
        self.grow_windows();
        // A client may have changed its mind about who draws its title bar.
        self.resize_clients();
        self.update_cursor();
        self.changed = true;
    }

    /// Draws if something changed. If the last frame is too recent, returns how long to wait.
    fn draw_if_due(&mut self) -> Result<Option<Duration>, Box<dyn Error>> {
        if !self.changed {
            return Ok(None);
        }
        let since_last = self.last_frame.map(|last| last.elapsed());
        let wait = since_last.and_then(|since| FRAME_INTERVAL.checked_sub(since));
        if wait.is_some_and(|wait| !wait.is_zero()) {
            return Ok(wait);
        }
        self.update_drag();
        self.changed = false;
        self.last_frame = Some(Instant::now());
        self.draw()?;
        self.wayland.frame_shown();
        Ok(None)
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        if self.backend.window_size().is_empty() {
            return Ok(());
        }
        // The front one comes first.
        let mut elements = Vec::from_iter(self.cursor_element()?);
        elements.extend(self.search_element()?);
        elements.push(self.menu_bar_element()?);
        elements.push(self.taskbar_element()?);
        elements.extend(self.window_elements()?);
        let age = self.backend.buffer_age().unwrap_or(0);
        let damage = {
            let (renderer, mut target) = self.backend.bind()?;
            let background = colors::solid(colors::BACKGROUND);
            let tracker = &mut self.tracker;
            let result =
                tracker.render_output(renderer, &mut target, age, &elements, background)?;
            result.damage.cloned()
        };
        if let Some(damage) = damage {
            self.backend.submit(Some(&damage))?;
        }
        Ok(())
    }

    /// The menu bar, painted again if it no longer says the right thing.
    fn menu_bar_element(&mut self) -> Result<DesktopElement, Box<dyn Error>> {
        let content = menu_bar::Content {
            workspace: self.menu_bar_label(),
            badge: self.badge_of_hidden_strip(),
            settings: Some("Settings"),
            clock: local_clock(),
            width: u32::try_from(self.backend.window_size().w)?,
            scale: self.backend.scale_factor() as f32,
        };
        let painted = match self.menu_bar.take().filter(|(known, _)| *known == content) {
            Some((_, painted)) => painted,
            None => picture(&menu_bar::paint(&self.font, &content), taskbar::mark_colors)?,
        };
        let element = picture_element(self.backend.renderer(), &painted, Point::default())?;
        self.menu_bar = Some((content, painted));
        Ok(element)
    }

    /// Opens the settings if they are at this point of the menu bar, in logical pixels.
    fn press_menu_bar(&mut self, x: f32) {
        let settings = self.menu_bar.as_ref().map(|(content, _)| {
            let place = menu_bar::settings_place(&self.font, content);
            place.contains(&(x * content.scale))
        });
        if settings == Some(true) {
            self.open_settings();
        }
    }
}

fn picture(
    painting: &Painting,
    colors: impl Fn(u8) -> (Rgb, Rgb),
) -> Result<Picture, Box<dyn Error>> {
    let width = i32::try_from(painting.width)?;
    let size = Size::<i32, Buffer>::from((width, i32::try_from(painting.height)?));
    let opaque = vec![Rectangle::from_size(size)];
    Ok(rgba_picture(&painting.rgba(colors), size, Some(opaque)))
}

fn rgba_picture(
    pixels: &[u8],
    size: Size<i32, Buffer>,
    opaque: Option<Vec<Rectangle<i32, Buffer>>>,
) -> Picture {
    let format = Fourcc::Abgr8888;
    MemoryRenderBuffer::from_slice(pixels, format, size, 1, Transform::Normal, opaque)
}

fn picture_element(
    renderer: &mut GlesRenderer,
    picture: &Picture,
    at: Point<i32, Physical>,
) -> Result<DesktopElement, GlesError> {
    let element = MemoryRenderBufferRenderElement::from_buffer(
        renderer,
        at.to_f64(),
        picture,
        None,
        None,
        None,
        Kind::Unspecified,
    )?;
    Ok(element.into())
}
