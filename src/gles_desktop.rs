//! The fixed desktop, drawn with Smithay's GLES renderer in a window of the host.
//!
//! It is behind `--renderer=gles` until it can do what the flat mode of the `wgpu` scene does.
//! Nothing is drawn while nothing changes.

use crate::galaxy::{demo_universe, PRIME_GALAXY};
use crate::menu_bar::{self, local_clock};
use crate::text::{load_font, Painting, UiFont};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::gles::{GlesRenderer, GlesTexture};
use smithay::backend::renderer::{Color32F, Frame, ImportMem, Renderer};
use smithay::backend::winit::{self, WinitEvent, WinitGraphicsBackend};
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::EventLoop;
use smithay::reexports::winit::dpi::PhysicalSize;
use smithay::reexports::winit::window::Window;
use smithay::utils::{Physical, Point, Rectangle, Transform};
use std::error::Error;
use std::time::Duration;

const BACKGROUND: [u8; 3] = [0x05, 0x08, 0x10];
const PLATE: [u8; 3] = [0x14, 0x1B, 0x2D];
const INK: [u8; 3] = [0xE8, 0xED, 0xF5];

/// Opens the desktop and runs it until its window is closed.
pub fn run() -> Result<(), Box<dyn Error>> {
    let attributes = Window::default_attributes()
        .with_title("Spheradian")
        .with_inner_size(PhysicalSize::new(1366, 840));
    let (backend, host) = winit::init_from_attributes::<GlesRenderer>(attributes)?;
    let mut desktop = GlesDesktop {
        backend,
        font: load_font()?,
        workspace: demo_universe()
            .get(PRIME_GALAXY)
            .map_or_else(String::new, |g| g.name.clone()),
        menu_bar: None,
        changed: true,
        closed: false,
    };

    let mut event_loop = EventLoop::<GlesDesktop>::try_new()?;
    let handle = event_loop.handle();
    handle.insert_source(host, |event, (), desktop| desktop.host_event(&event))?;
    handle.insert_source(
        Timer::from_duration(until_next_minute()),
        |_, (), desktop| {
            desktop.changed = true;
            TimeoutAction::ToDuration(until_next_minute())
        },
    )?;
    while !desktop.closed {
        if std::mem::take(&mut desktop.changed) {
            desktop.draw()?;
        }
        event_loop.dispatch(None, &mut desktop)?;
    }
    Ok(())
}

/// Time until the clock shows something else.
fn until_next_minute() -> Duration {
    let second = jiff::ZonedDateTime::now().second().unsigned_abs();
    Duration::from_secs(60_u64.saturating_sub(second.into()).max(1))
}

struct GlesDesktop {
    backend: WinitGraphicsBackend<GlesRenderer>,
    font: UiFont,
    workspace: String,
    /// What the menu bar shows, and its picture on the GPU.
    menu_bar: Option<(menu_bar::Content, GlesTexture)>,
    /// Whether the screen has to be drawn again.
    changed: bool,
    closed: bool,
}

impl GlesDesktop {
    fn host_event(&mut self, event: &WinitEvent) {
        match event {
            WinitEvent::Resized { .. } | WinitEvent::Redraw => self.changed = true,
            WinitEvent::CloseRequested => self.closed = true,
            WinitEvent::Focus(_) | WinitEvent::Input(_) => {}
        }
    }

    /// Paints the menu bar again if it no longer says the right thing.
    fn refresh_menu_bar(&mut self) -> Result<(), Box<dyn Error>> {
        let content = menu_bar::Content {
            workspace: self.workspace.clone(),
            clock: local_clock(),
            width: u32::try_from(self.backend.window_size().w)?,
            scale: self.backend.scale_factor() as f32,
        };
        let shown = self.menu_bar.as_ref();
        if shown.is_none_or(|(shown, _)| *shown != content) {
            let painting = menu_bar::paint(&self.font, &content);
            let texture = upload(self.backend.renderer(), &painting)?;
            self.menu_bar = Some((content, texture));
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let size = self.backend.window_size();
        if size.is_empty() {
            return Ok(());
        }
        self.refresh_menu_bar()?;
        let (renderer, mut target) = self.backend.bind()?;
        // Pictures start at the top and the window system's buffer starts at the bottom.
        let mut frame = renderer.render(&mut target, size, Transform::Flipped180)?;
        frame.clear(color(BACKGROUND), &[Rectangle::from_size(size)])?;
        if let Some((_, texture)) = &self.menu_bar {
            let at = Point::<i32, Physical>::default();
            let all = [Rectangle::from_size(size)];
            frame.render_texture_at(texture, at, 1, 1.0, Transform::Normal, &all, &all, 1.0)?;
        }
        // The host shows the picture when it is ready, so nothing has to wait for it here.
        drop(frame.finish()?);
        drop(target);
        self.backend.submit(None)?;
        Ok(())
    }
}

fn upload(renderer: &mut GlesRenderer, painting: &Painting) -> Result<GlesTexture, Box<dyn Error>> {
    let size = (
        i32::try_from(painting.width)?,
        i32::try_from(painting.height)?,
    );
    let pixels = painting.rgba(|_| (PLATE, INK));
    Ok(renderer.import_memory(&pixels, Fourcc::Abgr8888, size.into(), false)?)
}

fn color([r, g, b]: [u8; 3]) -> Color32F {
    let part = |channel| f32::from(channel) / 255.0;
    Color32F::new(part(r), part(g), part(b), 1.0)
}
