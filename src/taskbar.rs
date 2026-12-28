//! The bar at the bottom of the flat desktop: the workspaces, and the open windows of the
//! current one. The charge of the battery is at the end.

use crate::security::TrustDomain;
use crate::text::{text_width, Painting, UiFont};
use spheradian_core::domain::{WindowId, WorkspaceId};
use spheradian_core::workspace::Workspace;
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

/// Marks of the pixels. The lowest bits name the domain whose colour the ink has.
const ACTIVE: u8 = 8;
pub const ACTIVE_LINE: u8 = 16;

/// Where a click on an item leads.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Target {
    Workspace(WorkspaceId),
    Window(WindowId),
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
    pub fn workspace(workspace: &Workspace, active: bool) -> Self {
        Self {
            target: Target::Workspace(workspace.id),
            label: format!("{} {}", workspace.id.0 + 1, workspace.name),
            domain: None,
            active,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    pub items: Vec<Item>,
    /// What the battery says, on a computer that has one.
    pub battery: Option<String>,
    /// Width of the screen in pixels.
    pub width: u32,
    pub scale: f32,
}

impl Content {
    /// Where the room of the battery starts, in pixels. Without one, that is the end of the bar.
    fn battery_start(&self, font: &UiFont) -> f32 {
        let width = self.battery.as_ref().map_or(0.0, |label| {
            text_width(font, label, FONT_SIZE * self.scale) + 2.0 * PADDING * self.scale
        });
        (self.width as f32 - width).max(0.0).floor()
    }

    /// The columns of every item, in pixels. Windows share the room between the workspaces and
    /// the battery.
    pub fn columns(&self, font: &UiFont) -> Vec<Range<f32>> {
        let end = self.battery_start(font);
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
        if let Some(label) = &self.battery {
            let start = self.battery_start(font) + padding;
            painting.text(font, label, start..self.width as f32, size);
        }
        painting
    }
}

/// The number that marks a domain. Zero is no domain.
fn domain_mark(domain: TrustDomain) -> u8 {
    domain as u8 + 1
}

pub fn item_mark(active: bool, domain: Option<TrustDomain>) -> u8 {
    let background = if active { ACTIVE } else { 0 };
    background | domain.map_or(0, domain_mark)
}

/// What a mark says about its pixel.
pub enum Meaning {
    /// The line below an active item.
    Line,
    Item {
        active: bool,
        domain: Option<TrustDomain>,
    },
}

pub fn meaning(mark: u8) -> Meaning {
    if mark & ACTIVE_LINE != 0 {
        return Meaning::Line;
    }
    let named = |domain: &TrustDomain| domain_mark(*domain) == mark & (ACTIVE - 1);
    Meaning::Item {
        active: mark & ACTIVE != 0,
        domain: TrustDomain::ALL.into_iter().find(named),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::load_font;

    fn content(windows: u64, width: u32) -> Content {
        let workspace = |id, active| Item {
            target: Target::Workspace(WorkspaceId(id)),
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
            battery: None,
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
    fn battery_has_its_own_room_at_the_end() {
        let font = load_font().expect("the font");
        let mut content = content(40, 1366);
        content.battery = Some("Battery 82%".to_string());
        let columns = content.columns(&font);
        let start = content.battery_start(&font);
        assert!(start < 1366.0);
        assert!(columns.iter().all(|room| room.end <= start));
        assert_eq!(content.target_at(&columns, start + 1.0), None);
        let (_, right) = content.paint(&font, &columns).split(start as usize);
        assert!(right.iter().any(|ink| *ink > 0));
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
}
