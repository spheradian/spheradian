//! The settings in the panel of the search. Choosing one changes it at once.

use super::settings::{Settings, TitleStrips};
use super::GlesDesktop;
use spheradian_core::search::{SearchItem, SearchKind};

/// The command that opens the settings, and the ones that the settings consist of.
pub const COMMAND: &str = "settings";
const TITLE_STRIPS: &str = "settings_title_strips";
const DEFAULTS: &str = "settings_defaults";

fn item(command: &'static str, title: &str, note: &str, keywords: &[&str]) -> SearchItem {
    SearchItem {
        kind: SearchKind::Command(command),
        title: title.to_string(),
        subtitle: note.to_string(),
        keywords: keywords.iter().map(ToString::to_string).collect(),
    }
}

/// The command in the search.
pub fn command_item() -> SearchItem {
    let keywords = ["preferences", "options", "customize"];
    item(COMMAND, "Settings", "Command", &keywords)
}

/// One line for each setting, with what is chosen now.
pub fn items(settings: Settings) -> Vec<SearchItem> {
    let strips = settings.title_strips.label();
    let strip_words = ["badge", "firefox", "hide"];
    vec![
        item(
            TITLE_STRIPS,
            "Badge above apps with their own title bar",
            strips,
            &strip_words,
        ),
        item(DEFAULTS, "Restore the defaults", "", &["reset"]),
    ]
}

/// The settings after a command. `None` if the command is none of theirs.
fn changed(settings: Settings, command: &str) -> Option<Settings> {
    match command {
        TITLE_STRIPS => Some(Settings {
            title_strips: settings.title_strips.other(),
        }),
        DEFAULTS => Some(Settings::default()),
        _ => None,
    }
}

impl GlesDesktop {
    /// Changes a setting and keeps the choice. Returns whether the command was a setting.
    pub fn change_setting(&mut self, command: &str) -> bool {
        let Some(settings) = changed(self.settings, command) else {
            return false;
        };
        self.settings = settings;
        if let Err(err) = settings.save() {
            log::warn!("The settings only last until the desktop closes: {err}");
        }
        self.resize_clients();
        self.changed = true;
        true
    }

    pub fn always_shows_strips(&self) -> bool {
        self.settings.title_strips == TitleStrips::Always
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choosing_a_setting_changes_it_and_its_line() {
        let before = Settings::default();
        let after = changed(before, TITLE_STRIPS).expect("a setting");
        assert_eq!(after.title_strips, TitleStrips::Always);
        assert_ne!(items(before)[0].subtitle, items(after)[0].subtitle);
        assert_eq!(changed(after, TITLE_STRIPS), Some(before));
    }

    #[test]
    fn defaults_come_back_and_other_commands_change_nothing() {
        let always = Settings {
            title_strips: TitleStrips::Always,
        };
        assert_eq!(changed(always, DEFAULTS), Some(Settings::default()));
        assert_eq!(changed(always, COMMAND), None);
    }

    #[test]
    fn every_line_of_the_settings_is_a_setting() {
        for item in items(Settings::default()) {
            let SearchKind::Command(command) = item.kind else {
                panic!("{} is no command", item.title);
            };
            assert!(changed(Settings::default(), command).is_some());
        }
    }
}
