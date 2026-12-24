//! `/etc/gamekid/systems.toml`: which folders of the library hold which system's games, what runs
//! them, and what `ScummVM`'s games are called.

use std::io;
use std::path::{Component, Path, PathBuf};

use log::warn;
use serde::Deserialize;

const PLAYLIST_EXTENSION: &str = "m3u";

#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("{path}: {error}")]
    Read { path: PathBuf, error: io::Error },
    #[error("{path}: {error}")]
    Parse {
        path: PathBuf,
        error: toml::de::Error,
    },
}

/// The file.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Systems {
    #[serde(rename = "system")]
    pub library: Vec<System>,
    #[serde(default)]
    scummvm: Vec<ScummvmGame>,
}

/// A system whose games are in the library.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct System {
    pub name: String,
    /// The `<command label>` of ES-DE's `es_systems.xml` that runs its games; absent: `name`.
    emulator: Option<String>,
    /// Its repository in libretro-thumbnails, for the artwork.
    pub thumbnails: Option<String>,
    pub extensions: Vec<String>,
    /// Under the library.
    pub folders: Vec<PathBuf>,
}

/// How to show a `ScummVM` game, whose own description isn't a title.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScummvmGame {
    /// Its section in `scummvm.ini`.
    target: String,
    pub title: String,
    /// The Steam app whose artwork to use.
    pub artwork_app_id: Option<u32>,
}

impl System {
    pub fn emulator(&self) -> &str {
        self.emulator.as_deref().unwrap_or(&self.name)
    }

    /// Whether `id`, a path relative to the library, is one of its games.
    fn holds(&self, id: &Path) -> bool {
        self.folders.iter().any(|folder| id.starts_with(folder))
            && self
                .extensions
                .iter()
                .any(|extension| has_extension(id, extension))
    }
}

impl Systems {
    pub fn load(path: &Path) -> Result<Self, SourceError> {
        toml::from_str(&read_text(path)?).map_err(|error| SourceError::Parse {
            path: path.to_owned(),
            error,
        })
    }

    /// The system of the game `id`, a path relative to the library. `None` for a path that leaves
    /// the library.
    pub fn system_of(&self, id: &Path) -> Option<&System> {
        let is_inside = id
            .components()
            .all(|component| matches!(component, Component::Normal(_)));
        self.library
            .iter()
            .find(|system| is_inside && system.holds(id))
    }

    pub fn scummvm_game(&self, target: &str) -> Option<&ScummvmGame> {
        self.scummvm.iter().find(|game| game.target == target)
    }
}

pub fn read_text(path: &Path) -> Result<String, SourceError> {
    std::fs::read_to_string(path).map_err(|error| SourceError::Read {
        path: path.to_owned(),
        error,
    })
}

pub fn has_extension(path: &Path, extension: &str) -> bool {
    path.extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// Whether the file lists a game's discs.
pub fn is_playlist(path: &Path) -> bool {
    has_extension(path, PLAYLIST_EXTENSION)
}

/// The discs that a playlist lists.
pub fn discs(playlist: &Path) -> Vec<PathBuf> {
    let folder = playlist.parent().unwrap_or(Path::new(""));
    let bytes = std::fs::read(playlist).unwrap_or_else(|error| {
        warn!("{}: {error}", playlist.display());
        Vec::new()
    });
    String::from_utf8_lossy(&bytes)
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| folder.join(line))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The console's own file, against ES-DE's commands.
    #[test]
    fn the_consoles_systems_have_a_command_in_es_de() {
        let systems: Systems =
            toml::from_str(include_str!("../../rootfs/etc/gamekid/systems.toml")).unwrap();
        let commands =
            include_str!("../../rootfs/home/gamekid/ES-DE/custom_systems/es_systems.xml");
        for system in &systems.library {
            let label = format!("<command label=\"{}\">", system.emulator());
            assert!(commands.contains(&label), "{label}");
            for extension in &system.extensions {
                assert!(commands.contains(&format!(".{extension} ")), "{extension}");
            }
        }
    }

    #[test]
    fn a_game_belongs_to_the_system_of_its_folder() {
        let systems: Systems = toml::from_str(
            "[[system]]\nname = \"SNES\"\nextensions = [\"zip\"]\nfolders = [\"Nintendo - SNES\"]\n",
        )
        .unwrap();
        let system = |id: &str| systems.system_of(Path::new(id)).map(System::emulator);
        assert_eq!(system("Nintendo - SNES/A.zip"), Some("SNES"));
        assert_eq!(system("Nintendo - SNES/A.txt"), None);
        assert_eq!(system("Other/A.zip"), None);
        assert_eq!(system("Nintendo - SNES/../../etc/A.zip"), None);
        assert_eq!(system("/Nintendo - SNES/A.zip"), None);
    }
}
