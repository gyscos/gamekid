//! Who sees which game, and what a login does to the paused game (`GAME_ACCESS.md`).

use std::collections::HashMap;

use gamekid_core::{Access, Game, GameAccess, GameKey, GameKind, Handover, Player, PlayerId};

/// What a login does to the paused game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paused {
    GoesOn,
    Closes,
}

/// The rules of the current configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameRules {
    /// The enabled games. Every other game is off.
    Managed(HashMap<GameKey, Access>),
    /// The service says nothing about games: every player sees every game and goes on with it.
    Unmanaged,
}

impl GameRules {
    pub fn new(games: Option<Vec<GameAccess>>) -> Self {
        games.map_or(Self::Unmanaged, |games| {
            Self::Managed(
                games
                    .into_iter()
                    .map(|game| (game.key, game.access))
                    .collect(),
            )
        })
    }

    /// The enabled games; `None` if the service doesn't manage them.
    pub fn enabled(&self) -> Option<Vec<GameKey>> {
        match self {
            Self::Managed(games) => Some(games.keys().cloned().collect()),
            Self::Unmanaged => None,
        }
    }

    pub fn sees(&self, player: &PlayerId, game: &GameKey) -> bool {
        match self {
            Self::Managed(games) => games
                .get(game)
                .is_some_and(|access| access.audience.includes(player)),
            Self::Unmanaged => true,
        }
    }

    pub fn is_seen_by_all(&self, players: &[Player], game: &GameKey) -> bool {
        players.iter().all(|player| self.sees(&player.id, game))
    }

    /// What happens to the paused `game`, last played by `last` (`None`: unknown), when `next` logs
    /// in.
    pub fn paused(&self, game: &Game, last: Option<&PlayerId>, next: &PlayerId) -> Paused {
        let Self::Managed(games) = self else {
            return Paused::GoesOn;
        };
        let is_same_player = last == Some(next);
        // A game that the console can't identify has no record. Its player goes on with it.
        let goes_on = if game.kind == GameKind::Other {
            is_same_player
        } else {
            games.get(&game.key()).is_some_and(|access| {
                access.audience.includes(next)
                    && (is_same_player || access.handover == Handover::Continue)
            })
        };
        if goes_on {
            Paused::GoesOn
        } else {
            Paused::Closes
        }
    }
}

#[cfg(test)]
mod tests {
    use gamekid_core::Audience;

    use super::*;

    fn id(text: &str) -> PlayerId {
        PlayerId(text.into())
    }

    fn game(id: &str) -> Game {
        Game {
            kind: GameKind::Retroarch,
            id: id.into(),
            name: id.into(),
        }
    }

    fn record(id: &str, audience: Audience, handover: Handover) -> GameAccess {
        GameAccess {
            key: game(id).key(),
            access: Access { audience, handover },
        }
    }

    /// The table of `GAME_ACCESS.md`, for Alex's paused game.
    #[test]
    fn the_login_table() {
        let alex = || Audience::Only(vec![id("alex")]);
        let rules = GameRules::new(Some(vec![
            record("shared", Audience::Everyone, Handover::Continue),
            record("shared, closes", Audience::Everyone, Handover::Close),
            record("alex", alex(), Handover::Close),
            record("alex, continues", alex(), Handover::Continue),
            record("nobody", Audience::Only(Vec::new()), Handover::Continue),
        ]));
        let paused = |name: &str, last: Option<&str>, next: &str| {
            rules.paused(&game(name), last.map(id).as_ref(), &id(next))
        };
        for (name, same_player, other_player, unknown_last_player) in [
            ("shared", Paused::GoesOn, Paused::GoesOn, Paused::GoesOn),
            (
                "shared, closes",
                Paused::GoesOn,
                Paused::Closes,
                Paused::Closes,
            ),
            ("alex", Paused::GoesOn, Paused::Closes, Paused::Closes),
            (
                "alex, continues",
                Paused::GoesOn,
                Paused::Closes,
                Paused::GoesOn,
            ),
            ("nobody", Paused::Closes, Paused::Closes, Paused::Closes),
            ("disabled", Paused::Closes, Paused::Closes, Paused::Closes),
        ] {
            assert_eq!(paused(name, Some("alex"), "alex"), same_player, "{name}");
            assert_eq!(paused(name, Some("alex"), "robin"), other_player, "{name}");
            assert_eq!(paused(name, None, "alex"), unknown_last_player, "{name}");
        }
    }

    #[test]
    fn an_unidentified_game_goes_on_only_for_its_player() {
        let rules = GameRules::new(Some(Vec::new()));
        let unknown = Game {
            kind: GameKind::Other,
            ..game("")
        };
        let (alex, robin) = (id("alex"), id("robin"));
        assert_eq!(rules.paused(&unknown, Some(&alex), &alex), Paused::GoesOn);
        assert_eq!(rules.paused(&unknown, Some(&alex), &robin), Paused::Closes);
        assert_eq!(rules.paused(&unknown, None, &alex), Paused::Closes);
    }

    #[test]
    fn unmanaged_games_go_on_for_everyone() {
        let rules = GameRules::new(None);
        assert_eq!(rules.enabled(), None);
        assert!(rules.sees(&id("robin"), &game("a").key()));
        assert_eq!(
            rules.paused(&game("a"), Some(&id("alex")), &id("robin")),
            Paused::GoesOn
        );
    }
}
