//! The validity rules of the configuration document (PROTOCOL.md, "Validity").

use std::collections::HashSet;
use std::fmt;

use crate::protocol::{Audience, CapKind, CartridgeUid, Document, GameKey, MAX_CAP_MIN, PlayerId};

/// One way in which a document breaks the rules.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Problem {
    DuplicatePlayer(PlayerId),
    EmptyPlayerId,
    DuplicateCartridge(CartridgeUid),
    /// Not lower-case hex.
    MalformedCartridge(CartridgeUid),
    /// Every cap is > 0 and <= [`MAX_CAP_MIN`].
    CapOutOfRange { player: PlayerId, cap: CapKind, minutes: u32 },
    UnknownTimezone(String),
    /// Two access records for one game.
    DuplicateGame(GameKey),
    /// A game is for a player who isn't in the document.
    UnknownGamePlayer { game: GameKey, player: PlayerId },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicatePlayer(id) => write!(f, "player id {id} is used twice"),
            Self::EmptyPlayerId => f.write_str("a player has an empty id"),
            Self::DuplicateCartridge(uid) => write!(f, "cartridge {uid} belongs to two players"),
            Self::MalformedCartridge(uid) => write!(f, "cartridge {uid:?} is not lower-case hex"),
            Self::CapOutOfRange { player, cap, minutes } => {
                write!(f, "{} of player {player} is {minutes}, not within 1..={MAX_CAP_MIN}", cap.field())
            }
            Self::UnknownTimezone(name) => write!(f, "unknown timezone {name:?}"),
            Self::DuplicateGame(game) => write!(f, "the game {game} is there twice"),
            Self::UnknownGamePlayer { game, player } => write!(f, "the game {game} is for an unknown player {player}"),
        }
    }
}

impl Document {
    /// Everything that makes this document invalid; empty if it is valid.
    /// (`day_start` is checked when the document is read: a [`crate::DayStart`] is always valid.)
    pub fn problems(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if jiff::tz::TimeZone::get(&self.timezone).is_err() {
            problems.push(Problem::UnknownTimezone(self.timezone.clone()));
        }
        let mut ids = HashSet::new();
        let mut uids = HashSet::new();
        for player in &self.players {
            if player.id.0.is_empty() {
                problems.push(Problem::EmptyPlayerId);
            }
            if !ids.insert(&player.id) {
                problems.push(Problem::DuplicatePlayer(player.id.clone()));
            }
            for uid in &player.cartridges {
                if !uid.is_well_formed() {
                    problems.push(Problem::MalformedCartridge(uid.clone()));
                }
                if !uids.insert(uid) {
                    problems.push(Problem::DuplicateCartridge(uid.clone()));
                }
            }
            let Some(caps) = player.caps else { continue };
            for cap in CapKind::ALL {
                let minutes = caps.get(cap);
                if minutes == 0 || minutes > MAX_CAP_MIN {
                    problems.push(Problem::CapOutOfRange { player: player.id.clone(), cap, minutes });
                }
            }
        }
        let mut games = HashSet::new();
        for game in self.games.iter().flatten() {
            if !games.insert(&game.key) {
                problems.push(Problem::DuplicateGame(game.key.clone()));
            }
            let Audience::Only(players) = &game.access.audience else { continue };
            for player in players.iter().filter(|player| !ids.contains(player)) {
                problems.push(Problem::UnknownGamePlayer { game: game.key.clone(), player: player.clone() });
            }
        }
        problems
    }
}
