#![forbid(unsafe_code)]

mod battery;
mod gles_desktop;
mod menu_bar;
mod security;
mod taskbar;
mod text;
mod title_strip;
mod wayland;
mod window_drag;

use std::process::ExitCode;

/// What the command line and the environment ask for.
#[derive(Debug, Default, PartialEq, Eq)]
struct StartupConfig {
    spawn_command: Option<String>,
    /// Arguments that mean nothing to the desktop.
    unknown: Vec<String>,
}

impl StartupConfig {
    fn from_env_and_args() -> Self {
        let legacy_auto_spawn = std::env::var_os("SPHERADIAN_AUTO_SPAWN").is_some();
        Self::parse_args(std::env::args().skip(1), legacy_auto_spawn)
    }

    fn parse_args<I, S>(args: I, legacy_auto_spawn: bool) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut config = Self {
            spawn_command: legacy_auto_spawn.then(|| "foot".to_string()),
            unknown: Vec::new(),
        };
        for arg in args {
            let arg = arg.as_ref();
            match arg.strip_prefix("--spawn=") {
                Some(command) if !command.trim().is_empty() => {
                    config.spawn_command = Some(command.to_string());
                }
                Some(_) => {}
                None => config.unknown.push(arg.to_string()),
            }
        }
        config
    }
}

fn main() -> ExitCode {
    env_logger::Builder::from_env(
        env_logger::Env::default().default_filter_or("info,smithay=warn,tracing::span=warn"),
    )
    .init();
    let config = StartupConfig::from_env_and_args();
    log::info!("Starting Spheradian v{}", env!("CARGO_PKG_VERSION"));
    for argument in &config.unknown {
        log::warn!("Ignoring the unknown argument '{argument}'");
    }
    match gles_desktop::run(config.spawn_command.as_deref()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            log::error!("Error while running the desktop: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_name_the_application_to_open() {
        let spawned = |args: &[&str], legacy| StartupConfig::parse_args(args, legacy).spawn_command;
        assert_eq!(spawned(&[], false), None);
        assert_eq!(
            spawned(&["--spawn=firefox"], false).as_deref(),
            Some("firefox")
        );
        assert_eq!(spawned(&["--spawn= "], false), None);
        assert_eq!(spawned(&[], true).as_deref(), Some("foot"));
        assert_eq!(
            spawned(&["--spawn=firefox"], true).as_deref(),
            Some("firefox")
        );
    }

    #[test]
    fn unknown_arguments_do_not_keep_the_desktop_from_opening() {
        let config = StartupConfig::parse_args(["--mode=3d", "--spawn=foot"], false);
        assert_eq!(config.unknown, ["--mode=3d"]);
        assert_eq!(config.spawn_command.as_deref(), Some("foot"));
    }
}
