//! The console's database (/var/lib/gamekid/timekeeper.sqlite): its play segments, the last valid
//! configuration document, the clock floor and the sync state.
//!
//! A segment's `version` counts its changes and `sent_version` is the latest version that the
//! service acknowledged, so a segment that changes after it was sent (an open segment that grows,
//! then closes) is sent again even below the service's `acked_seq`.

use std::path::Path;

use gamekid_core::{Game, GameKind, Play, PlayerId, Segment};
use rusqlite::{Connection, OptionalExtension, Row};
use sea_query::{
    ColumnDef, Expr, ExprTrait, Iden, Index, OnConflict, Order, Query, SqliteQueryBuilder, Table,
};
use sea_query_rusqlite::RusqliteBinder;

/// Random bytes in a new epoch id.
const EPOCH_BYTES: usize = 8;
const META_EPOCH: &str = "epoch";
const META_CLOCK_FLOOR: &str = "clock_floor";
const META_ACKED_SEQ: &str = "acked_seq";
/// The only row of the document table.
const DOCUMENT_ROW: i64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("database: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("random epoch: {0}")]
    Random(#[from] std::io::Error),
    #[error("bad {key} in the database: {value:?}")]
    BadMeta { key: &'static str, value: String },
}

#[derive(Iden)]
enum Meta {
    Table,
    Key,
    Value,
}

#[derive(Iden)]
enum Segments {
    Table,
    Seq,
    PlayerId,
    Start,
    End,
    PlayedS,
    IsOpen,
    GameKind,
    GameId,
    GameName,
    Version,
    SentVersion,
}

#[derive(Iden)]
enum Documents {
    Table,
    Id,
    Rev,
    Json,
    ReceivedAt,
}

/// A segment as sent, to mark it acknowledged once the service answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SentVersion {
    pub seq: u64,
    pub version: u64,
}

/// Segments to send, with the versions that they are sent at.
#[derive(Debug, Clone, PartialEq)]
pub struct Outbox {
    pub segments: Vec<Segment>,
    pub versions: Vec<SentVersion>,
}

pub struct Store {
    connection: Connection,
    epoch: String,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        Self::init(connection)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(connection: Connection) -> Result<Self, StoreError> {
        let schema = [
            Table::create()
                .table(Meta::Table)
                .if_not_exists()
                .col(ColumnDef::new(Meta::Key).text().not_null().primary_key())
                .col(ColumnDef::new(Meta::Value).text().not_null())
                .build(SqliteQueryBuilder),
            Table::create()
                .table(Segments::Table)
                .if_not_exists()
                .col(
                    ColumnDef::new(Segments::Seq)
                        .integer()
                        .not_null()
                        .primary_key()
                        .auto_increment(),
                )
                .col(ColumnDef::new(Segments::PlayerId).text().not_null())
                .col(ColumnDef::new(Segments::Start).double().not_null())
                .col(ColumnDef::new(Segments::End).double().not_null())
                .col(ColumnDef::new(Segments::PlayedS).double().not_null())
                .col(ColumnDef::new(Segments::IsOpen).boolean().not_null())
                .col(ColumnDef::new(Segments::GameKind).text().not_null())
                .col(ColumnDef::new(Segments::GameId).text().not_null())
                .col(ColumnDef::new(Segments::GameName).text().not_null())
                .col(ColumnDef::new(Segments::Version).integer().not_null())
                .col(ColumnDef::new(Segments::SentVersion).integer().not_null())
                .build(SqliteQueryBuilder),
            Index::create()
                .if_not_exists()
                .name("segments_end")
                .table(Segments::Table)
                .col(Segments::End)
                .build(SqliteQueryBuilder),
            Table::create()
                .table(Documents::Table)
                .if_not_exists()
                .col(
                    ColumnDef::new(Documents::Id)
                        .integer()
                        .not_null()
                        .primary_key(),
                )
                .col(ColumnDef::new(Documents::Rev).integer().not_null())
                .col(ColumnDef::new(Documents::Json).text().not_null())
                .col(ColumnDef::new(Documents::ReceivedAt).double().not_null())
                .build(SqliteQueryBuilder),
        ];
        for statement in schema {
            connection.execute(&statement, [])?;
        }
        let mut store = Self {
            connection,
            epoch: String::new(),
        };
        store.epoch = if let Some(epoch) = store.meta(META_EPOCH)? {
            epoch
        } else {
            let epoch = new_epoch()?;
            store.set_meta(META_EPOCH, &epoch)?;
            epoch
        };
        Ok(store)
    }

    /// The random id created with this database: `seq` numbers are unique within it.
    pub fn epoch(&self) -> &str {
        &self.epoch
    }

    fn meta(&self, key: &str) -> Result<Option<String>, StoreError> {
        let (sql, values) = Query::select()
            .column(Meta::Value)
            .from(Meta::Table)
            .and_where(Expr::col(Meta::Key).eq(key))
            .build_rusqlite(SqliteQueryBuilder);
        Ok(self
            .connection
            .query_row(&sql, &*values.as_params(), |row| row.get(0))
            .optional()?)
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<(), StoreError> {
        let (sql, values) = Query::insert()
            .into_table(Meta::Table)
            .columns([Meta::Key, Meta::Value])
            .values_panic([key.into(), value.into()])
            .on_conflict(
                OnConflict::column(Meta::Key)
                    .update_column(Meta::Value)
                    .to_owned(),
            )
            .build_rusqlite(SqliteQueryBuilder);
        self.connection.execute(&sql, &*values.as_params())?;
        Ok(())
    }

    fn meta_number<T: std::str::FromStr>(
        &self,
        key: &'static str,
    ) -> Result<Option<T>, StoreError> {
        let Some(value) = self.meta(key)? else {
            return Ok(None);
        };
        value
            .parse()
            .map(Some)
            .map_err(|_| StoreError::BadMeta { key, value })
    }

    /// The latest wall-clock time seen (epoch seconds).
    pub fn clock_floor(&self) -> Result<Option<f64>, StoreError> {
        self.meta_number(META_CLOCK_FLOOR)
    }

    pub fn set_clock_floor(&self, at: f64) -> Result<(), StoreError> {
        self.set_meta(META_CLOCK_FLOOR, &at.to_string())
    }

    /// The service's latest `acked_seq` for this epoch (0: none).
    pub fn acked_seq(&self) -> Result<u64, StoreError> {
        Ok(self.meta_number(META_ACKED_SEQ)?.unwrap_or(0))
    }

    /// Records the service's answer: its `acked_seq`, and the segments of the request as received.
    pub fn acknowledge(&mut self, acked_seq: u64, sent: &[SentVersion]) -> Result<(), StoreError> {
        let transaction = self.connection.transaction()?;
        for version in sent {
            let (sql, values) = Query::update()
                .table(Segments::Table)
                .value(Segments::SentVersion, version.version)
                .and_where(Expr::col(Segments::Seq).eq(version.seq))
                .and_where(Expr::col(Segments::SentVersion).lt(version.version))
                .build_rusqlite(SqliteQueryBuilder);
            transaction.execute(&sql, &*values.as_params())?;
        }
        transaction.commit()?;
        self.set_meta(META_ACKED_SEQ, &acked_seq.to_string())
    }

    /// Adds a segment; returns its `seq`.
    pub fn insert(&self, play: &Play) -> Result<u64, StoreError> {
        let (sql, values) = Query::insert()
            .into_table(Segments::Table)
            .columns([
                Segments::PlayerId,
                Segments::Start,
                Segments::End,
                Segments::PlayedS,
                Segments::IsOpen,
                Segments::GameKind,
                Segments::GameId,
                Segments::GameName,
                Segments::Version,
                Segments::SentVersion,
            ])
            .values_panic([
                play.player_id.as_str().into(),
                play.start.into(),
                play.end.into(),
                play.played_s.into(),
                play.is_open.into(),
                play.game.kind.as_str().into(),
                play.game.id.as_str().into(),
                play.game.name.as_str().into(),
                1.into(),
                0.into(),
            ])
            .build_rusqlite(SqliteQueryBuilder);
        self.connection.execute(&sql, &*values.as_params())?;
        Ok(self.connection.last_insert_rowid().cast_unsigned())
    }

    /// Writes a segment's growth (`end`, `played_s`) and whether it is still open.
    pub fn update(&self, seq: u64, play: &Play) -> Result<(), StoreError> {
        let (sql, values) = Query::update()
            .table(Segments::Table)
            .value(Segments::End, play.end)
            .value(Segments::PlayedS, play.played_s)
            .value(Segments::IsOpen, play.is_open)
            .value(Segments::Version, Expr::col(Segments::Version).add(1))
            .and_where(Expr::col(Segments::Seq).eq(seq))
            .build_rusqlite(SqliteQueryBuilder);
        self.connection.execute(&sql, &*values.as_params())?;
        Ok(())
    }

    /// Closes the segments left open by a crash or a pulled plug, at their last written `end`;
    /// returns how many there were.
    pub fn close_open(&self) -> Result<usize, StoreError> {
        let (sql, values) = Query::update()
            .table(Segments::Table)
            .value(Segments::IsOpen, false)
            .value(Segments::Version, Expr::col(Segments::Version).add(1))
            .and_where(Expr::col(Segments::IsOpen).eq(true))
            .build_rusqlite(SqliteQueryBuilder);
        Ok(self.connection.execute(&sql, &*values.as_params())?)
    }

    /// The plays that ended at or after `since`, by seq.
    pub fn plays_since(&self, since: f64) -> Result<Vec<Play>, StoreError> {
        let mut select = segment_select();
        select.and_where(Expr::col(Segments::End).gte(since));
        Ok(self
            .segments(&select)?
            .into_iter()
            .map(|segment| segment.play)
            .collect())
    }

    /// The latest play, open or not.
    pub fn last_play(&self) -> Result<Option<Play>, StoreError> {
        let mut select = segment_select();
        select
            .clear_order_by()
            .order_by(Segments::Seq, Order::Desc)
            .limit(1);
        Ok(self
            .segments(&select)?
            .into_iter()
            .next()
            .map(|segment| segment.play))
    }

    /// The segments that the service lacks: above `acked_seq`, or changed since it acknowledged
    /// them; at most `limit`, by seq.
    pub fn outbox(&self, limit: u64) -> Result<Outbox, StoreError> {
        let acked_seq = self.acked_seq()?;
        let mut select = segment_select();
        select
            .column(Segments::Version)
            .and_where(
                Expr::col(Segments::Seq)
                    .gt(acked_seq)
                    .or(Expr::col(Segments::SentVersion).lt(Expr::col(Segments::Version))),
            )
            .limit(limit);
        let (sql, values) = select.build_rusqlite(SqliteQueryBuilder);
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map(&*values.as_params(), |row| {
            let segment = segment_of(row)?;
            let version = row.get::<_, i64>(SEGMENT_COLUMNS.len())?.cast_unsigned();
            Ok((segment, version))
        })?;
        let mut outbox = Outbox {
            segments: Vec::new(),
            versions: Vec::new(),
        };
        for row in rows {
            let (segment, version) = row?;
            outbox.versions.push(SentVersion {
                seq: segment.seq,
                version,
            });
            outbox.segments.push(segment);
        }
        Ok(outbox)
    }

    /// How many segments the service lacks.
    pub fn unsent_count(&self) -> Result<u64, StoreError> {
        let acked_seq = self.acked_seq()?;
        let (sql, values) = Query::select()
            .expr(Expr::col(Segments::Seq).count())
            .from(Segments::Table)
            .and_where(
                Expr::col(Segments::Seq)
                    .gt(acked_seq)
                    .or(Expr::col(Segments::SentVersion).lt(Expr::col(Segments::Version))),
            )
            .build_rusqlite(SqliteQueryBuilder);
        let count: i64 = self
            .connection
            .query_row(&sql, &*values.as_params(), |row| row.get(0))?;
        Ok(count.cast_unsigned())
    }

    /// Deletes the closed segments that ended before `before`, sent or not.
    pub fn prune(&self, before: f64) -> Result<usize, StoreError> {
        let (sql, values) = Query::delete()
            .from_table(Segments::Table)
            .and_where(Expr::col(Segments::End).lt(before))
            .and_where(Expr::col(Segments::IsOpen).eq(false))
            .build_rusqlite(SqliteQueryBuilder);
        Ok(self.connection.execute(&sql, &*values.as_params())?)
    }

    fn segments(&self, select: &sea_query::SelectStatement) -> Result<Vec<Segment>, StoreError> {
        let (sql, values) = select.build_rusqlite(SqliteQueryBuilder);
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map(&*values.as_params(), segment_of)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The last valid configuration document, as received (JSON).
    pub fn document(&self) -> Result<Option<String>, StoreError> {
        let (sql, values) = Query::select()
            .column(Documents::Json)
            .from(Documents::Table)
            .and_where(Expr::col(Documents::Id).eq(DOCUMENT_ROW))
            .build_rusqlite(SqliteQueryBuilder);
        Ok(self
            .connection
            .query_row(&sql, &*values.as_params(), |row| row.get(0))
            .optional()?)
    }

    pub fn set_document(&self, rev: u64, json: &str, received_at: f64) -> Result<(), StoreError> {
        let (sql, values) = Query::insert()
            .into_table(Documents::Table)
            .columns([
                Documents::Id,
                Documents::Rev,
                Documents::Json,
                Documents::ReceivedAt,
            ])
            .values_panic([
                DOCUMENT_ROW.into(),
                rev.into(),
                json.into(),
                received_at.into(),
            ])
            .on_conflict(
                OnConflict::column(Documents::Id)
                    .update_columns([Documents::Rev, Documents::Json, Documents::ReceivedAt])
                    .to_owned(),
            )
            .build_rusqlite(SqliteQueryBuilder);
        self.connection.execute(&sql, &*values.as_params())?;
        Ok(())
    }
}

const SEGMENT_COLUMNS: [Segments; 9] = [
    Segments::Seq,
    Segments::PlayerId,
    Segments::Start,
    Segments::End,
    Segments::PlayedS,
    Segments::IsOpen,
    Segments::GameKind,
    Segments::GameId,
    Segments::GameName,
];

fn segment_select() -> sea_query::SelectStatement {
    Query::select()
        .columns(SEGMENT_COLUMNS)
        .from(Segments::Table)
        .order_by(Segments::Seq, Order::Asc)
        .to_owned()
}

fn segment_of(row: &Row<'_>) -> rusqlite::Result<Segment> {
    Ok(Segment {
        seq: row.get::<_, i64>(0)?.cast_unsigned(),
        play: Play {
            player_id: PlayerId(row.get(1)?),
            start: row.get(2)?,
            end: row.get(3)?,
            played_s: row.get(4)?,
            is_open: row.get(5)?,
            game: Game {
                kind: GameKind::from_name(&row.get::<_, String>(6)?),
                id: row.get(7)?,
                name: row.get(8)?,
            },
        },
    })
}

fn new_epoch() -> Result<String, std::io::Error> {
    use std::io::Read;
    let mut bytes = [0u8; EPOCH_BYTES];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(format!("e_{}", crate::nfc::hex(&bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(player: &str, start: f64, end: f64, is_open: bool) -> Play {
        Play {
            player_id: PlayerId(player.into()),
            start,
            end,
            played_s: end - start,
            is_open,
            game: Game {
                kind: GameKind::Steam,
                id: "42".into(),
                name: "Game".into(),
            },
        }
    }

    #[test]
    fn keeps_epoch_and_meta() {
        let path = crate::test_dir("store-meta").join("db.sqlite");
        let epoch = {
            let store = Store::open(&path).unwrap();
            store.set_clock_floor(1_797_640_000.5).unwrap();
            store.epoch().to_owned()
        };
        let store = Store::open(&path).unwrap();
        assert_eq!(store.epoch(), epoch);
        assert!(epoch.starts_with("e_") && epoch.len() == 2 + 2 * EPOCH_BYTES);
        assert_eq!(store.clock_floor().unwrap(), Some(1_797_640_000.5));
        assert_eq!(
            Store::open_in_memory().unwrap().clock_floor().unwrap(),
            None
        );
    }

    #[test]
    fn outbox_follows_acks_and_changes() {
        let mut store = Store::open_in_memory().unwrap();
        let first = store.insert(&play("p_a", 100.0, 200.0, false)).unwrap();
        let mut open = play("p_a", 300.0, 310.0, true);
        let second = store.insert(&open).unwrap();
        assert_eq!((first, second), (1, 2));
        let outbox = store.outbox(100).unwrap();
        assert_eq!(
            outbox
                .segments
                .iter()
                .map(|segment| segment.seq)
                .collect::<Vec<_>>(),
            [1, 2]
        );
        store.acknowledge(2, &outbox.versions).unwrap();
        assert_eq!(
            store.outbox(100).unwrap().segments,
            [] as [gamekid_core::Segment; 0]
        );
        // The open segment grows and closes after it was acknowledged: sent again.
        open.end = 400.0;
        open.is_open = false;
        store.update(second, &open).unwrap();
        let outbox = store.outbox(100).unwrap();
        assert_eq!(outbox.segments.len(), 1);
        assert_eq!(outbox.segments[0].play, open);
        assert_eq!(store.unsent_count().unwrap(), 1);
        store.acknowledge(2, &outbox.versions).unwrap();
        assert_eq!(store.unsent_count().unwrap(), 0);
        // A service restored from an older backup: everything above its ack again.
        store.acknowledge(0, &[]).unwrap();
        assert_eq!(store.outbox(100).unwrap().segments.len(), 2);
        assert_eq!(store.outbox(1).unwrap().segments.len(), 1);
    }

    #[test]
    fn a_change_during_a_request_is_sent_again() {
        let mut store = Store::open_in_memory().unwrap();
        let mut open = play("p_a", 0.0, 10.0, true);
        let seq = store.insert(&open).unwrap();
        let outbox = store.outbox(100).unwrap();
        open.end = 20.0;
        store.update(seq, &open).unwrap(); // while the request is out
        store.acknowledge(seq, &outbox.versions).unwrap();
        assert_eq!(store.outbox(100).unwrap().segments[0].play.end, 20.0);
    }

    #[test]
    fn closes_segments_left_open_and_prunes() {
        let store = Store::open_in_memory().unwrap();
        store.insert(&play("p_a", 0.0, 10.0, false)).unwrap();
        store.insert(&play("p_a", 100.0, 130.0, true)).unwrap();
        assert_eq!(store.close_open().unwrap(), 1);
        let plays = store.plays_since(0.0).unwrap();
        assert!(plays.iter().all(|play| !play.is_open));
        assert_eq!(plays[1].end, 130.0);
        assert_eq!(store.plays_since(50.0).unwrap().len(), 1);
        assert_eq!(store.prune(50.0).unwrap(), 1);
        assert_eq!(store.plays_since(0.0).unwrap().len(), 1);
    }

    #[test]
    fn keeps_the_document() {
        let store = Store::open_in_memory().unwrap();
        assert_eq!(store.document().unwrap(), None);
        store.set_document(3, "{\"rev\":3}", 10.0).unwrap();
        store.set_document(4, "{\"rev\":4}", 11.0).unwrap();
        assert_eq!(store.document().unwrap().as_deref(), Some("{\"rev\":4}"));
    }
}
