//! The console's own play, as segments: one per stretch of play by one player in one game, from
//! unlock (or game start) to lock (or game end). The open segment grows in memory and is written to
//! the database every `FLUSH_INTERVAL` and when it closes, so a pulled plug loses little; one found
//! open at startup was cut by a crash and is closed at its last written end.

use gamekid_core::{Game, Play, PlayerId};
use log::info;

use crate::store::{Store, StoreError};

/// How far back own plays are kept in memory for the rules: more than a play day and a session.
pub const MEMORY_WINDOW_S: f64 = 72.0 * 3600.0;
/// How long segments stay in the database, sent or not.
pub const KEEP_S: f64 = 60.0 * 24.0 * 3600.0;

/// What a moment of play did to the segments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// The open segment grew.
    Grew,
    /// A segment opened (there was none).
    Opened,
    /// The open segment closed (another player or game) and a new one opened.
    Switched,
}

#[derive(Debug)]
struct OpenSegment {
    seq: u64,
    play: Play,
}

#[derive(Debug, Default)]
pub struct Ledger {
    /// Own closed plays that ended within `MEMORY_WINDOW_S`.
    closed: Vec<Play>,
    open: Option<OpenSegment>,
}

impl Ledger {
    /// Closes the segments that a crash left open and reads the recent ones.
    pub fn load(store: &Store, now: f64) -> Result<Self, StoreError> {
        let recovered = store.close_open()?;
        if recovered > 0 {
            info!("closed {recovered} segment(s) left open by the last run");
        }
        store.prune(now - KEEP_S)?;
        Ok(Self {
            closed: store.plays_since(now - MEMORY_WINDOW_S)?,
            open: None,
        })
    }

    /// Counts `played_s` of `player` in `game`, up to `now`.
    pub fn record(
        &mut self,
        store: &Store,
        player: &PlayerId,
        game: &Game,
        played_s: f64,
        now: f64,
    ) -> Result<Recorded, StoreError> {
        if let Some(open) = &mut self.open
            && &open.play.player_id == player
            && &open.play.game == game
        {
            open.play.end = open.play.end.max(now);
            open.play.played_s += played_s;
            return Ok(Recorded::Grew);
        }
        let was_open = self.close(store)?.is_some();
        let play = Play {
            player_id: player.clone(),
            start: now - played_s,
            end: now,
            played_s,
            is_open: true,
            game: game.clone(),
        };
        let seq = store.insert(&play)?;
        self.open = Some(OpenSegment { seq, play });
        Ok(if was_open {
            Recorded::Switched
        } else {
            Recorded::Opened
        })
    }

    /// Closes the open segment, if any (a lock, the end of the game); returns its seq.
    pub fn close(&mut self, store: &Store) -> Result<Option<u64>, StoreError> {
        let Some(mut open) = self.open.take() else {
            return Ok(None);
        };
        open.play.is_open = false;
        store.update(open.seq, &open.play)?;
        self.closed.push(open.play);
        Ok(Some(open.seq))
    }

    /// Writes the open segment's growth to the database.
    pub fn flush(&self, store: &Store) -> Result<(), StoreError> {
        match &self.open {
            Some(open) => store.update(open.seq, &open.play),
            None => Ok(()),
        }
    }

    /// Forgets (from memory) the plays that ended before the window, and (from the database) those
    /// older than `KEEP_S`.
    pub fn prune(&mut self, store: &Store, now: f64) -> Result<(), StoreError> {
        self.closed.retain(|play| play.end >= now - MEMORY_WINDOW_S);
        store.prune(now - KEEP_S)?;
        Ok(())
    }

    /// Own plays: the recent closed ones and the open one.
    pub fn plays(&self) -> impl Iterator<Item = &Play> {
        self.closed
            .iter()
            .chain(self.open.as_ref().map(|open| &open.play))
    }

    /// The open segment's player, if any.
    #[cfg(test)]
    pub fn open_player(&self) -> Option<&PlayerId> {
        self.open.as_ref().map(|open| &open.play.player_id)
    }
}

#[cfg(test)]
mod tests {
    use gamekid_core::GameKind;

    use super::*;

    fn game(id: &str) -> Game {
        Game {
            kind: GameKind::Retroarch,
            id: id.into(),
            name: id.into(),
        }
    }

    fn kid() -> PlayerId {
        PlayerId("p_kid".into())
    }

    #[test]
    fn segment_lifecycle() {
        let store = Store::open_in_memory().unwrap();
        let mut ledger = Ledger::load(&store, 1000.0).unwrap();
        // Unlocked in a game: the first tick opens a segment that started a tick ago.
        assert_eq!(
            ledger
                .record(&store, &kid(), &game("a"), 0.25, 1000.0)
                .unwrap(),
            Recorded::Opened
        );
        for tick in 1..=4 {
            let now = 1000.0 + f64::from(tick) * 0.25;
            assert_eq!(
                ledger
                    .record(&store, &kid(), &game("a"), 0.25, now)
                    .unwrap(),
                Recorded::Grew
            );
        }
        let open: Vec<&Play> = ledger.plays().collect();
        assert_eq!(
            (
                open[0].start,
                open[0].end,
                open[0].played_s,
                open[0].is_open
            ),
            (999.75, 1001.0, 1.25, true)
        );
        // A stall: the end moves on, the counted play doesn't (the caller caps the tick).
        ledger
            .record(&store, &kid(), &game("a"), 1.0, 1010.0)
            .unwrap();
        // Another game: the segment closes and a new one opens.
        assert_eq!(
            ledger
                .record(&store, &kid(), &game("b"), 0.25, 1020.0)
                .unwrap(),
            Recorded::Switched
        );
        // Lock: closed.
        assert_eq!(ledger.close(&store).unwrap(), Some(2));
        assert_eq!(ledger.close(&store).unwrap(), None);
        let stored = store.plays_since(0.0).unwrap();
        assert_eq!(stored.len(), 2);
        assert_eq!(
            (stored[0].end, stored[0].played_s, stored[0].is_open),
            (1010.0, 2.25, false)
        );
        assert_eq!(
            (stored[1].start, stored[1].end, stored[1].game.id.as_str()),
            (1019.75, 1020.0, "b")
        );
        assert!(ledger.plays().all(|play| !play.is_open));
        assert_eq!(ledger.open_player(), None);
    }

    #[test]
    fn another_player_gets_another_segment() {
        let store = Store::open_in_memory().unwrap();
        let mut ledger = Ledger::default();
        ledger
            .record(&store, &kid(), &game("a"), 1.0, 10.0)
            .unwrap();
        let other = PlayerId("p_parent".into());
        assert_eq!(
            ledger
                .record(&store, &other, &game("a"), 1.0, 11.0)
                .unwrap(),
            Recorded::Switched
        );
        assert_eq!(ledger.open_player(), Some(&other));
    }

    #[test]
    fn crash_recovery_closes_at_the_last_flush() {
        let path = crate::test_dir("ledger-crash").join("db.sqlite");
        {
            let store = Store::open(&path).unwrap();
            let mut ledger = Ledger::load(&store, 1000.0).unwrap();
            ledger
                .record(&store, &kid(), &game("a"), 1.0, 1000.0)
                .unwrap();
            ledger
                .record(&store, &kid(), &game("a"), 29.0, 1029.0)
                .unwrap();
            ledger.flush(&store).unwrap();
            ledger
                .record(&store, &kid(), &game("a"), 5.0, 1034.0)
                .unwrap(); // lost with the plug
        }
        let store = Store::open(&path).unwrap();
        let ledger = Ledger::load(&store, 2000.0).unwrap();
        let plays: Vec<&Play> = ledger.plays().collect();
        assert_eq!(plays.len(), 1);
        assert_eq!(
            (plays[0].end, plays[0].played_s, plays[0].is_open),
            (1029.0, 30.0, false)
        );
        // Sent again, closed.
        let outbox = store.outbox(10).unwrap();
        assert!(!outbox.segments[0].play.is_open);
    }

    #[test]
    fn prunes_by_age() {
        let store = Store::open_in_memory().unwrap();
        let mut ledger = Ledger::default();
        ledger
            .record(&store, &kid(), &game("a"), 1.0, 10.0)
            .unwrap();
        ledger.close(&store).unwrap();
        ledger.prune(&store, 10.0 + MEMORY_WINDOW_S + 1.0).unwrap();
        assert_eq!(ledger.plays().count(), 0);
        assert_eq!(store.plays_since(0.0).unwrap().len(), 1);
        ledger.prune(&store, 10.0 + KEEP_S + 1.0).unwrap();
        assert_eq!(store.plays_since(0.0).unwrap().len(), 0);
    }
}
