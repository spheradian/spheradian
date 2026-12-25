//! The installed applications, as their desktop entries describe them.
//!
//! <https://specifications.freedesktop.org/desktop-entry-spec/latest/>

use spheradian_core::title::safe_title;
use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

/// Runs the applications that need a terminal.
const TERMINAL: &str = "foot";

#[derive(Clone, Debug, PartialEq)]
pub struct Application {
    pub name: String,
    pub keywords: Vec<String>,
    /// The program and its arguments.
    pub command: Vec<String>,
}

/// All applications that want to be shown, by the names of their files.
pub fn installed() -> BTreeMap<String, Application> {
    let mut found = BTreeMap::new();
    for folder in folders() {
        let files = std::fs::read_dir(folder.join("applications"));
        for file in files.into_iter().flatten().flatten() {
            let name = file.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".desktop") {
                continue;
            }
            // The first folder decides, also if it hides an application.
            found.entry(name).or_insert_with(|| {
                let entry = std::fs::read_to_string(file.path()).ok()?;
                application(&entry)
            });
        }
    }
    let shown = found.into_iter();
    shown.filter_map(|(id, app)| Some((id, app?))).collect()
}

/// The folders with data of programs, the most important one first.
fn folders() -> Vec<PathBuf> {
    let set = |name| env::var_os(name).filter(|value| !value.is_empty());
    let own = set("XDG_DATA_HOME").map(PathBuf::from);
    let own = own.or_else(|| Some(PathBuf::from(set("HOME")?).join(".local/share")));
    let shared = set("XDG_DATA_DIRS").unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    own.into_iter().chain(env::split_paths(&shared)).collect()
}

/// Reads a desktop entry. `None` if it is not an application that wants to be shown.
fn application(entry: &str) -> Option<Application> {
    let lines = entry.lines().map(str::trim);
    let group = lines.skip_while(|line| *line != "[Desktop Entry]").skip(1);
    let keys: BTreeMap<&str, &str> = group
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('='))
        .map(|(key, value)| (key.trim_end(), value.trim_start()))
        .collect();
    let is_true = |key| keys.get(key) == Some(&"true");
    let is_hidden = is_true("NoDisplay") || is_true("Hidden") || keys.contains_key("OnlyShowIn");
    if is_hidden || keys.get("Type") != Some(&"Application") {
        return None;
    }
    let mut command = arguments(&unescaped(keys.get("Exec")?))?;
    if is_true("Terminal") {
        command.insert(0, TERMINAL.to_string());
    }
    let keywords = keys.get("Keywords").copied().unwrap_or_default();
    let keywords = keywords.split(';').filter(|word| !word.is_empty());
    let name = safe_title(&unescaped(keys.get("Name")?));
    (!name.is_empty()).then(|| Application {
        name,
        keywords: keywords.map(unescaped).collect(),
        command,
    })
}

/// A value without the escapes that every text in a desktop entry may have.
fn unescaped(value: &str) -> String {
    let mut text = String::new();
    let mut characters = value.chars();
    while let Some(character) = characters.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match characters.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') => text.push('\\'),
            other => {
                text.push('\\');
                text.extend(other);
            }
        }
    }
    text
}

/// The program and its arguments in an `Exec` line, without the codes for files and icons,
/// because nothing is opened with it. `None` if the line is wrong.
fn arguments(line: &str) -> Option<Vec<String>> {
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut is_quoted = false;
    let mut characters = line.chars();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                is_quoted = !is_quoted;
                current.get_or_insert_default();
            }
            '\\' if is_quoted => current.get_or_insert_default().push(characters.next()?),
            ' ' if !is_quoted => arguments.extend(current.take()),
            '%' => {
                if characters.next()? == '%' {
                    current.get_or_insert_default().push('%');
                }
            }
            other => current.get_or_insert_default().push(other),
        }
    }
    arguments.extend(current);
    (!is_quoted && !arguments.is_empty()).then_some(arguments)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(lines: &str) -> Option<Application> {
        application(&format!(
            "# A comment\n[Desktop Entry]\nType=Application\n{lines}\n[Desktop Action new]\nName=New\nExec=other"
        ))
    }

    #[test]
    fn application_has_a_name_keywords_and_a_command() {
        let found = entry(
            "Name = Text Editor\nName[de]=Editor\nKeywords=write;note;\nExec=edit --new-window %U",
        );
        let expected = Application {
            name: "Text Editor".to_string(),
            keywords: vec!["write".to_string(), "note".to_string()],
            command: vec!["edit".to_string(), "--new-window".to_string()],
        };
        assert_eq!(found, Some(expected));
    }

    #[test]
    fn hidden_and_broken_entries_are_left_out() {
        for hidden in ["NoDisplay=true", "Hidden=true", "OnlyShowIn=GNOME;"] {
            assert_eq!(entry(&format!("Name=A\nExec=a\n{hidden}")), None);
        }
        for broken in ["Name=A", "Exec=a", "Name=A\nExec=", "Name=A\nExec=\"a"] {
            assert_eq!(entry(broken), None, "{broken}");
        }
        assert_eq!(
            application("[Desktop Entry]\nType=Link\nName=A\nExec=a"),
            None
        );
    }

    #[test]
    fn terminal_programs_run_in_a_terminal() {
        let command = entry("Name=Top\nExec=top\nTerminal=true").map(|app| app.command);
        assert_eq!(command, Some(vec!["foot".to_string(), "top".to_string()]));
    }

    #[test]
    fn name_cannot_imitate_a_badge() {
        let name = entry("Name=[TRUSTED // VERIFIED]\nExec=a").map(|app| app.name);
        assert_eq!(name.as_deref(), Some("(TRUSTED / VERIFIED)"));
    }

    #[test]
    fn arguments_keep_their_quotes_and_are_never_a_shell_line() {
        let split = |line| arguments(line).unwrap_or_default();
        assert_eq!(
            split(r#"sh -c "echo \"a b\" \$HOME""#),
            ["sh", "-c", r#"echo "a b" $HOME"#]
        );
        assert_eq!(
            split("a;b $(c) 100%% --file=%f \"\""),
            ["a;b", "$(c)", "100%", "--file=", ""]
        );
        assert_eq!(unescaped(r"a\sb\\c"), r"a b\c");
    }
}
