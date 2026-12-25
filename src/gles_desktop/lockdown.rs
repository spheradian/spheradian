//! Hides the windows of all applications from people who look at the screen, and empties the
//! clipboard. It is no screen lock: anybody at the keyboard can show the windows again.

use super::GlesDesktop;
use spheradian_core::search::{SearchItem, SearchKind};

/// The command that hides the windows or shows them again.
pub const COMMAND: &str = "toggle_lockdown";

/// The command in the search.
pub fn command_item(locked_down: bool) -> SearchItem {
    let title = if locked_down {
        "Show all windows"
    } else {
        "Hide all windows"
    };
    SearchItem {
        kind: SearchKind::Command(COMMAND),
        title: title.to_string(),
        subtitle: "Command".to_string(),
        keywords: vec!["lockdown".to_string(), "security".to_string()],
    }
}

/// What the menu bar says about the workspace.
fn label(workspace: &str, locked_down: bool) -> String {
    if locked_down {
        return "Windows hidden: Alt+Space, \"Show all windows\"".to_string();
    }
    workspace.to_string()
}

impl GlesDesktop {
    pub fn toggle_lockdown(&mut self) {
        self.locked_down = !self.locked_down;
        self.changed = true;
        // The keyboard comes first, because only the client that has it can fill the clipboard.
        self.focus_front_window();
        if self.locked_down {
            self.wayland.clear_clipboard();
            self.wayland.dismiss_menus();
            self.end_drag();
            // A client that holds the pointer would keep it until the button is up.
            for id in self
                .windows
                .iter()
                .map(|window| window.id)
                .collect::<Vec<_>>()
            {
                self.forget_pointer_on(id);
            }
            self.wayland.take_pointer();
        }
        self.point_at_client();
    }

    pub fn menu_bar_label(&self) -> String {
        let workspace = self.workspaces.get(self.workspace.0);
        let name = workspace.map_or("", |workspace| &workspace.name);
        label(name, self.locked_down)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spheradian_core::search::UniversalSearchIndex;

    #[test]
    fn command_says_what_it_does_next_and_is_found_by_its_usual_name() {
        for (locked_down, title) in [(false, "Hide all windows"), (true, "Show all windows")] {
            let mut index = UniversalSearchIndex::new();
            index.add(command_item(locked_down));
            for query in ["lockdown", title] {
                let titles = index
                    .query(query, 1)
                    .into_iter()
                    .map(|found| found.item.title);
                assert_eq!(titles.collect::<Vec<_>>(), [title], "{query}");
            }
        }
    }

    #[test]
    fn menu_bar_says_how_to_show_the_windows_again() {
        assert_eq!(label("Prime", false), "Prime");
        assert!(label("Prime", true).contains(&command_item(true).title));
    }
}
