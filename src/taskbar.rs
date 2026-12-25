//! The bar at the bottom of the flat desktop: the workspaces, and the open windows of the
//! current one.

use crate::bar::BarPlace;
use crate::galaxy::{Galaxy, GalaxyId};
use crate::security::TrustDomain;
use crate::text::{text_width, Painting, UiFont};
use crate::{PresentationMode, SpheradianRenderer, WindowId};
use std::ops::Range;

/// Height of the bar in logical pixels.
pub const HEIGHT: f32 = 36.0;
const FONT_SIZE: f32 = 15.0;
/// Space on both sides of the text of an item.
const PADDING: f32 = 12.0;
/// Space between the workspaces and the windows, which are the last items.
const DIVIDER: f32 = 16.0;
const WIDEST_WINDOW: f32 = 220.0;
/// Thickness of the line below an active item.
const LINE: f32 = 3.0;

/// Marks for the shader. The lowest bits name the domain whose colour the ink has.
const ACTIVE: u8 = 8;
pub const ACTIVE_LINE: u8 = 16;

#[cfg(any(test, not(target_arch = "wasm32")))]
const DOMAINS: [TrustDomain; 5] = [
    TrustDomain::DisposableRed,
    TrustDomain::UntrustedNet,
    TrustDomain::IsolatedApp,
    TrustDomain::TrustedWork,
    TrustDomain::CoreVault,
];

/// Where a click on an item leads.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Target {
    Workspace(GalaxyId),
    Window(WindowId),
    /// Only the GLES desktop has a panel for it.
    #[cfg(not(target_arch = "wasm32"))]
    Search,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub target: Target,
    pub label: String,
    /// The trust domain of a window.
    pub domain: Option<TrustDomain>,
    pub active: bool,
}

impl Item {
    pub fn workspace(galaxy: &Galaxy, active: bool) -> Self {
        Self {
            target: Target::Workspace(galaxy.id),
            label: format!("{} {}", galaxy.id + 1, galaxy.name),
            domain: None,
            active,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub items: Vec<Item>,
    /// Width of the screen in pixels.
    pub width: u32,
    pub scale: f32,
}

impl Content {
    /// The columns of every item, in pixels. Windows share the room after the workspaces.
    pub fn columns(&self, font: &UiFont) -> Vec<Range<f32>> {
        let end = self.width as f32;
        let is_window = |item: &&Item| matches!(item.target, Target::Window(_));
        let windows = self.items.iter().filter(is_window).count();
        let workspace_width = |item: &Item| {
            let text = text_width(font, &item.label, FONT_SIZE * self.scale);
            (text + 2.0 * PADDING * self.scale).ceil()
        };
        let workspaces = self.items.iter().filter(|item| !is_window(item));
        let used = workspaces.map(workspace_width).sum::<f32>() + DIVIDER * self.scale;
        let share = ((end - used) / windows.max(1) as f32).floor();
        let window_width = share.clamp(0.0, WIDEST_WINDOW * self.scale);
        let mut at = 0.0;
        let mut after_workspaces = false;
        let columns = self.items.iter().map(|item| {
            let width = if is_window(&item) {
                if !after_workspaces {
                    at += DIVIDER * self.scale;
                    after_workspaces = true;
                }
                window_width
            } else {
                workspace_width(item)
            };
            let start = f32::min(at, end);
            at = f32::min(start + width, end);
            start..at
        });
        columns.collect()
    }

    /// Where a click at this pixel leads, with the columns of the items.
    pub fn target_at(&self, columns: &[Range<f32>], x: f32) -> Option<Target> {
        let index = columns.iter().position(|room| room.contains(&x))?;
        self.items.get(index).map(|item| item.target)
    }

    pub fn paint(&self, font: &UiFont, columns: &[Range<f32>]) -> Painting {
        let mut painting = Painting::new(self.width as f32, HEIGHT * self.scale);
        let (size, padding) = (FONT_SIZE * self.scale, PADDING * self.scale);
        let height = painting.height;
        let line = height.saturating_sub((LINE * self.scale).round() as usize);
        for (item, room) in self.items.iter().zip(columns) {
            let pixels = room.start as usize..room.end as usize;
            let background = item_mark(item.active, None);
            painting.mark(pixels.clone(), 0..height, background);
            let mut start = room.start + padding;
            let end = room.end - padding / 2.0;
            if let Some(domain) = item.domain {
                let motif = domain.motif().to_string();
                let after = painting.text(font, &motif, start..end, size) + padding / 2.0;
                let columns = start as usize..(after as usize).min(pixels.end);
                painting.mark(columns, 0..height, item_mark(item.active, Some(domain)));
                start = after;
            }
            painting.text(font, &item.label, start..end, size);
            if item.active {
                painting.mark(pixels, line..height, ACTIVE_LINE);
            }
        }
        painting
    }
}

/// The number that the shader knows a domain by. Zero is no domain.
fn domain_mark(domain: TrustDomain) -> u8 {
    domain as u8 + 1
}

pub fn item_mark(active: bool, domain: Option<TrustDomain>) -> u8 {
    let background = if active { ACTIVE } else { 0 };
    background | domain.map_or(0, domain_mark)
}

/// What a mark says about its pixel, for a renderer that adds the colours itself.
#[cfg(not(target_arch = "wasm32"))]
pub enum Meaning {
    /// The line below an active item.
    Line,
    Item {
        active: bool,
        domain: Option<TrustDomain>,
    },
}

#[cfg(not(target_arch = "wasm32"))]
pub fn meaning(mark: u8) -> Meaning {
    if mark & ACTIVE_LINE != 0 {
        return Meaning::Line;
    }
    let named = |domain: &TrustDomain| domain_mark(*domain) == mark & (ACTIVE - 1);
    Meaning::Item {
        active: mark & ACTIVE != 0,
        domain: DOMAINS.into_iter().find(named),
    }
}

/// What the bar shows now, if it was painted already.
#[derive(Default)]
pub struct Taskbar {
    shown: Option<Shown>,
}

struct Shown {
    content: Content,
    columns: Vec<Range<f32>>,
    bind_group: wgpu::BindGroup,
}

impl Taskbar {
    pub fn painted(&self) -> Option<&wgpu::BindGroup> {
        self.shown.as_ref().map(|shown| &shown.bind_group)
    }

    fn target_at(&self, x: f32) -> Option<Target> {
        let shown = self.shown.as_ref()?;
        shown.content.target_at(&shown.columns, x)
    }
}

impl SpheradianRenderer {
    pub fn taskbar_place(&self) -> BarPlace {
        let height = (HEIGHT * self.window.scale_factor() as f32).round();
        let height = height.min(self.config.height as f32);
        BarPlace {
            top: self.config.height as f32 - height,
            width: self.config.width as f32,
            height,
        }
    }

    fn taskbar_content(&self) -> Content {
        let workspaces = self.galaxies.iter();
        let workspaces =
            workspaces.map(|galaxy| Item::workspace(galaxy, galaxy.id == self.current_galaxy));
        let windows = self.windows.iter().enumerate();
        let windows = windows
            .filter(|(_, entry)| entry.win.galaxy == self.current_galaxy)
            .map(|(idx, entry)| Item {
                target: Target::Window(WindowId(entry.win.id as u64)),
                label: entry.win.title.clone(),
                domain: Some(entry.win.trust_domain),
                active: self.interaction.focused_window == Some(idx),
            });
        Content {
            items: workspaces.chain(windows).collect(),
            width: self.config.width,
            scale: self.window.scale_factor() as f32,
        }
    }

    /// Paints the bar again if it no longer says the right thing.
    pub fn refresh_taskbar(&mut self) {
        if self.presentation_mode != PresentationMode::Planisphere2D {
            return;
        }
        let content = self.taskbar_content();
        let shown = self.taskbar.shown.as_ref();
        if shown.is_some_and(|shown| shown.content == content) {
            return;
        }
        let columns = content.columns(&self.text_painter.font);
        let painting = content.paint(&self.text_painter.font, &columns);
        let painter = &self.text_painter;
        self.taskbar.shown = Some(Shown {
            bind_group: painter.upload(&self.device, &self.queue, &painting),
            content,
            columns,
        });
    }

    /// Handles a press on one of the bars, and returns whether there was one below the
    /// pointer. The focus stays where it is, unless an item of the taskbar was chosen.
    pub fn press_bar(&mut self, point: (f32, f32), chooses: bool) -> bool {
        if self.presentation_mode != PresentationMode::Planisphere2D {
            return false;
        }
        if !self.taskbar_place().contains(point) {
            return self.menu_bar_place().contains(point);
        }
        match self.taskbar.target_at(point.0).filter(|_| chooses) {
            Some(Target::Workspace(galaxy)) => self.show_workspace(galaxy),
            Some(Target::Window(id)) => {
                let mut windows = self.windows.iter();
                if let Some(idx) = windows.position(|entry| entry.win.id as u64 == id.0) {
                    self.focus_window_by_idx(idx, false);
                }
            }
            _ => {}
        }
        true
    }

    /// Goes to a workspace of the flat desktop and focuses the window used last there.
    fn show_workspace(&mut self, galaxy: GalaxyId) {
        if galaxy == self.current_galaxy {
            return;
        }
        self.set_current_galaxy(galaxy);
        let there = self
            .windows
            .iter()
            .filter(|entry| entry.win.galaxy == galaxy);
        let ids: Vec<_> = there.map(|entry| WindowId(entry.win.id as u64)).collect();
        let last = self.focus_history.ordered_visible(&ids).first().copied();
        let mut windows = self.windows.iter();
        let idx = last.and_then(|id| windows.position(|entry| entry.win.id as u64 == id.0));
        if let Some(idx) = idx {
            self.focus_window_by_idx(idx, false);
        } else {
            self.interaction.focused_window = None;
            #[cfg(not(target_arch = "wasm32"))]
            self.sync_wayland_focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;

    fn content(windows: u64, width: u32) -> Content {
        let workspace = |id, active| Item {
            target: Target::Workspace(id),
            label: format!("{} Prime", id + 1),
            domain: None,
            active,
        };
        let window = |id| Item {
            target: Target::Window(WindowId(id)),
            label: "a long title of an application".to_string(),
            domain: Some(TrustDomain::UntrustedNet),
            active: id == 0,
        };
        let mut items = vec![workspace(0, true), workspace(1, false)];
        items.extend((0..windows).map(window));
        Content {
            items,
            width,
            scale: 1.0,
        }
    }

    #[test]
    fn items_never_overlap_or_leave_the_screen() {
        let font = load_font().expect("the font");
        for (windows, width) in [(0, 1366), (1, 1366), (40, 1366), (5, 300), (3, 10)] {
            let columns = content(windows, width).columns(&font);
            assert_eq!(columns.len(), windows as usize + 2);
            for pair in columns.windows(2) {
                assert!(pair[0].end <= pair[1].start, "{pair:?}");
            }
            let end = columns.last().expect("an item").end;
            assert!(end <= width as f32, "{end} is not on the screen");
        }
    }

    #[test]
    fn window_items_are_as_wide_as_there_is_room() {
        let font = load_font().expect("the font");
        let width = |windows| {
            let columns = content(windows, 1366).columns(&font);
            columns[2].end - columns[2].start
        };
        assert_eq!(width(1), WIDEST_WINDOW);
        assert!(width(20) < WIDEST_WINDOW);
        assert!(width(20) > 20.0);
    }

    #[test]
    fn active_items_have_a_line_and_text_stays_in_its_item() {
        let font = load_font().expect("the font");
        let content = content(2, 1366);
        let columns = content.columns(&font);
        let painting = content.paint(&font, &columns);
        let last_row = painting.width * (painting.height - 1);
        let mark = |room: &Range<f32>| painting.pixels[(last_row + room.start as usize) * 2 + 1];
        let active: Vec<_> = columns
            .iter()
            .map(|room| mark(room) == ACTIVE_LINE)
            .collect();
        assert_eq!(active, [true, false, true, false]);
        let edge = columns[2].end as usize - 2;
        let inks = (0..painting.height).map(|y| painting.pixels[(y * painting.width + edge) * 2]);
        assert_eq!(
            inks.max(),
            Some(0),
            "a long title is cut before the next item"
        );
    }

    #[test]
    fn shader_knows_the_domains_by_the_same_colours() {
        let shader = include_str!("shader.wgsl");
        for domain in DOMAINS {
            let [r, g, b] = domain.border_color_rgb();
            let mark = domain_mark(domain);
            let line = format!("case {mark}u: {{ return vec3<f32>({r:.2}, {g:.2}, {b:.2}); }}");
            assert!(shader.contains(&line), "shader.wgsl lacks `{line}`");
        }
    }
}
