//! Who may play and under which settings: the service's last valid document, or, before the first
//! one, players.toml's settings and nobody.

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use gamekid_core::{CartridgeUid, Document, Play, PlayDays, Player, PlayerId, Problem};

use crate::access::GameRules;
use crate::config::Fallback;

/// Where the settings come from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Document {
        rev: u64,
    },
    /// No valid document was ever received: players.toml's settings, no players.
    Fallback,
}

/// A document that the console refuses (it keeps its previous one).
#[derive(Debug)]
pub enum DocumentError {
    Parse(serde_json::Error),
    Invalid(Vec<Problem>),
}

impl fmt::Display for DocumentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(error) => write!(f, "unreadable document: {error}"),
            Self::Invalid(problems) => {
                let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
                write!(f, "invalid document: {}", problems.join("; "))
            }
        }
    }
}

/// Reads a document and checks it against PROTOCOL.md's validity rules.
pub fn read_document(json: &str) -> Result<Document, DocumentError> {
    let document: Document = serde_json::from_str(json).map_err(DocumentError::Parse)?;
    let problems = document.problems();
    if !problems.is_empty() {
        return Err(DocumentError::Invalid(problems));
    }
    Ok(document)
}

#[derive(Debug, Clone)]
pub struct Roster {
    pub source: Source,
    pub days: PlayDays,
    pub idle_lock: Duration,
    pub games: GameRules,
    players: Vec<Player>,
    by_cartridge: HashMap<CartridgeUid, PlayerId>,
    /// Other consoles' play.
    remote_play: Vec<Play>,
}

impl Roster {
    /// players.toml's settings, and no players.
    pub fn fallback(fallback: &Fallback) -> Result<Self, gamekid_core::Error> {
        Ok(Self::build(
            Source::Fallback,
            PlayDays::new(fallback.day_start, &fallback.timezone)?,
            fallback.idle_lock_min,
            GameRules::Unmanaged,
            Vec::new(),
            Vec::new(),
        ))
    }

    /// A valid document (see [`read_document`]).
    pub fn from_document(document: Document) -> Result<Self, gamekid_core::Error> {
        let days = PlayDays::new(document.day_start, &document.timezone)?;
        let remote_play = document
            .remote_play
            .into_iter()
            .map(|remote| remote.play)
            .collect();
        Ok(Self::build(
            Source::Document { rev: document.rev },
            days,
            document.idle_lock_min,
            GameRules::new(document.games),
            document.players,
            remote_play,
        ))
    }

    fn build(
        source: Source,
        days: PlayDays,
        idle_lock_min: u32,
        games: GameRules,
        players: Vec<Player>,
        remote_play: Vec<Play>,
    ) -> Self {
        let by_cartridge = players
            .iter()
            .flat_map(|player| {
                player
                    .cartridges
                    .iter()
                    .map(|uid| (uid.clone(), player.id.clone()))
            })
            .collect();
        Self {
            source,
            days,
            idle_lock: Duration::from_secs(u64::from(idle_lock_min) * 60),
            games,
            players,
            by_cartridge,
            remote_play,
        }
    }

    pub fn players(&self) -> &[Player] {
        &self.players
    }

    pub fn player(&self, id: &PlayerId) -> Option<&Player> {
        self.players.iter().find(|player| &player.id == id)
    }

    pub fn player_with_cartridge(&self, uid: &CartridgeUid) -> Option<&Player> {
        self.player(self.by_cartridge.get(uid)?)
    }

    /// By name, ignoring case (for the `insert NAME` test command).
    pub fn player_named(&self, name: &str) -> Option<&Player> {
        self.players
            .iter()
            .find(|player| player.name.to_lowercase() == name.to_lowercase())
    }

    pub fn remote_play(&self) -> &[Play] {
        &self.remote_play
    }
}

#[cfg(test)]
mod tests {
    use gamekid_core::{Caps, DayStart, Game, GameKind, RemoteSegment};

    use super::*;

    fn document(rev: u64) -> Document {
        let player = |id: &str, caps: Option<Caps>, cartridge: &str| Player {
            id: PlayerId(id.into()),
            name: id.into(),
            colour: [9, 9, 9],
            caps,
            cartridges: vec![CartridgeUid(cartridge.into())],
            ..Player::default()
        };
        Document {
            rev,
            day_start: DayStart::new(5, 0).unwrap(),
            idle_lock_min: 3,
            timezone: "Europe/Paris".into(),
            players: vec![
                player(
                    "p_kid",
                    Some(Caps {
                        session_min: 5,
                        daily_min: 15,
                        wait_min: 20,
                    }),
                    "bb01",
                ),
                player("p_grown", None, "cc01"),
            ],
            ..Document::default()
        }
    }

    #[test]
    fn fallback_has_nobody() {
        let fallback = Fallback {
            day_start: DayStart::new(4, 0).unwrap(),
            idle_lock_min: 10,
            timezone: "America/New_York".into(),
        };
        let roster = Roster::fallback(&fallback).unwrap();
        assert_eq!(roster.source, Source::Fallback);
        assert_eq!(roster.idle_lock, Duration::from_secs(600));
        assert_eq!(roster.players(), []);
        assert_eq!(
            roster.player_with_cartridge(&CartridgeUid("bb01".into())),
            None
        );
    }

    #[test]
    fn reads_players_and_remote_play() {
        let mut document = document(7);
        document.remote_play.push(RemoteSegment {
            key: "gk3000/e/1".into(),
            device: "gk3000".into(),
            play: Play {
                player_id: PlayerId("p_kid".into()),
                start: 0.0,
                end: 60.0,
                played_s: 60.0,
                is_open: false,
                game: Game {
                    kind: GameKind::Other,
                    id: String::new(),
                    name: String::new(),
                },
            },
        });
        let roster = Roster::from_document(document).unwrap();
        assert_eq!(roster.source, Source::Document { rev: 7 });
        assert_eq!(roster.idle_lock, Duration::from_secs(180));
        let uid = |text: &str| CartridgeUid(text.into());
        assert_eq!(
            roster
                .player_with_cartridge(&uid("bb01"))
                .unwrap()
                .id
                .as_str(),
            "p_kid"
        );
        assert_eq!(
            roster
                .player_with_cartridge(&uid("cc01"))
                .unwrap()
                .id
                .as_str(),
            "p_grown"
        );
        assert_eq!(roster.player_named("P_KID").unwrap().id.as_str(), "p_kid");
        assert_eq!(roster.remote_play().len(), 1);
    }

    #[test]
    fn validates_documents() {
        let valid = serde_json::to_string(&document(1)).unwrap();
        assert!(read_document(&valid).is_ok());
        // Unknown fields are ignored.
        let mut extended: serde_json::Value = serde_json::from_str(&valid).unwrap();
        extended["players"][0]["bonuses"] =
            serde_json::json!([{"day": "2026-12-24", "minutes": 30}]);
        extended["future"] = serde_json::json!(true);
        assert!(read_document(&extended.to_string()).is_ok());
        // No unlimited player, or no player at all: valid.
        let mut capped_only = document(2);
        capped_only.players.pop();
        assert!(read_document(&serde_json::to_string(&capped_only).unwrap()).is_ok());

        let mut bad_caps = document(3);
        bad_caps.players[0].caps = Some(Caps {
            session_min: 0,
            daily_min: 1441,
            wait_min: 20,
        });
        let error = read_document(&serde_json::to_string(&bad_caps).unwrap()).unwrap_err();
        assert!(matches!(&error, DocumentError::Invalid(problems) if problems.len() == 2));
        assert!(error.to_string().starts_with("invalid document: "));

        let mut shared_cartridge = document(4);
        shared_cartridge.players[1].cartridges = shared_cartridge.players[0].cartridges.clone();
        assert!(read_document(&serde_json::to_string(&shared_cartridge).unwrap()).is_err());

        let bad_day_start = valid.replace("\"05:00\"", "\"5:00\"");
        assert!(matches!(
            read_document(&bad_day_start),
            Err(DocumentError::Parse(_))
        ));
        assert!(matches!(read_document("{}"), Err(DocumentError::Parse(_))));
    }
}
