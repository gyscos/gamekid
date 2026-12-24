//! What the Steam client keeps in its folder: the account's games and which are installed.
//!
//! - `appcache/packageinfo.vdf`: the account's packages, in Steam's binary key-values. Only their
//!   lists of app ids are read.
//! - `appcache/appinfo/appinfo_XX.vdf`: the details of apps. A header, an index of the apps, a table
//!   of key names, then per app a checksum and key-values whose keys are indexes in the table.
//! - `steamapps/appmanifest_<app id>.acf`: an installed app, in text.

use std::collections::{HashMap, HashSet};
use std::io::ErrorKind;
use std::path::Path;

use log::warn;

const APP_INFO_MAGIC: u32 = 0x0756_442a;
const APP_INFO_HEADER_LEN: usize = 44;
/// Offsets of the header's fields.
const APP_COUNT_AT: usize = 16;
const INDEX_LEN_AT: usize = 20;
const KEYS_LEN_AT: usize = 28;
/// Each app's block starts with a checksum.
const CHECKSUM_LEN: usize = 20;
/// The app type of games (as opposed to DLC, tools, demos...), in lower case.
const GAME_TYPE: &str = "game";
/// `StateFlags` bit of an app that is ready to play.
const FULLY_INSTALLED: u32 = 4;

/// A game of the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SteamGame {
    pub app_id: u32,
    pub name: String,
}

/// The types of a binary key-value.
mod value {
    pub const OBJECT: u8 = 0;
    pub const TEXT: u8 = 1;
    pub const INT32: u8 = 2;
    pub const FLOAT32: u8 = 3;
    pub const COLOUR: u8 = 6;
    pub const UINT64: u8 = 7;
    pub const END: u8 = 8;
    pub const INT64: u8 = 10;
}

/// Reads binary data from its start; `None` at its end.
struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.rest.split_at_checked(length)?;
        self.rest = rest;
        Some(taken)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    /// A `u32` that is an offset or a length.
    fn size(&mut self) -> Option<usize> {
        usize::try_from(self.u32()?).ok()
    }

    /// Up to the next zero byte, which it skips.
    fn text(&mut self) -> Option<String> {
        let length = self.rest.iter().position(|byte| *byte == 0)?;
        let text = String::from_utf8_lossy(self.take(length)?).into_owned();
        self.take(1)?;
        Some(text)
    }
}

fn size_at(data: &[u8], offset: usize) -> Option<usize> {
    Reader {
        rest: data.get(offset..)?,
    }
    .size()
}

/// The app ids of every package in `packageinfo.vdf`.
fn package_apps(data: &[u8]) -> HashSet<u32> {
    const LIST: &[u8] = b"\0appids\0";
    let mut apps = HashSet::new();
    for start in data
        .windows(LIST.len())
        .enumerate()
        .filter(|(_, window)| *window == LIST)
        .map(|(start, _)| start + LIST.len())
    {
        let mut reader = Reader {
            rest: &data[start..],
        };
        while reader.byte() == Some(value::INT32) {
            let Some(app_id) = reader.text().and_then(|_| reader.u32()) else {
                break;
            };
            apps.insert(app_id);
        }
    }
    apps
}

/// The name of the app in `block` if it is a game: `common/name`, with `common/type` a game.
fn game_name(block: &[u8], keys: &[String]) -> Option<String> {
    let mut reader = Reader {
        rest: block.get(CHECKSUM_LEN..)?,
    };
    let mut path: Vec<&str> = Vec::new();
    let mut name = None;
    let mut is_game = false;
    loop {
        let kind = reader.byte()?;
        if kind == value::END {
            // The end of "common", or of everything.
            if path.pop().is_none_or(|ended| ended == "common") {
                return name.filter(|_| is_game);
            }
            continue;
        }
        let key = keys.get(reader.size()?)?.as_str();
        match kind {
            value::OBJECT => path.push(key),
            value::TEXT => {
                let text = reader.text()?;
                if path.last() == Some(&"common") {
                    match key {
                        "name" => name = Some(text.trim().to_owned()),
                        "type" => is_game = text.eq_ignore_ascii_case(GAME_TYPE),
                        _ => {}
                    }
                }
            }
            value::INT32 | value::FLOAT32 | value::COLOUR => {
                reader.take(4)?;
            }
            value::UINT64 | value::INT64 => {
                reader.take(8)?;
            }
            _ => return None,
        }
    }
}

/// The names of the games in an `appinfo_XX.vdf`, by app id; `None` if it isn't in the known format.
fn app_info_games(data: &[u8]) -> Option<HashMap<u32, String>> {
    if size_at(data, 0)? != APP_INFO_MAGIC as usize {
        return None;
    }
    let index = data
        .get(APP_INFO_HEADER_LEN..)?
        .get(..size_at(data, INDEX_LEN_AT)?)?;
    let after_index = &data[APP_INFO_HEADER_LEN + index.len()..];
    let (keys, blocks) = after_index.split_at_checked(size_at(data, KEYS_LEN_AT)?)?;
    let keys: Vec<String> = keys
        .split(|byte| *byte == 0)
        .map(|key| String::from_utf8_lossy(key).to_lowercase())
        .collect();
    let mut games = HashMap::new();
    let mut index = Reader { rest: index };
    for _ in 0..size_at(data, APP_COUNT_AT)? {
        let app_id = index.u32()?;
        let (offset, length) = (index.size()?, index.size()?);
        // The rest of the entry: checksums, dates.
        let rest_length = index.size()?;
        index.take(rest_length)?;
        let block = blocks.get(offset..)?.get(..length)?;
        if let Some(name) = game_name(block, &keys) {
            games.insert(app_id, name);
        }
    }
    Some(games)
}

/// The account's games, installed or not; none if Steam never ran here.
pub fn owned_games(steam: &Path) -> std::io::Result<Vec<SteamGame>> {
    let owned = match std::fs::read(steam.join("appcache/packageinfo.vdf")) {
        Ok(data) => package_apps(&data),
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut games = Vec::new();
    for entry in std::fs::read_dir(steam.join("appcache/appinfo"))? {
        let path = entry?.path();
        let Some(found) = app_info_games(&std::fs::read(&path)?) else {
            warn!("{}: not in the known format", path.display());
            continue;
        };
        games.extend(
            found
                .into_iter()
                .filter(|(app_id, _)| owned.contains(app_id))
                .map(|(app_id, name)| SteamGame { app_id, name }),
        );
    }
    Ok(games)
}

/// The text of an app's manifest: `None` if the app is neither installed nor being installed.
fn manifest(steam: &Path, app_id: &str) -> Option<String> {
    std::fs::read_to_string(steam.join(format!("steamapps/appmanifest_{app_id}.acf"))).ok()
}

/// The app's name in its manifest, if it has one.
pub fn manifest_name(steam: &Path, app_id: &str) -> Option<String> {
    manifest(steam, app_id)?.lines().find_map(|line| {
        let fields: Vec<&str> = line.split('"').collect();
        // "\t\"name\"\t\t\"A Short Hike\"" splits into ["\t", "name", "\t\t", "A Short Hike", ""]
        (fields.len() == 5 && fields[1] == "name").then(|| fields[3].to_owned())
    })
}

pub fn is_installed(steam: &Path, app_id: u32) -> bool {
    manifest(steam, &app_id.to_string()).is_some_and(|text| {
        text.lines()
            .filter_map(|line| line.trim().strip_prefix("\"StateFlags\""))
            .filter_map(|value| value.trim().trim_matches('"').parse::<u32>().ok())
            .any(|flags| flags & FULLY_INSTALLED != 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    /// The table of key names of the tests' files.
    const KEYS: [&str; 6] = ["appinfo", "appid", "common", "name", "type", "extended"];

    fn text(key: u32, value: &str) -> Vec<u8> {
        [
            &[value::TEXT],
            &key.to_le_bytes()[..],
            value.as_bytes(),
            b"\0",
        ]
        .concat()
    }

    /// An app's block, with a nested object before and a second name after its common part.
    fn block(app_id: u32, name: &str, kind: &str) -> Vec<u8> {
        let object = |key: u32| [&[value::OBJECT], &key.to_le_bytes()[..]].concat();
        let end = vec![value::END];
        [
            vec![0xff; CHECKSUM_LEN],
            object(0),
            [
                &[value::INT32],
                &1u32.to_le_bytes()[..],
                &app_id.to_le_bytes(),
            ]
            .concat(),
            object(2),
            text(3, name),
            object(5),
            text(3, "not the name"),
            end.clone(),
            text(4, kind),
            end.clone(),
            end.clone(),
            end,
        ]
        .concat()
    }

    fn app_info(apps: &[(u32, &str, &str)]) -> Vec<u8> {
        let keys: Vec<u8> = KEYS
            .iter()
            .flat_map(|key| [key.as_bytes(), b"\0"].concat())
            .collect();
        let mut index = Vec::new();
        let mut blocks = Vec::new();
        for (app_id, name, kind) in apps {
            let block = block(*app_id, name, kind);
            // Entries differ in length.
            let rest_length = if app_id % 20 == 0 { 68 } else { 64 };
            index.extend(app_id.to_le_bytes());
            for field in [blocks.len(), block.len(), rest_length] {
                index.extend(u32::try_from(field).unwrap().to_le_bytes());
            }
            index.extend(vec![0; rest_length]);
            blocks.extend(block);
        }
        let mut header = vec![0; APP_INFO_HEADER_LEN];
        for (at, field) in [
            (0, APP_INFO_MAGIC as usize),
            (APP_COUNT_AT, apps.len()),
            (INDEX_LEN_AT, index.len()),
            (KEYS_LEN_AT, keys.len()),
        ] {
            header[at..at + 4].copy_from_slice(&u32::try_from(field).unwrap().to_le_bytes());
        }
        [header, index, keys, blocks].concat()
    }

    fn package(apps: &[u32]) -> Vec<u8> {
        let mut data = b"\x02packageid\0\0\0\0\0\0appids\0".to_vec();
        for (index, app_id) in apps.iter().enumerate() {
            data.push(value::INT32);
            data.extend(index.to_string().bytes());
            data.push(0);
            data.extend(app_id.to_le_bytes());
        }
        data.push(value::END);
        data
    }

    #[test]
    fn the_games_of_the_account() {
        let steam = test_dir("steam-owned");
        assert_eq!(owned_games(&steam).unwrap(), [], "Steam never ran");
        std::fs::create_dir_all(steam.join("appcache/appinfo")).unwrap();
        let packages = [package(&[10, 20]), package(&[30])].concat();
        std::fs::write(steam.join("appcache/packageinfo.vdf"), packages).unwrap();
        let first = app_info(&[
            (10, "A Game", "Game"),
            (20, "Its Music", "music"),
            (99, "Not owned", "game"),
        ]);
        std::fs::write(steam.join("appcache/appinfo/appinfo_00.vdf"), first).unwrap();
        let second = app_info(&[(30, "Other Game", "game")]);
        std::fs::write(steam.join("appcache/appinfo/appinfo_01.vdf"), second).unwrap();
        std::fs::write(steam.join("appcache/appinfo/appinfo_02.vdf"), "unknown").unwrap();
        let mut games = owned_games(&steam).unwrap();
        games.sort_by_key(|game| game.app_id);
        let names: Vec<(u32, &str)> = games
            .iter()
            .map(|game| (game.app_id, game.name.as_str()))
            .collect();
        assert_eq!(names, [(10, "A Game"), (30, "Other Game")]);
    }

    #[test]
    fn a_cut_file_is_refused() {
        let data = app_info(&[(10, "A Game", "game")]);
        assert!(app_info_games(&data).is_some());
        for length in 0..data.len() {
            // No panic; the block itself may be cut only in its last bytes.
            let _ = app_info_games(&data[..length]);
        }
        assert_eq!(app_info_games(&data[..APP_INFO_HEADER_LEN + 10]), None);
    }

    #[test]
    fn installed_apps() {
        let steam = test_dir("steam-installed");
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        let manifest = |app_id: u32, flags: u32| {
            let text = format!("\"AppState\"\n{{\n\t\"StateFlags\"\t\t\"{flags}\"\n}}\n");
            std::fs::write(
                steam.join(format!("steamapps/appmanifest_{app_id}.acf")),
                text,
            )
            .unwrap();
        };
        manifest(1, 4);
        manifest(2, 1026); // being installed
        manifest(3, 6); // installed, with an update waiting
        assert!(is_installed(&steam, 1));
        assert!(!is_installed(&steam, 2));
        assert!(is_installed(&steam, 3));
        assert!(!is_installed(&steam, 4));
        std::fs::write(
            steam.join("steamapps/appmanifest_5.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"5\"\n\t\"name\"\t\t\"A Short Hike\"\n}\n",
        )
        .unwrap();
        assert_eq!(manifest_name(&steam, "5").as_deref(), Some("A Short Hike"));
        assert_eq!(manifest_name(&steam, "4"), None);
    }
}
