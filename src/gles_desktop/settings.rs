//! What people can choose about the desktop, and the file that keeps it.
//!
//! Settings change how the desktop looks, never what protects an application. Any application
//! without isolation can write to the file, so no choice in it may weaken anything.

use std::env;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

/// Longest file that is read, in bytes.
const LONGEST: u64 = 64 * 1024;
const TITLE_STRIPS: &str = "title_strips";

/// When the strip of an application with its own title bar is on the screen.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum TitleStrips {
    #[default]
    WhenNeeded,
    Always,
}

impl TitleStrips {
    const ALL: [Self; 2] = [Self::WhenNeeded, Self::Always];

    /// The word in the file.
    fn word(self) -> &'static str {
        match self {
            Self::WhenNeeded => "when-needed",
            Self::Always => "always",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::WhenNeeded => "When needed",
            Self::Always => "Always visible",
        }
    }

    pub fn other(self) -> Self {
        match self {
            Self::WhenNeeded => Self::Always,
            Self::Always => Self::WhenNeeded,
        }
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Settings {
    pub title_strips: TitleStrips,
}

impl Settings {
    /// The choices of the person, or the defaults if there is no file that can be read.
    pub fn load() -> Self {
        let text = file().and_then(|file| read(&file).ok());
        text.map_or_else(Self::default, |text| Self::parse(&text))
    }

    pub fn save(self) -> io::Result<()> {
        let missing = || io::Error::new(io::ErrorKind::NotFound, "no folder for settings");
        write(&file().ok_or_else(missing)?, &self.text())
    }

    /// Reads what it knows. Everything else keeps its default.
    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim().trim_matches('"');
            if key.trim() == TITLE_STRIPS {
                let known = TitleStrips::ALL.into_iter();
                let chosen = known.into_iter().find(|choice| choice.word() == value);
                settings.title_strips = chosen.unwrap_or_default();
            }
        }
        settings
    }

    fn text(self) -> String {
        let strips = self.title_strips.word();
        format!("# Written by the settings of Spheradian.\n{TITLE_STRIPS} = \"{strips}\"\n")
    }
}

fn file() -> Option<PathBuf> {
    // The specification of the folders ignores relative paths.
    let set = |name| env::var_os(name).map(PathBuf::from);
    let own = set("XDG_CONFIG_HOME").filter(|path| path.is_absolute());
    let folder = own.or_else(|| Some(set("HOME")?.join(".config")));
    let folder = folder.filter(|path| path.is_absolute())?;
    Some(folder.join("spheradian/settings.toml"))
}

fn read(file: &Path) -> io::Result<String> {
    // Opening a pipe would wait for somebody to write to it.
    if !std::fs::metadata(file)?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut text = String::new();
    let file = std::fs::File::open(file)?;
    file.take(LONGEST).read_to_string(&mut text)?;
    Ok(text)
}

/// Replaces the file in one step, so nobody ever reads half of it.
fn write(file: &Path, text: &str) -> io::Result<()> {
    // The file may be a link into a folder where people keep their settings together.
    let file = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let new = file.with_extension("toml.new");
    std::fs::write(&new, text)?;
    std::fs::rename(new, file)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALWAYS: Settings = Settings {
        title_strips: TitleStrips::Always,
    };

    #[test]
    fn choices_survive_the_file() {
        for settings in [Settings::default(), ALWAYS] {
            assert_eq!(Settings::parse(&settings.text()), settings);
        }
    }

    #[test]
    fn damaged_text_leads_to_the_defaults() {
        for text in [
            "",
            "=",
            "title_strips",
            "title_strips = never",
            "\u{0}=\u{0}",
        ] {
            assert_eq!(Settings::parse(text), Settings::default(), "{text:?}");
        }
        let with_unknown = "[later]\ncolour = \"red\"\ntitle_strips=always";
        assert_eq!(Settings::parse(with_unknown), ALWAYS);
    }

    #[test]
    fn file_is_written_through_a_link_and_only_files_are_read() {
        let folder = env::temp_dir().join(format!("spheradian-settings-{}", std::process::id()));
        let (kept, link) = (
            folder.join("kept/settings.toml"),
            folder.join("settings.toml"),
        );
        write(&kept, "old").expect("a new folder and file");
        std::os::unix::fs::symlink(&kept, &link).expect("a link");
        write(&link, "new").expect("the linked file");
        assert_eq!(read(&kept).expect("the file"), "new");
        assert!(link.is_symlink());
        assert!(read(&folder).is_err());
        std::fs::remove_dir_all(folder).expect("the folder is removed");
    }
}
