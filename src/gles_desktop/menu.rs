//! The menu at the start of the menu bar: what can be done with the window in use, and with the
//! desktop. It opens in the panel of the search, so typing finds an action in it too.

use super::buttons::Button;
use super::{lockdown, settings_menu, GlesDesktop};
use spheradian_core::search::{SearchItem, SearchKind};

/// The label in the menu bar.
pub const LABEL: &str = "Menu";
const MAXIMIZE: &str = "menu_maximize";
const CLOSE: &str = "menu_close";

/// The window that has the keyboard, for the menu.
#[derive(Copy, Clone, Debug)]
struct FrontWindow {
    maximized: bool,
}

/// The actions from the first to the last.
fn items(window: Option<FrontWindow>, locked_down: bool) -> Vec<SearchItem> {
    let action = |command, title: &str, keys: &str| SearchItem {
        kind: SearchKind::Command(command),
        title: title.to_string(),
        subtitle: keys.to_string(),
        keywords: Vec::new(),
    };
    let mut items = Vec::new();
    if let Some(window) = window {
        let maximize = if window.maximized {
            "Restore the window"
        } else {
            "Maximize the window"
        };
        items.push(action(MAXIMIZE, maximize, "Alt+F10"));
        items.push(action(CLOSE, "Close the window", "Alt+F4"));
    }
    let desktop = [
        lockdown::command_item(locked_down),
        settings_menu::command_item(),
    ];
    // The notes hold keys here, and these two have none.
    items.extend(desktop.map(|item| SearchItem {
        subtitle: String::new(),
        ..item
    }));
    items
}

fn window_action(command: &str) -> Option<Button> {
    match command {
        MAXIMIZE => Some(Button::Maximize),
        CLOSE => Some(Button::Close),
        _ => None,
    }
}

impl GlesDesktop {
    pub fn menu_items(&self) -> Vec<SearchItem> {
        let front = self.front_first().first().copied();
        let window = front.map(|id| FrontWindow {
            maximized: self.wayland.is_maximized(id.0),
        });
        items(window, self.locked_down)
    }

    /// Does what the menu says with the window in use. Returns whether the command is one of
    /// these.
    pub fn act_from_menu(&mut self, command: &str) -> bool {
        let Some(action) = window_action(command) else {
            return false;
        };
        self.act_on_front_window(action);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(window: Option<FrontWindow>, locked_down: bool) -> Vec<String> {
        let items = items(window, locked_down).into_iter();
        items.map(|item| item.title).collect()
    }

    #[test]
    fn menu_has_the_actions_of_the_window_only_with_a_window() {
        let window = |maximized| Some(FrontWindow { maximized });
        let all = [
            "Maximize the window",
            "Close the window",
            "Hide all windows",
            "Settings",
        ];
        assert_eq!(titles(window(false), false), all);
        assert_eq!(titles(window(true), false)[0], "Restore the window");
        assert_eq!(titles(None, true), ["Show all windows", "Settings"]);
    }

    #[test]
    fn every_action_is_known() {
        for item in items(Some(FrontWindow { maximized: false }), false) {
            let SearchKind::Command(command) = item.kind else {
                panic!("{} is no command", item.title);
            };
            let of_desktop = [lockdown::COMMAND, settings_menu::COMMAND].contains(&command);
            assert_ne!(window_action(command).is_some(), of_desktop, "{command}");
        }
    }
}
