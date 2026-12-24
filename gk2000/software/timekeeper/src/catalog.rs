//! Every game that this console has or can install, for the parents to choose from: the ROM
//! library, `ScummVM`'s targets and the Steam account's games. Ids are those of the play log
//! ([`crate::game`]).

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};

use gamekid_core::{Catalog, CatalogGame, Game, GameKind};
use log::warn;

use crate::game::display_name;
use crate::steam;
use crate::systems::{SourceError, System, Systems, discs, has_extension, is_playlist, read_text};

const STEAM_SYSTEM: &str = "Steam";
const SCUMMVM_SYSTEM: &str = "ScummVM";

/// Where the games are.
#[derive(Debug, Clone)]
pub struct Sources {
    pub library: PathBuf,
    /// Which folders of the library hold which system's games ([`Systems`]).
    pub systems: PathBuf,
    pub scummvm_ini: PathBuf,
    /// Steam's folder (`appcache`, `steamapps`).
    pub steam: PathBuf,
}

/// The files under `folder`, at any depth.
fn files(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let path = entry?.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.push(path);
            }
        }
    }
    Ok(found)
}

/// A game that `ScummVM` knows: a section of its configuration with a description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScummvmTarget {
    pub id: String,
    pub description: String,
}

/// The games in the text of a `scummvm.ini`.
pub fn scummvm_targets(text: &str) -> Vec<ScummvmTarget> {
    let mut targets = Vec::new();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|rest| rest.strip_suffix(']'))
        {
            section = name;
        } else if let Some(description) = line.strip_prefix("description=") {
            targets.push(ScummvmTarget {
                id: section.to_owned(),
                description: description.to_owned(),
            });
        }
    }
    targets
}

fn installed(kind: GameKind, id: String, name: String, system: &str) -> CatalogGame {
    CatalogGame {
        game: Game { kind, id, name },
        system: system.to_owned(),
        is_installed: true,
    }
}

impl Sources {
    /// The whole catalog. A source that can't be read is logged, and its games are missing.
    pub fn catalog(&self) -> Catalog {
        let sources = [self.roms(), self.scummvm_games(), self.steam_games()];
        let mut games: Vec<CatalogGame> = sources
            .into_iter()
            .flat_map(|games| {
                games.unwrap_or_else(|error| {
                    warn!("catalog: {error}");
                    Vec::new()
                })
            })
            .collect();
        games.sort_by_cached_key(|entry| entry.game.key());
        let mut hasher = DefaultHasher::new();
        games.hash(&mut hasher);
        Catalog {
            hash: format!("{:016x}", hasher.finish()),
            games,
        }
    }

    fn roms(&self) -> Result<Vec<CatalogGame>, SourceError> {
        let systems = Systems::load(&self.systems)?;
        let mut games = Vec::new();
        for system in &systems.library {
            for folder in &system.folders {
                games.extend(self.folder_games(system, folder));
            }
        }
        Ok(games)
    }

    fn folder_games(&self, system: &System, folder: &Path) -> Vec<CatalogGame> {
        let folder = self.library.join(folder);
        let files = files(&folder).unwrap_or_else(|error| {
            warn!("catalog: {}: {error}", folder.display());
            Vec::new()
        });
        let discs: HashSet<PathBuf> = files
            .iter()
            .filter(|path| is_playlist(path))
            .flat_map(|playlist| discs(playlist))
            .collect();
        files
            .iter()
            .filter(|path| {
                system
                    .extensions
                    .iter()
                    .any(|extension| has_extension(path, extension))
            })
            .filter(|path| !discs.contains(*path))
            .filter_map(|path| {
                let id = path.strip_prefix(&self.library).ok()?.to_str()?;
                let name = display_name(path.file_name()?.to_str()?);
                Some(installed(
                    GameKind::Retroarch,
                    id.to_owned(),
                    name,
                    &system.name,
                ))
            })
            .collect()
    }

    fn scummvm_games(&self) -> Result<Vec<CatalogGame>, SourceError> {
        let systems = Systems::load(&self.systems)?;
        let targets = scummvm_targets(&read_text(&self.scummvm_ini)?);
        Ok(targets
            .into_iter()
            .map(|target| {
                let name = systems
                    .scummvm_game(&target.id)
                    .map_or(target.description, |game| game.title.clone());
                installed(GameKind::Scummvm, target.id, name, SCUMMVM_SYSTEM)
            })
            .collect())
    }

    fn steam_games(&self) -> Result<Vec<CatalogGame>, SourceError> {
        let games = steam::owned_games(&self.steam).map_err(|error| SourceError::Read {
            path: self.steam.clone(),
            error,
        })?;
        Ok(games
            .into_iter()
            .map(|game| CatalogGame {
                is_installed: steam::is_installed(&self.steam, game.app_id),
                game: Game {
                    kind: GameKind::Steam,
                    id: game.app_id.to_string(),
                    name: game.name,
                },
                system: STEAM_SYSTEM.to_owned(),
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    fn write(path: &Path, content: impl AsRef<[u8]>) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    fn sources(name: &str) -> Sources {
        let root = test_dir(name);
        let sources = Sources {
            library: root.join("library"),
            systems: root.join("systems.toml"),
            scummvm_ini: root.join("scummvm.ini"),
            steam: root.join("Steam"),
        };
        write(
            &sources.systems,
            "[[system]]\nname = \"SNES\"\nextensions = [\"zip\"]\nfolders = [\"Nintendo - SNES\"]\n\
             [[system]]\nname = \"PlayStation\"\nextensions = [\"chd\", \"m3u\"]\nfolders = [\"PS1\", \"PS1 more\"]\n\
             [[scummvm]]\ntarget = \"freddi-win-fr\"\ntitle = \"Marine Malice\"\n",
        );
        sources
    }

    fn listed(catalog: &Catalog) -> Vec<(&str, &str, &str)> {
        catalog
            .games
            .iter()
            .map(|entry| {
                (
                    entry.game.id.as_str(),
                    entry.game.name.as_str(),
                    entry.system.as_str(),
                )
            })
            .collect()
    }

    #[test]
    fn roms_without_the_discs_of_a_playlist() {
        let sources = sources("catalog-roms");
        for file in [
            "Nintendo - SNES/Kirby Super Star (USA).zip",
            "Nintendo - SNES/notes.txt",
            "PS1/Spyro (Europe).chd",
            "PS1/Two Discs (USA) (Disc 1).chd",
            "PS1/Two Discs (USA) (Disc 2).chd",
            "Dreamcast/Unknown.zip",
        ] {
            write(&sources.library.join(file), "");
        }
        write(
            &sources.library.join("PS1/Two Discs (USA).m3u"),
            "Two Discs (USA) (Disc 1).chd\r\nTwo Discs (USA) (Disc 2).chd\r\n",
        );
        // "PS1 more" doesn't exist: the other folders still count.
        assert_eq!(
            listed(&sources.catalog()),
            [
                (
                    "Nintendo - SNES/Kirby Super Star (USA).zip",
                    "Kirby Super Star",
                    "SNES"
                ),
                ("PS1/Spyro (Europe).chd", "Spyro", "PlayStation"),
                ("PS1/Two Discs (USA).m3u", "Two Discs", "PlayStation"),
            ]
        );
    }

    #[test]
    fn scummvm_targets() {
        let sources = sources("catalog-scummvm");
        write(
            &sources.scummvm_ini,
            "[scummvm]\nfullscreen=true\n\n[freddi-win-fr]\ndescription=Freddi Fish 1 (Windows/French)\n\
             path=/x\n\n[fish]\ndescription=Fish\n",
        );
        let catalog = sources.catalog();
        assert_eq!(
            listed(&catalog),
            [
                ("fish", "Fish", "ScummVM"),
                ("freddi-win-fr", "Marine Malice", "ScummVM")
            ]
        );
        assert_eq!(catalog.games[0].game.kind, GameKind::Scummvm);
    }

    #[test]
    fn the_hash_follows_the_games() {
        let sources = sources("catalog-hash");
        let rom = |name: &str| sources.library.join("Nintendo - SNES").join(name);
        write(&rom("A.zip"), "");
        let first = sources.catalog();
        assert_eq!(first, sources.catalog());
        write(&rom("B.zip"), "");
        assert_ne!(first.hash, sources.catalog().hash);
    }
}
