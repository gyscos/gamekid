//! The console's own configuration files, in /etc/gamekid (read-only root).
//!
//! - players.toml: the settings to use until a first document arrives from the service. Every
//!   player comes from the service.
//! - admin.toml: where the service is and the console's token (root 600, not in the repo).

use std::path::Path;

use gamekid_core::DayStart;
use log::error;
use serde::Deserialize;

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("{path}: {error}")]
    Read { path: String, error: std::io::Error },
    #[error("{path}: {error}")]
    Parse {
        path: String,
        error: toml::de::Error,
    },
    #[error("{path}: no timezone, and the system's has no IANA name")]
    NoTimezone { path: String },
}

/// players.toml: the settings of a document, for when there is none.
#[derive(Debug, Clone, PartialEq)]
pub struct Fallback {
    pub day_start: DayStart,
    pub idle_lock_min: u32,
    /// IANA name.
    pub timezone: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FallbackFile {
    day_start: DayStart,
    idle_lock_min: u32,
    /// Default: the system's.
    timezone: Option<String>,
    /// Players of the file format from before the service: read only to report them.
    players: Option<toml::Table>,
}

impl Fallback {
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|error| ConfigError::Read {
            path: path.display().to_string(),
            error,
        })?;
        Self::parse(&text, &path.display().to_string())
    }

    /// `origin`: where the text comes from, for errors.
    pub fn parse(text: &str, origin: &str) -> Result<Self, ConfigError> {
        let file: FallbackFile = toml::from_str(text).map_err(|error| ConfigError::Parse {
            path: origin.to_owned(),
            error,
        })?;
        if let Some(players) = file.players {
            // Refusing the file would stop the service and leave the console open.
            let names: Vec<&str> = players.keys().map(String::as_str).collect();
            error!(
                "{origin}: players ignored ({}): every player comes from the service",
                names.join(", ")
            );
        }
        let timezone = match file.timezone {
            Some(timezone) => timezone,
            None => jiff::tz::TimeZone::system()
                .iana_name()
                .map(str::to_owned)
                .ok_or_else(|| ConfigError::NoTimezone {
                    path: origin.to_owned(),
                })?,
        };
        Ok(Self {
            day_start: file.day_start,
            idle_lock_min: file.idle_lock_min,
            timezone,
        })
    }
}

/// admin.toml: the service's base URL (`https://host:port`) and this console's bearer token.
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminConfig {
    pub url: String,
    pub token: String,
}

impl std::fmt::Debug for AdminConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AdminConfig")
            .field("url", &self.url)
            .field("token", &"…")
            .finish()
    }
}

impl AdminConfig {
    /// None if the file doesn't exist (the console then runs on its cached document).
    pub fn load(path: &Path) -> Result<Option<Self>, ConfigError> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => {
                return Err(ConfigError::Read {
                    path: path.display().to_string(),
                    error,
                });
            }
        };
        toml::from_str(&text)
            .map(Some)
            .map_err(|error| ConfigError::Parse {
                path: path.display().to_string(),
                error,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_settings_and_ignores_old_players() {
        let text = r#"
            day_start = "05:30"
            idle_lock_min = 7
            timezone = "Europe/Paris"
            [players.Parent]
            colour = [1, 2, 3]
            cartridges = ["04A1B2"]
            [players.OldKid]
            colour = [4, 5, 6]
            cartridges = ["0102"]
            caps = { session = 5, daily = 10, wait = 60 }
        "#;
        let fallback = Fallback::parse(text, "players.toml").unwrap();
        assert_eq!(
            fallback,
            Fallback {
                day_start: DayStart::new(5, 30).unwrap(),
                idle_lock_min: 7,
                timezone: "Europe/Paris".into()
            }
        );
    }

    #[test]
    fn the_examples_parse() {
        let text = include_str!("../../players.example.toml");
        assert_eq!(
            Fallback::parse(text, "players.example.toml")
                .unwrap()
                .idle_lock_min,
            10
        );
        let admin: AdminConfig = toml::from_str(include_str!("../../admin.example.toml")).unwrap();
        assert!(admin.url.starts_with("http"));
    }
}
