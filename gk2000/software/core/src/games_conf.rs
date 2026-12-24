//! `/etc/gamekid/games.conf`: the games that a console shows until its first configuration that says
//! which games are enabled. One game per line: `steam APP_ID ...`, `scummvm TARGET ...`, or
//! `SYSTEM LIBRARY_PATH`. Empty lines and `#` comments don't count.

use std::fmt;

use crate::{GameKey, GameKind};

/// A line of `games.conf` that is not a system and a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadLine {
    /// From 1.
    pub number: usize,
    pub line: String,
}

impl fmt::Display for BadLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "games file, line {}: {:?} is not a system and a game", self.number, self.line)
    }
}

impl std::error::Error for BadLine {}

fn listed_game(line: &str) -> Option<GameKey> {
    let (system, rest) = line.split_once(char::is_whitespace)?;
    let rest = rest.trim();
    let first_word = rest.split_whitespace().next()?;
    Some(match system {
        "steam" => GameKey { kind: GameKind::Steam, id: first_word.to_owned() },
        "scummvm" => GameKey { kind: GameKind::Scummvm, id: first_word.to_owned() },
        _ => GameKey { kind: GameKind::Retroarch, id: rest.to_owned() },
    })
}

/// The games of a `games.conf` text, in its order.
pub fn listed_games(text: &str) -> impl Iterator<Item = Result<GameKey, BadLine>> {
    text.lines()
        .enumerate()
        .map(|(index, line)| (index + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(number, line)| listed_game(line).ok_or_else(|| BadLine { number, line: line.to_owned() }))
}
