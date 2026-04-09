//! Configuration loading from `~/.config/aurora/config.toml`.
//!
//! All fields are optional. Missing config file → default Config. Parse error
//! → emit a warning to stderr and use defaults rather than crashing.

use anyhow::Result;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Debug, Default, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    /// Theme name. Currently only `auto` is supported (uses the terminal's
    /// active ANSI palette so colors automatically match your terminal
    /// theme). Legacy names like `tokyo-night` / `catppuccin-mocha` /
    /// `dracula` are accepted as aliases but all resolve to `auto`.
    pub theme: Option<String>,

    /// Animation toggles.
    pub animations: Animations,
}

#[derive(Debug, Default, Deserialize, Clone)]
#[serde(default)]
pub struct Animations {
    /// Master switch. Default: true (matches AURORA_NO_ANIM not being set).
    pub enabled: Option<bool>,

    /// First-error flash. Default: true.
    pub error_flash: Option<bool>,

    /// Idle spinner. Default: false (opt-in until tested in more environments).
    pub spinner: Option<bool>,
}

impl Config {
    /// Locate the user's config file via XDG.
    pub fn path() -> Result<PathBuf> {
        use etcetera::base_strategy::{choose_base_strategy, BaseStrategy};
        let strategy = choose_base_strategy()?;
        let mut p = strategy.config_dir();
        p.push("aurora");
        p.push("config.toml");
        Ok(p)
    }

    /// Load config from the default path. Returns Config::default() if the
    /// file doesn't exist or can't be parsed (with a warning to stderr in the
    /// parse-error case).
    pub fn load() -> Self {
        let path = match Self::path() {
            Ok(p) => p,
            Err(_) => return Self::default(),
        };
        if !path.exists() {
            return Self::default();
        }
        match std::fs::read_to_string(&path) {
            Ok(s) => match toml::from_str::<Config>(&s) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!(
                        "aurora: failed to parse {}: {} — using defaults",
                        path.display(),
                        e
                    );
                    Self::default()
                }
            },
            Err(_) => Self::default(),
        }
    }

    /// Effective theme name (config + override).
    pub fn theme_name<'a>(&'a self, override_name: Option<&'a str>) -> &'a str {
        override_name.or(self.theme.as_deref()).unwrap_or("auto")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_config_uses_defaults() {
        let c = Config::default();
        assert_eq!(c.theme_name(None), "auto");
        assert_eq!(c.theme_name(Some("dracula")), "dracula");
    }

    #[test]
    fn parses_minimal_toml() {
        let toml = r#"theme = "catppuccin-mocha""#;
        let c: Config = toml::from_str(toml).unwrap();
        assert_eq!(c.theme.as_deref(), Some("catppuccin-mocha"));
    }

    #[test]
    fn parses_animation_toggles() {
        let toml = r#"
            [animations]
            spinner = true
            error_flash = false
        "#;
        let c: Config = toml::from_str(toml).unwrap();
        assert_eq!(c.animations.spinner, Some(true));
        assert_eq!(c.animations.error_flash, Some(false));
    }
}
