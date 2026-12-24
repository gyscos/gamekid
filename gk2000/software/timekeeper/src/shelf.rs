//! The enabled games, ready for ES-DE: `/games/roms/all`, with a link to each ROM and a launcher for
//! each Steam or `ScummVM` game, and `enabled.json`, which tells gamekid-link-roms and
//! gamekid-fetch-media about them.
//!
//! ES-DE reads another folder (`/games/roms/games`), where gamekid-link-roms links the current
//! player's part of `all`. A file of `all` stays while that folder has a link to it: a game that is
//! disabled while someone plays it keeps its files.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt, chown, symlink};
use std::path::{Path, PathBuf};

use gamekid_core::games_conf::listed_games;
use gamekid_core::{GameKey, GameKind};
use log::{error, warn};
use serde::Serialize;

use crate::catalog::{ScummvmTarget, Sources, scummvm_targets};
use crate::game::{SCUMMVM_RUN, STEAM_RUN, display_name};
use crate::steam;
use crate::systems::{SourceError, System, Systems, discs, is_playlist, read_text};

/// The `<command label>` of ES-DE's `es_systems.xml` that runs a launcher.
const LAUNCHER_EMULATOR: &str = "Script";
const LAUNCHER_EXTENSION: &str = "sh";
/// A `PlayStation` disc's subchannel data, which the emulator reads next to the disc.
const SUBCHANNEL_EXTENSION: &str = "sbi";
/// Shown to a player who sees no game: ES-DE doesn't start with an empty folder.
pub const PLACEHOLDER_FILE: &str = "Aucun jeu pour le moment.sh";
const PLACEHOLDER_NAME: &str = "Aucun jeu pour le moment";
const PLACEHOLDER_COMMAND: &str = "true";

/// An enabled game that this console has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShelfGame {
    pub key: GameKey,
    /// Its file in `all`, then those of its discs.
    pub files: Vec<String>,
}

/// Where the artwork of a game is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "source", rename_all = "snake_case")]
enum Artwork {
    Libretro {
        repository: String,
        /// The ROM's name in the library, without its extension.
        rom: String,
    },
    Steam {
        app_id: u32,
    },
}

/// A game in `enabled.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Entry {
    /// In `all`.
    file: String,
    name: String,
    /// The `<command label>` of ES-DE's `es_systems.xml` that runs it.
    emulator: String,
    artwork: Option<Artwork>,
    /// The files of its discs, which ES-DE must not show.
    discs: Vec<String>,
}

#[derive(Debug, Serialize)]
struct EnabledFile<'a> {
    games: Vec<&'a Entry>,
}

/// What a file of `all` is.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Content {
    Link(PathBuf),
    /// The command of a launcher script.
    Launcher(String),
}

/// A game to put in `all`.
#[derive(Debug)]
struct Stocked {
    key: GameKey,
    entry: Entry,
    content: Content,
    /// The other files that it needs next to it, by name.
    companions: BTreeMap<String, PathBuf>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Enabled {
    Changed,
    Unchanged,
}

/// The shelf after a restock.
#[derive(Debug)]
pub struct Stock {
    pub games: Vec<ShelfGame>,
    /// Whether `enabled.json` changed.
    pub enabled: Enabled,
}

pub struct Shelf {
    pub sources: Sources,
    /// The games of a console whose service doesn't manage them.
    pub games_conf: PathBuf,
    /// Every enabled game.
    pub all: PathBuf,
    /// The folder that ES-DE reads.
    pub shown: PathBuf,
    /// Who owns `shown`: ES-DE's user, who changes the links there.
    pub shown_owner: u32,
    pub enabled_file: PathBuf,
}

/// A title as a file name.
fn file_stem_of(title: &str) -> String {
    title
        .replace(": ", " - ")
        .replace([':', '/'], "-")
        .replace(char::is_control, "")
        .trim_start_matches('.')
        .trim()
        .to_owned()
}

fn launcher_file(stem: &str) -> String {
    format!("{stem}.{LAUNCHER_EXTENSION}")
}

fn launcher_text(command: &str) -> String {
    format!("#!/bin/sh\nexec {command}\n")
}

fn file_name(path: &Path) -> Option<String> {
    path.file_name()?.to_str().map(ToOwned::to_owned)
}

/// Writes `text` to `path`, whole or not at all.
pub fn replace_file(path: &Path, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::File::open(&new)?.sync_all()?;
    fs::rename(&new, path)
}

/// What the ids are looked up in, read once per restock.
struct Lookup {
    systems: Systems,
    scummvm: HashMap<String, ScummvmTarget>,
}

impl Shelf {
    /// Makes `all` hold the games of `enabled` (`None`: those of `games.conf`) that this console
    /// has, and returns them. What fails is logged, and the other games are still there.
    pub fn restock(&self, enabled: Option<&[GameKey]>) -> Stock {
        let games = match enabled {
            Some(keys) => self.stocked(keys),
            None => self.stocked(&self.listed_keys()),
        };
        if let Err(error) = self.fill(&games) {
            error!("{}: {error}", self.all.display());
        }
        let enabled = self.write_enabled(&games).unwrap_or_else(|error| {
            error!("{}: {error}", self.enabled_file.display());
            Enabled::Unchanged
        });
        let games = games
            .into_iter()
            .map(|game| ShelfGame {
                key: game.key,
                files: std::iter::once(game.entry.file)
                    .chain(game.companions.into_keys())
                    .collect(),
            })
            .collect();
        Stock { games, enabled }
    }

    fn listed_keys(&self) -> Vec<GameKey> {
        let text = read_text(&self.games_conf).unwrap_or_else(|error| {
            error!("no game to show: {error}");
            String::new()
        });
        listed_games(&text)
            .filter_map(|game| game.map_err(|error| warn!("{error}")).ok())
            .collect()
    }

    fn lookup(&self) -> Lookup {
        fn logged<T: Default>(result: Result<T, SourceError>) -> T {
            result.unwrap_or_else(|error| {
                error!("{error}: its games are missing");
                T::default()
            })
        }
        let scummvm = scummvm_targets(&logged(read_text(&self.sources.scummvm_ini)));
        Lookup {
            systems: logged(Systems::load(&self.sources.systems)),
            scummvm: scummvm
                .into_iter()
                .map(|target| (target.id.clone(), target))
                .collect(),
        }
    }

    /// The games of `keys` that this console has, by key, each with a file name of its own.
    fn stocked(&self, keys: &[GameKey]) -> Vec<Stocked> {
        let lookup = self.lookup();
        let mut keys: Vec<&GameKey> = keys.iter().collect();
        keys.sort();
        let mut taken: HashMap<String, Content> = HashMap::from([(
            PLACEHOLDER_FILE.to_owned(),
            Content::Launcher(PLACEHOLDER_COMMAND.to_owned()),
        )]);
        let mut games = Vec::new();
        for key in keys {
            let found = match key.kind {
                GameKind::Retroarch => self.rom(key, &lookup),
                GameKind::Scummvm => scummvm_game(key, &lookup),
                GameKind::Steam => self.steam_game(key),
                GameKind::Other => None,
            };
            let Some(mut game) = found else {
                warn!("enabled, but not on this console: {key}");
                continue;
            };
            if taken.contains_key(&game.entry.file) && matches!(game.content, Content::Launcher(_))
            {
                // Another game with the same title (a game on Steam and in ScummVM).
                game.entry.file = launcher_file(&format!(
                    "{} ({})",
                    file_stem_of(&game.entry.name),
                    game.key.id
                ));
            }
            let is_clash = std::iter::once((&game.entry.file, game.content.clone()))
                .chain(
                    game.companions
                        .iter()
                        .map(|(file, target)| (file, Content::Link(target.clone()))),
                )
                .any(|(file, content)| taken.get(file).is_some_and(|other| *other != content));
            if is_clash {
                error!("{key}: another enabled game has a file with the same name: left out");
                continue;
            }
            taken.insert(game.entry.file.clone(), game.content.clone());
            taken.extend(
                game.companions
                    .iter()
                    .map(|(file, target)| (file.clone(), Content::Link(target.clone()))),
            );
            games.push(game);
        }
        games
    }

    fn rom(&self, key: &GameKey, lookup: &Lookup) -> Option<Stocked> {
        let id = Path::new(&key.id);
        let system = lookup.systems.system_of(id)?;
        let target = self.sources.library.join(id);
        if !target.is_file() {
            return None;
        }
        let rom = id.file_stem()?.to_str()?;
        let original = file_name(id)?;
        let title = display_name(&original);
        let (file, name) = if self.is_first_with_name(&original, system, &lookup.systems) {
            (original, title)
        } else {
            let extension = id.extension()?.to_str()?;
            (
                format!("{rom} ({}).{extension}", system.name),
                format!("{title} ({})", system.name),
            )
        };
        let discs: BTreeMap<String, PathBuf> = if is_playlist(&target) {
            discs(&target)
                .into_iter()
                .filter_map(|disc| Some((file_name(&disc)?, disc)))
                .collect()
        } else {
            BTreeMap::new()
        };
        let subchannels = discs
            .values()
            .chain([&target])
            .map(|disc| disc.with_extension(SUBCHANNEL_EXTENSION))
            .filter(|path| path.is_file())
            .filter_map(|path| Some((file_name(&path)?, path)));
        let companions = subchannels.chain(discs.clone()).collect();
        Some(Stocked {
            key: key.clone(),
            entry: Entry {
                file,
                name,
                emulator: system.emulator().to_owned(),
                artwork: system
                    .thumbnails
                    .as_ref()
                    .map(|repository| Artwork::Libretro {
                        repository: repository.clone(),
                        rom: rom.to_owned(),
                    }),
                discs: discs.into_keys().collect(),
            },
            content: Content::Link(target),
            companions,
        })
    }

    /// Whether no earlier system has a game file called `file`. It doesn't depend on which games
    /// are enabled, so a game keeps its file name, and its saves.
    fn is_first_with_name(&self, file: &str, system: &System, systems: &Systems) -> bool {
        systems
            .library
            .iter()
            .take_while(|other| other.name != system.name)
            .flat_map(|other| &other.folders)
            .all(|folder| !self.sources.library.join(folder).join(file).exists())
    }

    fn steam_game(&self, key: &GameKey) -> Option<Stocked> {
        let app_id: u32 = key.id.parse().ok()?;
        let name = steam::manifest_name(&self.sources.steam, &key.id)?;
        let command = format!("{STEAM_RUN} {app_id}");
        // While Steam updates a game, its state is the same as during a first install.
        let is_known = || {
            let launcher = self.all.join(launcher_file(&file_stem_of(&name)));
            fs::read_to_string(launcher).is_ok_and(|text| text == launcher_text(&command))
        };
        if !steam::is_installed(&self.sources.steam, app_id) && !is_known() {
            return None;
        }
        Some(launched(
            key,
            &name,
            command,
            Some(Artwork::Steam { app_id }),
        ))
    }

    /// Makes `all` hold the files of `games`. A file that can't be changed is logged.
    fn fill(&self, games: &[Stocked]) -> io::Result<()> {
        self.prepare_folders()?;
        let mut wanted = HashMap::from([(
            PLACEHOLDER_FILE.to_owned(),
            Content::Launcher(PLACEHOLDER_COMMAND.to_owned()),
        )]);
        for game in games {
            wanted.insert(game.entry.file.clone(), game.content.clone());
            for (file, target) in &game.companions {
                wanted.insert(file.clone(), Content::Link(target.clone()));
            }
        }
        let shown = self.shown_files()?;
        let logged = |path: &Path, result: io::Result<()>| {
            if let Err(error) = result {
                error!("{}: {error}", path.display());
            }
        };
        for entry in fs::read_dir(&self.all)? {
            let path = entry?.path();
            let is_kept = file_name(&path)
                .is_some_and(|file| wanted.contains_key(&file) || shown.contains(&file));
            if !is_kept {
                logged(&path, fs::remove_file(&path));
            }
        }
        for (file, content) in &wanted {
            let path = self.all.join(file);
            logged(&path, put(&path, content));
        }
        Ok(())
    }

    /// Creates `all`, and `shown` as its owner's.
    fn prepare_folders(&self) -> io::Result<()> {
        fs::create_dir_all(&self.all)?;
        fs::create_dir_all(&self.shown)?;
        if fs::metadata(&self.shown)?.uid() != self.shown_owner {
            chown(&self.shown, Some(self.shown_owner), Some(self.shown_owner))?;
        }
        Ok(())
    }

    /// The files of `all` that ES-DE's folder links to.
    fn shown_files(&self) -> io::Result<HashSet<String>> {
        Ok(fs::read_dir(&self.shown)?
            .filter_map(Result::ok)
            .filter_map(|entry| fs::read_link(entry.path()).ok())
            .filter(|target| target.parent() == Some(&self.all))
            .filter_map(|target| file_name(&target))
            .collect())
    }

    fn write_enabled(&self, games: &[Stocked]) -> io::Result<Enabled> {
        let placeholder = launcher_entry(PLACEHOLDER_NAME, None);
        let file = EnabledFile {
            games: games
                .iter()
                .map(|game| &game.entry)
                .chain([&placeholder])
                .collect(),
        };
        let text = serde_json::to_string_pretty(&file)?;
        if fs::read_to_string(&self.enabled_file).is_ok_and(|current| current == text) {
            return Ok(Enabled::Unchanged);
        }
        if let Some(folder) = self.enabled_file.parent() {
            fs::create_dir_all(folder)?;
        }
        replace_file(&self.enabled_file, &text)?;
        Ok(Enabled::Changed)
    }
}

/// The entry of a game with a launcher, whose file is named after its title.
fn launcher_entry(name: &str, artwork: Option<Artwork>) -> Entry {
    Entry {
        file: launcher_file(&file_stem_of(name)),
        name: name.to_owned(),
        emulator: LAUNCHER_EMULATOR.to_owned(),
        artwork,
        discs: Vec::new(),
    }
}

fn launched(key: &GameKey, name: &str, command: String, artwork: Option<Artwork>) -> Stocked {
    Stocked {
        key: key.clone(),
        entry: launcher_entry(name, artwork),
        content: Content::Launcher(command),
        companions: BTreeMap::new(),
    }
}

fn scummvm_game(key: &GameKey, lookup: &Lookup) -> Option<Stocked> {
    // The target goes into a shell script.
    let is_plain = |byte: u8| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte);
    let target = lookup
        .scummvm
        .get(&key.id)
        .filter(|target| target.id.bytes().all(is_plain))?;
    let shown = lookup.systems.scummvm_game(&target.id);
    let name = shown.map_or(&target.description, |game| &game.title);
    let artwork = shown
        .and_then(|game| game.artwork_app_id)
        .map(|app_id| Artwork::Steam { app_id });
    let command = format!("{SCUMMVM_RUN} {}", target.id);
    Some(launched(key, name, command, artwork))
}

/// Makes `path` hold `content`, unless it does already.
fn put(path: &Path, content: &Content) -> io::Result<()> {
    let is_there = match content {
        Content::Link(target) => fs::read_link(path).is_ok_and(|current| current == *target),
        Content::Launcher(command) => {
            fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
                && fs::read_to_string(path).is_ok_and(|text| text == launcher_text(command))
        }
    };
    if is_there {
        return Ok(());
    }
    if fs::symlink_metadata(path).is_ok() {
        fs::remove_file(path)?;
    }
    match content {
        Content::Link(target) => symlink(target, path),
        Content::Launcher(command) => {
            fs::write(path, launcher_text(command))?;
            fs::set_permissions(path, fs::Permissions::from_mode(0o755))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    const SNES: &str = "Nintendo - SNES";
    const GENESIS: &str = "Sega - Genesis";

    fn write(path: &Path, content: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// The console's own configuration, on a small library.
    fn shelf(name: &str) -> Shelf {
        let root = test_dir(name);
        let shelf = Shelf {
            sources: Sources {
                library: root.join("library"),
                systems: root.join("systems.toml"),
                scummvm_ini: root.join("scummvm.ini"),
                steam: root.join("Steam"),
            },
            games_conf: root.join("games.conf"),
            all: root.join("roms/all"),
            shown: root.join("roms/games"),
            shown_owner: fs::metadata(&root).unwrap().uid(),
            enabled_file: root.join("menu/enabled.json"),
        };
        write(
            &shelf.sources.systems,
            include_str!("../../rootfs/etc/gamekid/systems.toml"),
        );
        for file in [
            "Nintendo - SNES/Kirby Super Star (USA).zip",
            "Nintendo - SNES/Aladdin (USA).zip",
            "Sega - Genesis/Aladdin (USA).zip",
            "Sony - PS1 (L-Z)/Two Discs (Europe) (Disc 1).chd",
            "Sony - PS1 (L-Z)/Two Discs (Europe) (Disc 1).sbi",
            "Sony - PS1 (L-Z)/Two Discs (Europe) (Disc 2).chd",
        ] {
            write(&shelf.sources.library.join(file), "");
        }
        write(
            &shelf
                .sources
                .library
                .join("Sony - PS1 (L-Z)/Two Discs (Europe).m3u"),
            "Two Discs (Europe) (Disc 1).chd\r\nTwo Discs (Europe) (Disc 2).chd\r\n",
        );
        write(
            &shelf.sources.scummvm_ini,
            "[freddi-win-fr]\ndescription=Freddi Fish 1 (Windows/French)\n",
        );
        for (app_id, name, flags) in [
            (1_808_680, "Snufkin: Melody of Moominvalley", 4),
            (7, "Installing", 1026),
        ] {
            write_manifest(&shelf, app_id, name, flags);
        }
        shelf
    }

    fn write_manifest(shelf: &Shelf, app_id: u32, name: &str, flags: u32) {
        write(
            &shelf
                .sources
                .steam
                .join(format!("steamapps/appmanifest_{app_id}.acf")),
            &format!("\t\"name\"\t\t\"{name}\"\n\t\"StateFlags\"\t\t\"{flags}\"\n"),
        );
    }

    fn key(kind: GameKind, id: &str) -> GameKey {
        GameKey {
            kind,
            id: id.into(),
        }
    }

    fn rom(folder: &str, file: &str) -> GameKey {
        key(GameKind::Retroarch, &format!("{folder}/{file}"))
    }

    fn files(folder: &Path) -> Vec<String> {
        let mut files: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        files
    }

    fn enabled_json(shelf: &Shelf) -> serde_json::Value {
        serde_json::from_str(&fs::read_to_string(&shelf.enabled_file).unwrap()).unwrap()
    }

    #[test]
    fn links_and_launchers() {
        let shelf = shelf("shelf-content");
        let stock = shelf.restock(Some(&[
            rom(SNES, "Kirby Super Star (USA).zip"),
            rom("Sony - PS1 (L-Z)", "Two Discs (Europe).m3u"),
            key(GameKind::Steam, "1808680"),
            key(GameKind::Steam, "7"),
            key(GameKind::Steam, "8"),
            key(GameKind::Scummvm, "freddi-win-fr"),
            rom(SNES, "Not Here (USA).zip"),
        ]));
        assert_eq!(stock.enabled, Enabled::Changed);
        assert_eq!(
            files(&shelf.all),
            [
                PLACEHOLDER_FILE,
                "Kirby Super Star (USA).zip",
                "Marine Malice et le mystère des graines d'algues.sh",
                "Snufkin - Melody of Moominvalley.sh",
                "Two Discs (Europe) (Disc 1).chd",
                "Two Discs (Europe) (Disc 1).sbi",
                "Two Discs (Europe) (Disc 2).chd",
                "Two Discs (Europe).m3u",
            ]
        );
        assert_eq!(
            fs::read_link(shelf.all.join("Kirby Super Star (USA).zip")).unwrap(),
            shelf
                .sources
                .library
                .join("Nintendo - SNES/Kirby Super Star (USA).zip")
        );
        let launcher = shelf.all.join("Snufkin - Melody of Moominvalley.sh");
        assert_eq!(
            fs::read_to_string(&launcher).unwrap(),
            "#!/bin/sh\nexec gamekid-steam-run 1808680\n"
        );
        assert_eq!(
            fs::metadata(&launcher).unwrap().permissions().mode() & 0o777,
            0o755
        );
        let playlist = stock
            .games
            .iter()
            .find(|game| is_playlist(Path::new(&game.files[0])));
        assert_eq!(playlist.unwrap().files.len(), 4);
        assert_eq!(stock.games.len(), 4);

        let enabled = enabled_json(&shelf);
        assert_eq!(
            enabled["games"][0],
            serde_json::json!({
                "file": "Kirby Super Star (USA).zip",
                "name": "Kirby Super Star",
                "emulator": "SNES",
                "artwork": {
                    "source": "libretro",
                    "repository": "Nintendo_-_Super_Nintendo_Entertainment_System",
                    "rom": "Kirby Super Star (USA)"
                },
                "discs": []
            })
        );
        assert_eq!(
            enabled["games"][1]["discs"],
            serde_json::json!([
                "Two Discs (Europe) (Disc 1).chd",
                "Two Discs (Europe) (Disc 2).chd"
            ])
        );
        assert_eq!(
            enabled["games"][2],
            serde_json::json!({
                "file": "Marine Malice et le mystère des graines d'algues.sh",
                "name": "Marine Malice et le mystère des graines d'algues",
                "emulator": "Script",
                "artwork": {"source": "steam", "app_id": 283_940},
                "discs": []
            })
        );
        assert_eq!(enabled["games"][4]["file"], PLACEHOLDER_FILE);
    }

    /// The files that games.conf's games had before the shelf: ES-DE's play counts and artwork, and
    /// the saves, go by these names.
    #[test]
    fn the_first_games_keep_their_file_names() {
        let shelf = shelf("shelf-names");
        let conf = include_str!("../../rootfs/etc/gamekid/games.conf");
        let games: Vec<GameKey> = listed_games(conf).map(Result::unwrap).collect();
        for game in games
            .iter()
            .filter(|game| game.kind == GameKind::Retroarch && !is_playlist(Path::new(&game.id)))
        {
            write(&shelf.sources.library.join(&game.id), "");
        }
        write_manifest(&shelf, 3_256_150, "Moomintroll: Winter's Warmth", 4);
        write_manifest(&shelf, 1_055_540, "A Short Hike", 4);
        write(&shelf.games_conf, conf);
        // Every line of games.conf but Spyro's.
        let stock = shelf.restock(None);
        assert_eq!(stock.games.len(), games.len() - 1);
        for file in [
            "A Short Hike.sh",
            "Marine Malice et le mystère des graines d'algues.sh",
            "Moomintroll - Winter's Warmth.sh",
            "Snufkin - Melody of Moominvalley.sh",
            "Sonic The Hedgehog (USA, Europe).zip",
            "Super Mario World 2 - Yoshi's Island (USA) (Rev 1).zip",
        ] {
            assert!(
                stock.games.iter().any(|game| game.files == [file]),
                "{file}"
            );
        }
    }

    #[test]
    fn games_with_the_same_file_name() {
        let shelf = shelf("shelf-same-name");
        let genesis = [rom(GENESIS, "Aladdin (USA).zip")];
        let both = [rom(SNES, "Aladdin (USA).zip"), genesis[0].clone()];
        let named = |keys: &[GameKey]| -> Vec<String> {
            let games = shelf.restock(Some(keys)).games;
            games.into_iter().flat_map(|game| game.files).collect()
        };
        // The same with or without the other one: the saves go by the file name.
        assert_eq!(named(&genesis), ["Aladdin (USA) (Mega Drive).zip"]);
        assert_eq!(
            named(&both),
            ["Aladdin (USA).zip", "Aladdin (USA) (Mega Drive).zip"]
        );
        let enabled = enabled_json(&shelf);
        assert_eq!(enabled["games"][1]["name"], "Aladdin (Mega Drive)");
        assert_eq!(enabled["games"][1]["artwork"]["rom"], "Aladdin (USA)");
        // Two launchers.
        write_manifest(
            &shelf,
            283_940,
            "Marine Malice et le mystère des graines d'algues",
            4,
        );
        assert_eq!(
            named(&[
                key(GameKind::Steam, "283940"),
                key(GameKind::Scummvm, "freddi-win-fr")
            ]),
            [
                "Marine Malice et le mystère des graines d'algues.sh",
                "Marine Malice et le mystère des graines d'algues (283940).sh"
            ]
        );
    }

    #[test]
    fn a_disabled_game_keeps_its_file_while_es_de_shows_it() {
        let shelf = shelf("shelf-disabled");
        let file = "Kirby Super Star (USA).zip";
        shelf.restock(Some(&[rom(SNES, file), rom(SNES, "Aladdin (USA).zip")]));
        symlink(shelf.all.join(file), shelf.shown.join(file)).unwrap();
        assert_eq!(shelf.restock(Some(&[])).enabled, Enabled::Changed);
        assert_eq!(files(&shelf.all), [PLACEHOLDER_FILE, file]);
        assert_eq!(shelf.restock(Some(&[])).enabled, Enabled::Unchanged);
        fs::remove_file(shelf.shown.join(file)).unwrap();
        shelf.restock(Some(&[]));
        assert_eq!(files(&shelf.all), [PLACEHOLDER_FILE]);
    }

    #[test]
    fn a_steam_game_stays_during_its_updates() {
        let shelf = shelf("shelf-steam-update");
        let snufkin = [key(GameKind::Steam, "1808680")];
        assert_eq!(shelf.restock(Some(&snufkin)).games.len(), 1);
        write_manifest(&shelf, 1_808_680, "Snufkin: Melody of Moominvalley", 1026);
        assert_eq!(shelf.restock(Some(&snufkin)).games.len(), 1);
        fs::remove_file(
            shelf
                .sources
                .steam
                .join("steamapps/appmanifest_1808680.acf"),
        )
        .unwrap();
        assert_eq!(shelf.restock(Some(&snufkin)).games.len(), 0);
    }

    #[test]
    fn a_broken_configuration_leaves_the_other_games() {
        let shelf = shelf("shelf-broken");
        write(&shelf.sources.systems, "not toml");
        let stock = shelf.restock(Some(&[
            rom(SNES, "Kirby Super Star (USA).zip"),
            key(GameKind::Steam, "1808680"),
        ]));
        assert_eq!(stock.games.len(), 1);
        assert_eq!(
            files(&shelf.all),
            [PLACEHOLDER_FILE, "Snufkin - Melody of Moominvalley.sh"]
        );
    }
}
