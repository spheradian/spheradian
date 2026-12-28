//! The bar at the bottom, and the workspaces that it switches between.

use super::colors::{self, Rgb};
use super::{picture, picture_element, DesktopElement, GlesDesktop, Picture};
use crate::battery::Battery;
use crate::taskbar::{self, Content, Item, Meaning, Target};
use spheradian_core::domain::{WindowId, WorkspaceId};
use std::error::Error;
use std::iter;
use std::ops::Range;

/// What the bar shows now, and where its items are.
pub struct Shown {
    content: Content,
    columns: Vec<Range<f32>>,
    picture: Picture,
}

/// The background and the text colour below a mark.
pub fn mark_colors(mark: u8) -> (Rgb, Rgb) {
    let (active, domain) = match taskbar::meaning(mark) {
        Meaning::Line => return (colors::ACCENT, colors::ACCENT),
        Meaning::Item { active, domain } => (active, domain),
    };
    let background = if active {
        colors::ACTIVE
    } else {
        colors::PLATE
    };
    (
        background,
        domain.map_or(colors::INK, |domain| colors::domain(domain, 1.0)),
    )
}

impl GlesDesktop {
    fn taskbar_content(&self) -> Result<Content, Box<dyn Error>> {
        let front = self.front_first().first().copied();
        let search = Item {
            target: Target::Search,
            label: "Search".to_string(),
            domain: None,
            active: self.is_searching() && !self.is_in_menu(),
        };
        let workspaces = self
            .workspaces
            .iter()
            .map(|workspace| Item::workspace(workspace, workspace.id == self.workspace));
        let windows = self.shown_windows().map(|window| Item {
            target: Target::Window(WindowId(window.id)),
            label: self.wayland.title(window.id).unwrap_or_default(),
            domain: Some(window.domain),
            active: front == Some(WindowId(window.id)),
        });
        Ok(Content {
            items: iter::once(search)
                .chain(workspaces)
                .chain(windows)
                .collect(),
            battery: self.battery.map(Battery::label),
            width: u32::try_from(self.backend.window_size().w)?,
            scale: self.backend.scale_factor() as f32,
        })
    }

    /// The bar, painted again if it no longer says the right thing.
    pub fn taskbar_element(&mut self) -> Result<DesktopElement, Box<dyn Error>> {
        let content = self.taskbar_content()?;
        let known = self.taskbar.take();
        let shown = match known.filter(|shown| shown.content == content) {
            Some(shown) => shown,
            None => {
                let columns = content.columns(&self.font);
                let painting = content.paint(&self.font, &columns);
                Shown {
                    picture: picture(&painting, mark_colors)?,
                    content,
                    columns,
                }
            }
        };
        let height = (taskbar::HEIGHT * shown.content.scale).round() as i32;
        let at = (0, self.backend.window_size().h - height).into();
        let element = picture_element(self.backend.renderer(), &shown.picture, at)?;
        self.taskbar = Some(shown);
        Ok(element)
    }

    /// Goes where the item at this point of the bar leads, in logical pixels.
    pub fn press_taskbar(&mut self, x: f32) {
        let Some(shown) = &self.taskbar else {
            return;
        };
        let x = x * shown.content.scale;
        match shown.content.target_at(&shown.columns, x) {
            Some(Target::Workspace(workspace)) => self.show_workspace(workspace),
            Some(Target::Window(id)) => {
                self.focus_history.record_focus(id);
                self.focus_front_window();
            }
            Some(Target::Search) => self.toggle_search(),
            None => {}
        }
        self.changed = true;
    }

    /// Shows the windows of a workspace. The one used last there gets the keyboard.
    pub fn show_workspace(&mut self, workspace: WorkspaceId) {
        self.workspace = workspace;
        self.focus_front_window();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::security::TrustDomain;

    #[test]
    fn every_mark_has_its_colours() {
        let domain = TrustDomain::UntrustedNet;
        let item = |active, domain| mark_colors(taskbar::item_mark(active, domain));
        assert_eq!(item(false, None), (colors::PLATE, colors::INK));
        assert_eq!(item(true, None), (colors::ACTIVE, colors::INK));
        let ink = colors::domain(domain, 1.0);
        assert_eq!(item(true, Some(domain)), (colors::ACTIVE, ink));
        let line = mark_colors(taskbar::ACTIVE_LINE);
        assert_eq!(line, (colors::ACCENT, colors::ACCENT));
    }
}
