//! One-time imports of a console's former files. `players.toml`: every player becomes a service
//! player with their cartridges; one without caps is unlimited. `games.conf`: every game is enabled
//! for everyone. And of a table of ratings.

use std::collections::{BTreeMap, HashSet};

use gamekid_admin_api::{GameEdit, Likelihood, Rating};
use gamekid_core::games_conf::{BadLine, listed_games};
use gamekid_core::{Access, Audience, Caps, CartridgeUid, DayStart, GameKey, GameKind, Handover, Problem};
use serde::Deserialize;

use crate::store::{EditError, PlayerFields, Store};

#[derive(Debug, Deserialize)]
struct PlayersFile {
    day_start: Option<DayStart>,
    idle_lock_min: Option<u32>,
    #[serde(default)]
    players: BTreeMap<String, FilePlayer>,
}

#[derive(Debug, Deserialize)]
struct FilePlayer {
    colour: [u8; 3],
    #[serde(default)]
    cartridges: Vec<String>,
    /// `None`: unlimited.
    caps: Option<FileCaps>,
}

/// Minutes.
#[derive(Debug, Deserialize)]
struct FileCaps {
    session: u32,
    daily: u32,
    wait: u32,
}

/// What an import did, by player name.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub imported: Vec<String>,
    /// A current player has that name already.
    pub skipped_existing: Vec<String>,
    /// Validity problems left in the configuration.
    pub problems: Vec<Problem>,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("players file: {0}")]
    Parse(#[from] toml::de::Error),
    #[error("player {name}: {source}")]
    Edit { name: String, source: EditError },
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
}

/// Imports the players file's text into `store`. `day_start` and `idle_lock_min` replace the
/// service's.
pub fn import(store: &mut Store, text: &str, now: f64) -> Result<Summary, ImportError> {
    let file: PlayersFile = toml::from_str(text)?;
    let mut summary = Summary::default();
    let mut settings = store.settings()?;
    settings.day_start = file.day_start.unwrap_or(settings.day_start);
    settings.idle_lock_min = file.idle_lock_min.unwrap_or(settings.idle_lock_min);
    store.set_settings(&settings).map_err(|source| ImportError::Edit { name: "(settings)".to_owned(), source })?;
    let existing: Vec<String> = store.players()?.into_iter().map(|player| player.name).collect();
    for (name, player) in file.players {
        if existing.contains(&name) {
            summary.skipped_existing.push(name);
            continue;
        }
        let fields = PlayerFields {
            name: name.clone(),
            colour: player.colour,
            caps: player.caps.map(|caps| Caps { session_min: caps.session, daily_min: caps.daily, wait_min: caps.wait }),
        };
        let edit_error = |source| ImportError::Edit { name: name.clone(), source };
        let id = store.create_player(&fields, now).map_err(edit_error)?;
        for uid in player.cartridges {
            store.assign_cartridge(&CartridgeUid(uid.to_lowercase()), &id).map_err(edit_error)?;
        }
        summary.imported.push(name);
    }
    summary.problems = store.configuration()?.problems();
    Ok(summary)
}

#[derive(Debug, thiserror::Error)]
pub enum GamesImportError {
    #[error(transparent)]
    BadLine(#[from] BadLine),
    #[error(transparent)]
    Edit(#[from] EditError),
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
}

/// Enables the games of a `games.conf` text for everyone, except those that are enabled already.
/// Returns the games that it enabled.
pub fn import_games(store: &mut Store, text: &str) -> Result<Vec<GameKey>, GamesImportError> {
    let mut known: HashSet<GameKey> =
        store.configuration()?.games.into_iter().flatten().map(|game| game.key).collect();
    let mut new = Vec::new();
    for game in listed_games(text) {
        let game = game?;
        if known.insert(game.clone()) {
            new.push(game);
        }
    }
    let access = Access { audience: Audience::Everyone, handover: Handover::Continue };
    let edits: Vec<GameEdit> =
        new.iter().map(|key| GameEdit { key: key.clone(), access: Some(access.clone()) }).collect();
    store.edit_games(&edits)?;
    Ok(new)
}

#[derive(Debug, thiserror::Error)]
pub enum RatingsImportError {
    #[error("ratings file: no column {0:?} in its first line")]
    NoColumn(&'static str),
    #[error("ratings file, line {number}: {problem}")]
    BadLine { number: usize, problem: String },
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
}

/// Reads a tab-separated table whose first line names its columns (others are ignored).
fn read_ratings(text: &str) -> Result<Vec<(GameKey, Rating)>, RatingsImportError> {
    let mut lines = text.lines().enumerate();
    let header: Vec<&str> = lines.next().map(|(_, line)| line.split('\t').collect()).unwrap_or_default();
    let column = |name: &'static str| {
        header.iter().position(|column| *column == name).ok_or(RatingsImportError::NoColumn(name))
    };
    let (kind, id, note) = (column("kind")?, column("id")?, column("note")?);
    let (controls, xbox, n100) = (column("controls")?, column("xbox")?, column("n100")?);
    lines
        .filter(|(_, line)| !line.is_empty())
        .map(|(index, line)| {
            let bad_line = |problem: String| RatingsImportError::BadLine { number: index + 1, problem };
            let cells: Vec<&str> = line.split('\t').collect();
            if cells.len() != header.len() {
                return Err(bad_line(format!("{} cells, not {}", cells.len(), header.len())));
            }
            let game_kind = GameKind::from_name(cells[kind]);
            if game_kind == GameKind::Other || cells[id].is_empty() {
                return Err(bad_line(format!("no such game: {} {:?}", cells[kind], cells[id])));
            }
            let likelihood = |cell: usize| {
                Likelihood::from_name(cells[cell]).ok_or_else(|| bad_line(format!("{:?} is not yes, maybe or no", cells[cell])))
            };
            let rating = Rating {
                controls: likelihood(controls)?,
                xbox: likelihood(xbox)?,
                n100: likelihood(n100)?,
                note: cells[note].to_owned(),
            };
            Ok((GameKey { kind: game_kind, id: cells[id].to_owned() }, rating))
        })
        .collect()
}

/// Rates the games of a table (columns `kind`, `id`, `controls`, `xbox`, `n100`, `note`), or none if a
/// line is wrong. Returns how many.
pub fn import_ratings(store: &mut Store, text: &str) -> Result<usize, RatingsImportError> {
    let ratings = read_ratings(text)?;
    store.rate_games(&ratings)?;
    Ok(ratings.len())
}
