//! The windows of applications: where they are, and the frame around them.

use super::buttons;
use super::colors::{self, Rgb};
use super::frame::{self, framed_size, Glow, Layout};
use super::{picture, GlesDesktop, Picture};
use crate::flat_desktop::NEW_WINDOW;
use crate::galaxy::GalaxyId;
use crate::security::TrustDomain;
use crate::text::{Painting, UiFont};
use crate::wayland::WaylandWindowEvent;
use crate::{menu_bar, taskbar, title_strip};
use smithay::backend::renderer::element::memory::MemoryRenderBufferRenderElement;
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::{Id, Kind};
use smithay::backend::renderer::gles::{GlesError, GlesRenderer};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::utils::{Physical, Rectangle};
use spheradian_core::desktop::{Rect, Size};
use spheradian_core::domain::WindowId;
use std::error::Error;

/// Light of the badge and the seal of a window without the keyboard.
const DIMMED: f32 = 0.78;
/// Width of the seal pattern near the right end of the strip, and of its stripes.
const SEAL: (f32, f32) = (40.0, 4.0);
/// Marks of the painted strip, besides the one of the badge.
const SEAL_LIGHT: u8 = 1;
const SEAL_DARK: u8 = 2;

/// Everything that the strip of a window depends on.
#[derive(Clone, Debug, PartialEq)]
struct Strip {
    /// `None` if the client shows its title and its buttons in a bar of its own.
    title: Option<String>,
    domain: TrustDomain,
    focused: bool,
    width: i32,
    scale: f32,
}

impl Strip {
    fn paint(&self, font: &UiFont) -> Painting {
        let width = usize::try_from(self.width).unwrap_or_default();
        let buttons = match self.title {
            Some(_) => buttons::columns(width, self.scale),
            None => width..width,
        };
        let seal = buttons.start.saturating_sub((SEAL.0 * self.scale) as usize);
        let title = self.title.as_deref().unwrap_or_default();
        let room = (width as f32, (width - seal) as f32);
        let (mut painting, badge) = title_strip::paint(font, title, self.domain, room, self.scale);
        // The badge comes first. The seal and the buttons get the room that it leaves.
        if buttons.start >= badge {
            buttons::paint(&mut painting, buttons.clone(), self.scale);
        }
        let stripe = (SEAL.1 * self.scale).round().max(1.0) as usize;
        for column in seal.max(badge)..buttons.start {
            let dark = (buttons.start - 1 - column) / stripe % 2 == 1;
            let mark = if dark { SEAL_DARK } else { SEAL_LIGHT };
            painting.mark(column..column + 1, 0..painting.height, mark);
        }
        painting
    }

    /// The background and the text colour below a mark. The seal shows no text.
    fn colors(&self, mark: u8) -> (Rgb, Rgb) {
        let light = light(self.focused);
        let domain = colors::domain(self.domain, light);
        let dark = colors::domain(self.domain, light * 0.45);
        match mark {
            0 => (colors::PLATE, colors::INK),
            SEAL_LIGHT => (domain, domain),
            SEAL_DARK => (dark, dark),
            _ => (domain, colors::BADGE_INK),
        }
    }
}

fn light(focused: bool) -> f32 {
    if focused {
        1.0
    } else {
        DIMMED
    }
}

pub struct ClientWindow {
    pub id: u64,
    pub domain: TrustDomain,
    pub workspace: GalaxyId,
    strip: Option<(Strip, Picture)>,
    glow: Option<(Glow, Picture)>,
    /// What Smithay knows the plain parts of the window by, from one frame to the next.
    line: Id,
    backing: Id,
}

impl ClientWindow {
    fn glow_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        outer: Rectangle<i32, Physical>,
        scale: f32,
    ) -> Result<Vec<super::DesktopElement>, GlesError> {
        let domain = self.domain;
        let glow = Glow { domain, scale };
        let painted = match self.glow.take().filter(|(known, _)| *known == glow) {
            Some((_, painted)) => painted,
            None => super::rgba_picture(&glow.pixels(), glow.size(), None),
        };
        let elements = glow.parts(outer).into_iter().map(|part| {
            let element = MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                part.place.loc.to_f64(),
                &painted,
                None,
                Some(part.source),
                Some(part.place.size.to_logical(1)),
                Kind::Unspecified,
            )?;
            Ok(element.into())
        });
        let elements = elements.collect();
        self.glow = Some((glow, painted));
        elements
    }
}

/// The parts of a window, without the content that its client draws.
struct Chrome {
    strip: Option<super::DesktopElement>,
    /// Lies below a client that does not fill its window, so nothing shines through it.
    backing: SolidColorRenderElement,
    line: SolidColorRenderElement,
    /// Lies around the window. Only the window with the keyboard has it.
    glow: Vec<super::DesktopElement>,
}

impl GlesDesktop {
    pub fn window_event(&mut self, event: WaylandWindowEvent) {
        match event {
            WaylandWindowEvent::Created { id, .. } => self.open_window(id),
            WaylandWindowEvent::Destroyed { id } => {
                self.windows.retain(|window| window.id != id);
                self.places.close(WindowId(id));
                self.focus_history.remove(WindowId(id));
                self.forget_pointer_on(id);
                self.focus_front_window();
            }
            WaylandWindowEvent::Rearranged => self.resize_clients(),
            // Only for the `wgpu` scene, which needs its own copy of every picture.
            WaylandWindowEvent::Committed { .. } => {}
            WaylandWindowEvent::DragRequested { id, edges } => self.drag_by_client(id, edges),
        }
    }

    fn open_window(&mut self, id: u64) {
        let screen = self.logical_screen();
        let size = Size {
            width: screen.width * NEW_WINDOW.0,
            height: screen.height * NEW_WINDOW.1,
        };
        let shown = self.front_first();
        self.places.open(WindowId(id), size, &shown);
        self.windows.push(ClientWindow {
            id,
            // Nothing starts applications in a container yet.
            domain: TrustDomain::NoIsolation,
            workspace: self.workspace,
            strip: None,
            glow: None,
            line: Id::new(),
            backing: Id::new(),
        });
        self.focus_history.record_focus(WindowId(id));
        self.focus_front_window();
        self.resize_clients();
    }

    /// A client that cannot draw itself so small gets a larger window, so it is not cut off.
    pub fn grow_windows(&mut self) {
        let mut grown = false;
        for window in &self.windows {
            let (width, height) = self.wayland.min_size(window.id);
            let (width, height) =
                framed_size((width as f32, height as f32), !self.hides_strip(window.id));
            grown |= self
                .places
                .grow(WindowId(window.id), Size { width, height });
        }
        if grown {
            self.resize_clients();
        }
    }

    /// Gives the keyboard to the front window, or to none while the search is open.
    pub fn focus_front_window(&mut self) {
        let front = self.front_first().first().map(|id| id.0);
        let front = front.filter(|_| !self.is_searching());
        self.wayland.focus_window(front);
    }

    /// Fits the windows into the part of the screen between the bars.
    pub fn arrange_windows(&mut self) {
        let screen = self.logical_screen();
        self.places.set_area(Rect {
            x: 0.0,
            y: menu_bar::HEIGHT,
            width: screen.width,
            height: (screen.height - menu_bar::HEIGHT - taskbar::HEIGHT).max(0.0),
        });
        self.resize_clients();
    }

    pub fn resize_clients(&mut self) {
        for window in &self.windows {
            if let Some(Layout { content, .. }) = self.layout(window.id) {
                let size = (content.width.round() as i32, content.height.round() as i32);
                self.wayland.resize_window(window.id, size);
            }
        }
    }

    pub fn place(&self, id: u64) -> Option<Rect> {
        if self.wayland.is_maximized(id) {
            return Some(self.places.area());
        }
        self.places.window(WindowId(id))
    }

    pub fn logical_screen(&self) -> Size {
        let size = self.backend.window_size();
        let scale = self.backend.scale_factor() as f32;
        Size {
            width: size.w as f32 / scale,
            height: size.h as f32 / scale,
        }
    }

    /// The windows of the current workspace, in the order in which they were opened. None while
    /// all are hidden.
    pub fn shown_windows(&self) -> impl Iterator<Item = &ClientWindow> {
        let windows = self.windows.iter();
        windows.filter(|window| !self.locked_down && window.workspace == self.workspace)
    }

    /// The windows of the current workspace, the front one first.
    pub fn front_first(&self) -> Vec<WindowId> {
        let shown: Vec<_> = self.shown_windows().map(|w| WindowId(w.id)).collect();
        self.focus_history.ordered_visible(&shown)
    }

    /// Everything to draw for the windows, the front one first.
    pub fn window_elements(&mut self) -> Result<Vec<super::DesktopElement>, Box<dyn Error>> {
        let scale = self.backend.scale_factor();
        let mut elements = Vec::new();
        for (order, WindowId(id)) in self.front_first().into_iter().enumerate() {
            let focused = order == 0;
            let Some(layout) = self.layout(id) else {
                continue;
            };
            let room = to_pixels(layout.content, scale);
            let title = self.wayland.title(id);
            let title = title.filter(|_| self.wayland.needs_title_bar(id));
            let Some(chrome) = self.chrome((id, focused), title, layout)? else {
                continue;
            };
            let renderer = self.backend.renderer();
            let content = self.wayland.window_elements(renderer, id, room, scale);
            elements.extend(chrome.strip);
            elements.extend(content.into_iter().map(Into::into));
            elements.push(chrome.backing.into());
            elements.push(chrome.line.into());
            elements.extend(chrome.glow);
        }
        Ok(elements)
    }

    fn chrome(
        &mut self,
        (id, focused): (u64, bool),
        title: Option<String>,
        layout: Layout,
    ) -> Result<Option<Chrome>, Box<dyn Error>> {
        let scale = self.backend.scale_factor();
        let (outer, room) = (
            to_pixels(layout.outer, scale),
            to_pixels(layout.content, scale),
        );
        let over = layout
            .strip
            .is_some_and(|strip| strip.y >= layout.content.y);
        let Some(window) = self.windows.iter_mut().find(|window| window.id == id) else {
            return Ok(None);
        };
        let strip = Strip {
            title,
            domain: window.domain,
            focused,
            width: room.size.w,
            scale: scale as f32,
        };
        let painted = match window.strip.take().filter(|(known, _)| *known == strip) {
            Some((_, painted)) => painted,
            None => picture(&strip.paint(&self.font), |mark| strip.colors(mark))?,
        };
        // Right above the content, below the line.
        let above = room.loc.y - i32::try_from(title_strip::height(strip.scale))?;
        let top = if over { room.loc.y } else { above };
        let at = (room.loc.x, top.max(outer.loc.y + 1)).into();
        let element = super::picture_element(self.backend.renderer(), &painted, at)?;
        let glow = if focused {
            window.glow_elements(self.backend.renderer(), outer, strip.scale)?
        } else {
            Vec::new()
        };
        window.strip = Some((strip, painted));
        let solid = |id: &Id, place, color| {
            // The tracker sees a new colour only in a new commit.
            let commit = CommitCounter::from(usize::from(focused));
            let color = colors::solid(color);
            SolidColorRenderElement::new(id.clone(), place, commit, color, Kind::Unspecified)
        };
        Ok(Some(Chrome {
            strip: layout.strip.map(|_| element),
            backing: solid(&window.backing, room, colors::PLATE),
            line: solid(
                &window.line,
                outer,
                frame::line_color(window.domain, focused),
            ),
            glow,
        }))
    }
}

/// The nearest whole pixels. Both edges are rounded, so neighbours neither gap nor overlap.
fn to_pixels(place: Rect, scale: f64) -> Rectangle<i32, Physical> {
    let pixel = |at: f32| (f64::from(at) * scale).round() as i32;
    let (left, top) = (pixel(place.x), pixel(place.y));
    let (right, bottom) = (pixel(place.x + place.width), pixel(place.y + place.height));
    Rectangle::new((left, top).into(), (right - left, bottom - top).into())
}

#[cfg(test)]
mod tests {
    use super::super::frame::StripPlace;
    use super::*;
    use crate::text::load_font;

    fn strip(width: i32) -> (Strip, Painting) {
        painted(width, Some("W".repeat(200)))
    }

    fn painted(width: i32, title: Option<String>) -> (Strip, Painting) {
        let strip = Strip {
            title,
            domain: TrustDomain::UntrustedNet,
            focused: true,
            width,
            scale: 1.0,
        };
        let painting = strip.paint(&load_font().expect("the font"));
        (strip, painting)
    }

    fn marks(painting: &Painting) -> Vec<u8> {
        let (pixels, _) = painting.pixels.as_chunks::<2>();
        let row = pixels.iter().take(painting.width);
        row.map(|[_, mark]| *mark).collect()
    }

    #[test]
    fn seal_lies_between_the_title_and_the_buttons() {
        let (_, painting) = strip(600);
        let marks = marks(&painting);
        assert!(marks[496..536].iter().all(|mark| *mark != 0));
        assert!(marks[536..].iter().all(|mark| *mark == 0));
        assert_eq!(marks[495], 0);
        assert_eq!((marks[535], marks[531]), (SEAL_LIGHT, SEAL_DARK));
    }

    #[test]
    fn title_never_reaches_the_seal_or_the_buttons() {
        let right = |title: &str| painted(600, Some(title.to_string())).1.split(496).1;
        assert!(right("") == right(&"W".repeat(200)));
    }

    #[test]
    fn client_with_its_own_bar_gets_only_the_badge_and_the_seal() {
        let (_, painting) = painted(600, None);
        let marks = marks(&painting);
        assert!(marks[560..].iter().all(|mark| *mark != 0));
        let badge = marks.iter().filter(|mark| **mark == 255).count();
        let (_, right) = painting.split(badge);
        let (right, _) = right.as_chunks::<2>();
        assert!(right.iter().all(|[ink, _]| *ink == 0));
    }

    #[test]
    fn seal_never_covers_the_badge() {
        let badge = |width| {
            let (_, painting) = strip(width);
            marks(&painting).iter().filter(|mark| **mark == 255).count()
        };
        assert_eq!(badge(200), badge(600));
    }

    #[test]
    fn content_leaves_the_frame_free_at_every_scale() {
        let window = Rect {
            x: 10.3,
            y: 40.7,
            width: 333.3,
            height: 222.2,
        };
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let outer = to_pixels(window, scale);
            let room = to_pixels(Layout::new(window, StripPlace::Inside).content, scale);
            assert!(outer.contains_rect(room));
            assert!(room.loc.x > outer.loc.x && room.loc.y - outer.loc.y > 24);
        }
    }
}
