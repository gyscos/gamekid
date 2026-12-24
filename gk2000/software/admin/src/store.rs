//! Everything the service keeps, in one SQLite file: settings, players and cartridges, consoles and
//! their tokens, games, play segments, parent sessions and weekly reports.
//!
//! Configuration edits go through [`Store::edit`], which refuses an edit that would add a validity
//! problem to the configuration document and bumps its change sequence.

mod games;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use gamekid_core::{
    CapKind, Caps, CartridgeUid, DayStart, Document, Game, GameKind, MAX_CAP_MIN, Play, Player, PlayerId,
    Problem, REMOTE_PLAY_WINDOW_S, RemoteSegment, Segment, Status, UnknownCartridge,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction};
use sea_query::{Alias, Expr, ExprTrait, Func, Iden, OnConflict, Order, Query, SqliteQueryBuilder};
use sea_query_rusqlite::RusqliteBinder;

use crate::db;
use crate::ids;

pub use gamekid_admin_api::{DeviceId, PlayerFields, PlaySettings, WaitState};

use gamekid_admin_api::Console;

/// How long a console keeps its segments: a missing segment older than that will never come.
pub const CONSOLE_RETENTION_S: f64 = 60.0 * 86400.0;

#[derive(Iden)]
enum Settings {
    Table,
    Id,
    DayStart,
    IdleLockMin,
    Timezone,
    ChangeSeq,
    ConfigSeq,
    CreatedAt,
}

#[derive(Iden)]
enum Players {
    Table,
    Id,
    Name,
    ColourR,
    ColourG,
    ColourB,
    SessionMin,
    DailyMin,
    WaitMin,
    ResetAt,
    CreatedAt,
    RemovedAt,
}

#[derive(Iden)]
enum Cartridges {
    Table,
    Uid,
    PlayerId,
}

#[derive(Iden)]
enum Devices {
    Table,
    Id,
    Name,
    CreatedAt,
    LastSeen,
    SkewS,
    Status,
    StatusAt,
    UnknownUid,
    UnknownSeenAt,
    UnknownReceivedAt,
    CatalogHash,
}

#[derive(Iden)]
enum Enrolment {
    Table,
    Id,
    PlayerId,
    Since,
    Until,
    Uid,
}

#[derive(Iden)]
enum Tokens {
    Table,
    Hash,
    DeviceId,
    CreatedAt,
    RevokedAt,
}

#[derive(Iden)]
enum Epochs {
    Table,
    DeviceId,
    Epoch,
    AckedSeq,
}

#[derive(Iden, Clone, Copy)]
enum Segments {
    Table,
    DeviceId,
    Epoch,
    Seq,
    PlayerId,
    Start,
    End,
    PlayedS,
    IsOpen,
    GameKind,
    GameId,
    GameName,
    ReceivedAt,
    ChangeSeq,
}

#[derive(Iden)]
enum WebSessions {
    Table,
    Hash,
    Csrf,
    ExpiresAt,
}

#[derive(Iden)]
enum Reports {
    Table,
    Id,
    WindowStart,
    WindowEnd,
    GeneratedAt,
    AmendedAt,
    Body,
    DeliveredAt,
}

/// Why an edit was refused.
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("{}", problems_text(.0))]
    Invalid(Vec<Problem>),
    #[error("no such player")]
    NoSuchPlayer,
    #[error("no such console")]
    NoSuchDevice,
    #[error("cartridge {uid} already belongs to {owner}")]
    CartridgeTaken { uid: CartridgeUid, owner: String },
    #[error("a console named {0:?} already exists")]
    DeviceNameTaken(String),
    #[error("{0}")]
    BadInput(String),
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
}

fn problems_text(problems: &[Problem]) -> String {
    problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; ")
}

/// How long a player waits for the next unknown cartridge that a console reads.
pub const ENROLMENT_WAIT_S: f64 = 15.0 * 60.0;

/// A player's wait for the next unknown cartridge that a console reads, from `since` to `until`
/// (service clock).
#[derive(Debug, Clone, PartialEq)]
pub struct Wait {
    pub player_id: PlayerId,
    pub since: f64,
    pub until: f64,
    /// The cartridge that they got, once a console read one.
    pub uid: Option<CartridgeUid>,
}

impl Wait {
    /// Where the wait stands at `now`.
    pub fn state(&self, now: f64) -> WaitState {
        let player_id = self.player_id.clone();
        match &self.uid {
            Some(uid) => WaitState::Done { player_id, uid: uid.clone() },
            None if now < self.until => WaitState::Waiting { player_id, since: self.since, until: self.until },
            None => WaitState::Expired { player_id, until: self.until },
        }
    }
}

/// A cartridge given to the waiting player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enrolled {
    pub player_id: PlayerId,
    pub uid: CartridgeUid,
}

/// A console as the admin page shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub id: DeviceId,
    pub name: String,
    pub created_at: f64,
    pub last_seen: Option<f64>,
    /// Console clock minus service clock.
    pub skew_s: Option<f64>,
    pub status: Option<Status>,
    pub status_at: Option<f64>,
    pub unknown: Option<Sighting>,
    pub has_token: bool,
}

impl DeviceRow {
    /// The console as the API shows it.
    pub fn console(&self) -> Console {
        Console {
            id: self.id.clone(),
            name: self.name.clone(),
            created_at: self.created_at,
            last_seen: self.last_seen,
            skew_s: self.skew_s,
            status: self.status.clone(),
            status_at: self.status_at,
            has_token: self.has_token,
        }
    }
}

/// The latest unknown cartridge that a console read.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    pub uid: CartridgeUid,
    /// Console clock.
    pub seen_at: f64,
    /// Service clock.
    pub received_at: f64,
}

/// A held segment.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredPlay {
    pub device_id: DeviceId,
    pub epoch: String,
    pub seq: u64,
    pub play: Play,
}

/// What a batch of segments did.
#[derive(Debug, Clone, PartialEq)]
pub struct Upsert {
    pub acked_seq: u64,
    /// Starts of the segments that were new or grew.
    pub changed_starts: Vec<f64>,
}

/// A console's token, shown once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewToken {
    pub device_id: DeviceId,
    pub token: String,
}

/// A parent's login session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebSession {
    pub csrf: String,
}

/// A stored weekly report.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredReport {
    pub id: i64,
    pub window_start: f64,
    pub window_end: f64,
    pub generated_at: f64,
    pub amended_at: Option<f64>,
    /// JSON.
    pub body: String,
    pub delivered_at: Option<f64>,
}

/// Highest seq that a console has sent in an epoch, and the ack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpochRow {
    pub device_id: DeviceId,
    pub epoch: String,
    pub acked_seq: u64,
    pub highest_seq: u64,
}

pub struct Store {
    connection: Connection,
}

fn rows<T>(
    connection: &Connection,
    statement: &impl RusqliteBinder,
    map: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    let (sql, values) = statement.build_rusqlite(SqliteQueryBuilder);
    let mut prepared = connection.prepare_cached(&sql)?;
    prepared.query_map(&*values.as_params(), map)?.collect()
}

fn row<T>(
    connection: &Connection,
    statement: &impl RusqliteBinder,
    map: impl FnOnce(&Row<'_>) -> rusqlite::Result<T>,
) -> rusqlite::Result<Option<T>> {
    let (sql, values) = statement.build_rusqlite(SqliteQueryBuilder);
    let mut prepared = connection.prepare_cached(&sql)?;
    prepared.query_row(&*values.as_params(), map).optional()
}

fn execute(connection: &Connection, statement: &impl RusqliteBinder) -> rusqlite::Result<usize> {
    let (sql, values) = statement.build_rusqlite(SqliteQueryBuilder);
    let mut prepared = connection.prepare_cached(&sql)?;
    prepared.execute(&*values.as_params())
}

/// A `u32` column (caps, minutes).
fn get_u32(row: &Row<'_>, index: usize) -> rusqlite::Result<Option<u32>> {
    row.get(index)
}

fn settings(connection: &Connection) -> rusqlite::Result<PlaySettings> {
    let select = Query::select()
        .columns([Settings::DayStart, Settings::IdleLockMin, Settings::Timezone])
        .from(Settings::Table)
        .to_owned();
    row(connection, &select, |row| {
        let day_start: String = row.get(0)?;
        Ok(PlaySettings {
            day_start: day_start.parse().map_err(|error| {
                rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(error))
            })?,
            idle_lock_min: row.get(1)?,
            timezone: row.get(2)?,
        })
    })?
    .ok_or(rusqlite::Error::QueryReturnedNoRows)
}

fn seq_column(connection: &Connection, column: Settings) -> rusqlite::Result<u64> {
    let select = Query::select().column(column).from(Settings::Table).to_owned();
    row(connection, &select, |row| row.get(0))?.ok_or(rusqlite::Error::QueryReturnedNoRows)
}

/// Takes the next change sequence number (to stamp a change with), and returns it.
fn next_change_seq(connection: &Connection) -> rusqlite::Result<u64> {
    let next = seq_column(connection, Settings::ChangeSeq)? + 1;
    execute(connection, Query::update().table(Settings::Table).value(Settings::ChangeSeq, next))?;
    Ok(next)
}

fn caps_of(row: &Row<'_>, first: usize) -> rusqlite::Result<Option<Caps>> {
    let session = get_u32(row, first)?;
    let daily = get_u32(row, first + 1)?;
    let wait = get_u32(row, first + 2)?;
    Ok(match (session, daily, wait) {
        (Some(session_min), Some(daily_min), Some(wait_min)) => Some(Caps { session_min, daily_min, wait_min }),
        _ => None,
    })
}

/// The current players, oldest first, with their cartridges.
fn players(connection: &Connection) -> rusqlite::Result<Vec<Player>> {
    let select = Query::select()
        .columns([
            Players::Id,
            Players::Name,
            Players::ColourR,
            Players::ColourG,
            Players::ColourB,
            Players::SessionMin,
            Players::DailyMin,
            Players::WaitMin,
            Players::ResetAt,
        ])
        .from(Players::Table)
        .and_where(Expr::col(Players::RemovedAt).is_null())
        .order_by(Players::CreatedAt, Order::Asc)
        .order_by(Players::Id, Order::Asc)
        .to_owned();
    let mut players = rows(connection, &select, |row| {
        Ok(Player {
            id: PlayerId(row.get(0)?),
            name: row.get(1)?,
            colour: [row.get(2)?, row.get(3)?, row.get(4)?],
            caps: caps_of(row, 5)?,
            cartridges: Vec::new(),
            reset_at: row.get(8)?,
        })
    })?;
    let select = Query::select()
        .columns([Cartridges::PlayerId, Cartridges::Uid])
        .from(Cartridges::Table)
        .order_by(Cartridges::Uid, Order::Asc)
        .to_owned();
    let mut cartridges: HashMap<PlayerId, Vec<CartridgeUid>> = HashMap::new();
    for (player, uid) in rows(connection, &select, |row| Ok((PlayerId(row.get(0)?), CartridgeUid(row.get(1)?))))? {
        cartridges.entry(player).or_default().push(uid);
    }
    for player in &mut players {
        player.cartridges = cartridges.remove(&player.id).unwrap_or_default();
    }
    Ok(players)
}

/// The configuration document without `remote_play`, with `rev` = the configuration's change seq.
fn configuration(connection: &Connection) -> rusqlite::Result<Document> {
    let settings = settings(connection)?;
    Ok(Document {
        rev: seq_column(connection, Settings::ConfigSeq)?,
        day_start: settings.day_start,
        idle_lock_min: settings.idle_lock_min,
        timezone: settings.timezone,
        players: players(connection)?,
        remote_play: Vec::new(),
        games: Some(games::enabled(connection)?),
    })
}

fn player_exists(connection: &Connection, id: &PlayerId) -> rusqlite::Result<bool> {
    let select = Query::select()
        .column(Players::Id)
        .from(Players::Table)
        .and_where(Expr::col(Players::Id).eq(id.as_str()))
        .and_where(Expr::col(Players::RemovedAt).is_null())
        .to_owned();
    Ok(row(connection, &select, |_| Ok(()))?.is_some())
}

fn require_player(connection: &Connection, id: &PlayerId) -> Result<(), EditError> {
    if player_exists(connection, id)? { Ok(()) } else { Err(EditError::NoSuchPlayer) }
}

fn caps_values(caps: Option<Caps>) -> [Option<u32>; 3] {
    caps.map_or([None; 3], |caps| [Some(caps.session_min), Some(caps.daily_min), Some(caps.wait_min)])
}

fn check_name(name: &str) -> Result<(), EditError> {
    if name.trim().is_empty() {
        return Err(EditError::BadInput("a player needs a name".to_owned()));
    }
    Ok(())
}

/// Inserts a player with a new random id; returns the id.
fn insert_player(transaction: &Transaction<'_>, fields: &PlayerFields, now: f64) -> Result<PlayerId, EditError> {
    check_name(&fields.name)?;
    let id = loop {
        let id = PlayerId(format!("p_{}", ids::random_hex(4)));
        let select =
            Query::select().column(Players::Id).from(Players::Table).and_where(Expr::col(Players::Id).eq(id.as_str())).to_owned();
        if row(transaction, &select, |_| Ok(()))?.is_none() {
            break id;
        }
    };
    let [session, daily, wait] = caps_values(fields.caps);
    let insert = Query::insert()
        .into_table(Players::Table)
        .columns([
            Players::Id,
            Players::Name,
            Players::ColourR,
            Players::ColourG,
            Players::ColourB,
            Players::SessionMin,
            Players::DailyMin,
            Players::WaitMin,
            Players::CreatedAt,
        ])
        .values_panic([
            id.as_str().into(),
            fields.name.clone().into(),
            fields.colour[0].into(),
            fields.colour[1].into(),
            fields.colour[2].into(),
            session.into(),
            daily.into(),
            wait.into(),
            now.into(),
        ])
        .to_owned();
    execute(transaction, &insert)?;
    Ok(id)
}

/// Gives the cartridge `uid` to `player`, unless it is malformed or someone has it.
fn insert_cartridge(transaction: &Transaction<'_>, uid: &CartridgeUid, player: &PlayerId) -> Result<(), EditError> {
    if !uid.is_well_formed() {
        return Err(EditError::BadInput(format!("{uid:?} is not a cartridge UID (hex digits)")));
    }
    let select = Query::select()
        .column((Players::Table, Players::Name))
        .from(Cartridges::Table)
        .inner_join(Players::Table, Expr::col((Players::Table, Players::Id)).equals((Cartridges::Table, Cartridges::PlayerId)))
        .and_where(Expr::col((Cartridges::Table, Cartridges::Uid)).eq(uid.as_str()))
        .to_owned();
    if let Some(owner) = row(transaction, &select, |row| row.get::<_, String>(0))? {
        return Err(EditError::CartridgeTaken { uid: uid.clone(), owner });
    }
    let insert = Query::insert()
        .into_table(Cartridges::Table)
        .columns([Cartridges::Uid, Cartridges::PlayerId])
        .values_panic([uid.as_str().into(), player.as_str().into()])
        .to_owned();
    execute(transaction, &insert)?;
    Ok(())
}

fn segment_columns() -> [Segments; 11] {
    [
        Segments::DeviceId,
        Segments::Epoch,
        Segments::Seq,
        Segments::PlayerId,
        Segments::Start,
        Segments::End,
        Segments::PlayedS,
        Segments::IsOpen,
        Segments::GameKind,
        Segments::GameId,
        Segments::GameName,
    ]
}

/// Reads the columns of [`segment_columns`].
fn stored_play(row: &Row<'_>) -> rusqlite::Result<StoredPlay> {
    let kind: String = row.get(8)?;
    Ok(StoredPlay {
        device_id: DeviceId(row.get(0)?),
        epoch: row.get(1)?,
        seq: row.get(2)?,
        play: Play {
            player_id: PlayerId(row.get(3)?),
            start: row.get(4)?,
            end: row.get(5)?,
            played_s: row.get(6)?,
            is_open: row.get(7)?,
            game: Game { kind: GameKind::from_name(&kind), id: row.get(9)?, name: row.get(10)? },
        },
    })
}

impl Store {
    /// Opens the database at `path`; `now` stamps a new database's creation.
    pub fn open(path: &Path, now: f64) -> rusqlite::Result<Self> {
        Self::new(db::open(path)?, now)
    }

    pub fn open_in_memory(now: f64) -> rusqlite::Result<Self> {
        Self::new(db::open_in_memory()?, now)
    }

    fn new(connection: Connection, now: f64) -> rusqlite::Result<Self> {
        let defaults = PlaySettings {
            day_start: DayStart::default(),
            idle_lock_min: 10,
            timezone: "America/New_York".to_owned(),
        };
        let insert = Query::insert()
            .into_table(Settings::Table)
            .columns([
                Settings::Id,
                Settings::DayStart,
                Settings::IdleLockMin,
                Settings::Timezone,
                Settings::ChangeSeq,
                Settings::ConfigSeq,
                Settings::CreatedAt,
            ])
            .values_panic([
                1.into(),
                defaults.day_start.to_string().into(),
                defaults.idle_lock_min.into(),
                defaults.timezone.into(),
                1.into(),
                1.into(),
                now.into(),
            ])
            .on_conflict(OnConflict::column(Settings::Id).do_nothing().to_owned())
            .to_owned();
        execute(&connection, &insert)?;
        Ok(Self { connection })
    }

    /// When this database was created.
    pub fn created_at(&self) -> rusqlite::Result<f64> {
        let select = Query::select().column(Settings::CreatedAt).from(Settings::Table).to_owned();
        row(&self.connection, &select, |row| row.get(0))?.ok_or(rusqlite::Error::QueryReturnedNoRows)
    }

    /// Writes a consistent copy of the database to `path`.
    pub fn backup(&self, path: &Path) -> rusqlite::Result<()> {
        self.connection.backup(rusqlite::MAIN_DB, path, None)
    }

    /// Runs a configuration edit in a transaction. Refuses it (rolled back) if the configuration
    /// document would get a validity problem that it doesn't have already; bumps the document's
    /// change seq if the edit changed it.
    fn edit<T>(&mut self, apply: impl FnOnce(&Transaction<'_>) -> Result<T, EditError>) -> Result<T, EditError> {
        let transaction = self.connection.transaction()?;
        let before = configuration(&transaction)?;
        let result = apply(&transaction)?;
        let after = configuration(&transaction)?;
        if after == before {
            transaction.commit()?;
            return Ok(result);
        }
        let old: HashSet<Problem> = before.problems().into_iter().collect();
        let new: Vec<Problem> = after.problems().into_iter().filter(|problem| !old.contains(problem)).collect();
        if !new.is_empty() {
            return Err(EditError::Invalid(new));
        }
        let seq = next_change_seq(&transaction)?;
        execute(&transaction, Query::update().table(Settings::Table).value(Settings::ConfigSeq, seq))?;
        transaction.commit()?;
        Ok(result)
    }

    pub fn settings(&self) -> rusqlite::Result<PlaySettings> {
        settings(&self.connection)
    }

    pub fn set_settings(&mut self, new: &PlaySettings) -> Result<(), EditError> {
        if !(1..=MAX_CAP_MIN).contains(&new.idle_lock_min) {
            return Err(EditError::BadInput(format!("the idle lock must be from 1 to {MAX_CAP_MIN} minutes")));
        }
        self.edit(|transaction| {
            let update = Query::update()
                .table(Settings::Table)
                .values([
                    (Settings::DayStart, new.day_start.to_string().into()),
                    (Settings::IdleLockMin, new.idle_lock_min.into()),
                    (Settings::Timezone, new.timezone.clone().into()),
                ])
                .to_owned();
            execute(transaction, &update)?;
            Ok(())
        })
    }

    /// The current players, oldest first.
    pub fn players(&self) -> rusqlite::Result<Vec<Player>> {
        players(&self.connection)
    }

    /// Every player's name, removed ones included.
    pub fn player_names(&self) -> rusqlite::Result<HashMap<PlayerId, String>> {
        let select = Query::select().columns([Players::Id, Players::Name]).from(Players::Table).to_owned();
        Ok(rows(&self.connection, &select, |row| Ok((PlayerId(row.get(0)?), row.get(1)?)))?.into_iter().collect())
    }

    /// Ids of the removed players.
    pub fn removed_players(&self) -> rusqlite::Result<Vec<PlayerId>> {
        let select = Query::select()
            .column(Players::Id)
            .from(Players::Table)
            .and_where(Expr::col(Players::RemovedAt).is_not_null())
            .to_owned();
        rows(&self.connection, &select, |row| Ok(PlayerId(row.get(0)?)))
    }

    /// The configuration document as a whole, without `remote_play`; `rev` = its change seq.
    pub fn configuration(&self) -> rusqlite::Result<Document> {
        configuration(&self.connection)
    }

    pub fn create_player(&mut self, fields: &PlayerFields, now: f64) -> Result<PlayerId, EditError> {
        self.edit(|transaction| insert_player(transaction, fields, now))
    }

    /// Creates a player who owns the cartridge `uid`, or nobody if the cartridge is refused.
    pub fn create_player_with_cartridge(
        &mut self,
        fields: &PlayerFields,
        uid: &CartridgeUid,
        now: f64,
    ) -> Result<PlayerId, EditError> {
        self.edit(|transaction| {
            let id = insert_player(transaction, fields, now)?;
            insert_cartridge(transaction, uid, &id)?;
            Ok(id)
        })
    }

    pub fn update_player(&mut self, id: &PlayerId, fields: &PlayerFields) -> Result<(), EditError> {
        check_name(&fields.name)?;
        self.edit(|transaction| {
            require_player(transaction, id)?;
            let [session, daily, wait] = caps_values(fields.caps);
            let update = Query::update()
                .table(Players::Table)
                .values([
                    (Players::Name, fields.name.clone().into()),
                    (Players::ColourR, fields.colour[0].into()),
                    (Players::ColourG, fields.colour[1].into()),
                    (Players::ColourB, fields.colour[2].into()),
                    (Players::SessionMin, session.into()),
                    (Players::DailyMin, daily.into()),
                    (Players::WaitMin, wait.into()),
                ])
                .and_where(Expr::col(Players::Id).eq(id.as_str()))
                .to_owned();
            execute(transaction, &update)?;
            Ok(())
        })
    }

    /// Sets one cap of a capped player.
    pub fn set_cap(&mut self, id: &PlayerId, cap: CapKind, minutes: u32) -> Result<(), EditError> {
        let column = match cap {
            CapKind::Session => Players::SessionMin,
            CapKind::Daily => Players::DailyMin,
            CapKind::Wait => Players::WaitMin,
        };
        self.edit(|transaction| {
            require_player(transaction, id)?;
            let update = Query::update()
                .table(Players::Table)
                .value(column, minutes)
                .and_where(Expr::col(Players::Id).eq(id.as_str()))
                .and_where(Expr::col(Players::SessionMin).is_not_null())
                .to_owned();
            if execute(transaction, &update)? == 0 {
                return Err(EditError::BadInput("an unlimited player has no caps".to_owned()));
            }
            Ok(())
        })
    }

    /// Forgives the player's play before `now`.
    pub fn reset_day(&mut self, id: &PlayerId, now: f64) -> Result<(), EditError> {
        self.edit(|transaction| {
            require_player(transaction, id)?;
            let update = Query::update()
                .table(Players::Table)
                .value(Players::ResetAt, now)
                .and_where(Expr::col(Players::Id).eq(id.as_str()))
                .to_owned();
            execute(transaction, &update)?;
            Ok(())
        })
    }

    /// Removes the player (their id is never reused), frees their cartridges and takes them out of the
    /// games' audiences.
    pub fn remove_player(&mut self, id: &PlayerId, now: f64) -> Result<(), EditError> {
        self.edit(|transaction| {
            require_player(transaction, id)?;
            execute(
                transaction,
                Query::delete().from_table(Cartridges::Table).and_where(Expr::col(Cartridges::PlayerId).eq(id.as_str())),
            )?;
            execute(
                transaction,
                Query::delete().from_table(Enrolment::Table).and_where(Expr::col(Enrolment::PlayerId).eq(id.as_str())),
            )?;
            games::forget_player(transaction, id)?;
            let update = Query::update()
                .table(Players::Table)
                .value(Players::RemovedAt, now)
                .and_where(Expr::col(Players::Id).eq(id.as_str()))
                .to_owned();
            execute(transaction, &update)?;
            Ok(())
        })
    }

    pub fn assign_cartridge(&mut self, uid: &CartridgeUid, player: &PlayerId) -> Result<(), EditError> {
        self.edit(|transaction| {
            require_player(transaction, player)?;
            insert_cartridge(transaction, uid, player)
        })
    }

    pub fn unassign_cartridge(&mut self, uid: &CartridgeUid) -> Result<(), EditError> {
        self.edit(|transaction| {
            execute(
                transaction,
                Query::delete().from_table(Cartridges::Table).and_where(Expr::col(Cartridges::Uid).eq(uid.as_str())),
            )?;
            Ok(())
        })
    }

    /// Makes `player` the one who gets the next unknown cartridge that a console reads after
    /// `now`, for [`ENROLMENT_WAIT_S`]. Replaces any other player's wait.
    pub fn start_wait(&mut self, player: &PlayerId, now: f64) -> Result<Wait, EditError> {
        require_player(&self.connection, player)?;
        let wait = Wait { player_id: player.clone(), since: now, until: now + ENROLMENT_WAIT_S, uid: None };
        let upsert = Query::insert()
            .into_table(Enrolment::Table)
            .columns([Enrolment::Id, Enrolment::PlayerId, Enrolment::Since, Enrolment::Until, Enrolment::Uid])
            .values_panic([1.into(), player.as_str().into(), wait.since.into(), wait.until.into(), None::<String>.into()])
            .on_conflict(
                OnConflict::column(Enrolment::Id)
                    .update_columns([Enrolment::PlayerId, Enrolment::Since, Enrolment::Until, Enrolment::Uid])
                    .to_owned(),
            )
            .to_owned();
        execute(&self.connection, &upsert)?;
        Ok(wait)
    }

    /// The latest wait, over or not.
    pub fn wait(&self) -> rusqlite::Result<Option<Wait>> {
        let select = Query::select()
            .columns([Enrolment::PlayerId, Enrolment::Since, Enrolment::Until, Enrolment::Uid])
            .from(Enrolment::Table)
            .to_owned();
        row(&self.connection, &select, |row| {
            Ok(Wait {
                player_id: PlayerId(row.get(0)?),
                since: row.get(1)?,
                until: row.get(2)?,
                uid: row.get::<_, Option<String>>(3)?.map(CartridgeUid),
            })
        })
    }

    pub fn stop_wait(&self) -> rusqlite::Result<()> {
        execute(&self.connection, Query::delete().from_table(Enrolment::Table))?;
        Ok(())
    }

    /// Gives the unknown cartridge that `device` reports to the waiting player, if the console
    /// read it during the wait. A cartridge that belongs to someone already leaves the wait on.
    pub fn enrol(&mut self, device: &DeviceId, unknown: &UnknownCartridge, now: f64) -> Result<Option<Enrolled>, EditError> {
        let Some(wait) = self.wait()?.filter(|wait| wait.uid.is_none() && now < wait.until) else {
            return Ok(None);
        };
        let select = Query::select().column(Devices::SkewS).from(Devices::Table).and_where(Expr::col(Devices::Id).eq(device.0.as_str())).to_owned();
        let skew_s: Option<f64> = row(&self.connection, &select, |row| row.get(0))?.flatten();
        // seen_at is on the console's clock.
        if unknown.seen_at - skew_s.unwrap_or(0.0) < wait.since {
            return Ok(None);
        }
        let uid = CartridgeUid(unknown.uid.as_str().to_lowercase());
        match self.assign_cartridge(&uid, &wait.player_id) {
            Ok(()) => {}
            Err(EditError::CartridgeTaken { .. }) => return Ok(None),
            Err(error) => {
                self.stop_wait()?;
                return Err(error);
            }
        }
        let update = Query::update().table(Enrolment::Table).value(Enrolment::Uid, uid.as_str()).to_owned();
        execute(&self.connection, &update)?;
        Ok(Some(Enrolled { player_id: wait.player_id, uid }))
    }

    // --- Consoles ---

    pub fn create_device(&mut self, name: &str, now: f64) -> Result<NewToken, EditError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(EditError::BadInput("a console needs a name".to_owned()));
        }
        let transaction = self.connection.transaction()?;
        let select = Query::select()
            .column(Devices::Id)
            .from(Devices::Table)
            .and_where(Expr::col(Devices::Name).eq(name))
            .to_owned();
        if row(&transaction, &select, |_| Ok(()))?.is_some() {
            return Err(EditError::DeviceNameTaken(name.to_owned()));
        }
        let device_id = DeviceId(format!("d_{}", ids::random_hex(4)));
        let insert = Query::insert()
            .into_table(Devices::Table)
            .columns([Devices::Id, Devices::Name, Devices::CreatedAt])
            .values_panic([device_id.0.clone().into(), name.into(), now.into()])
            .to_owned();
        execute(&transaction, &insert)?;
        let token = insert_token(&transaction, &device_id, now)?;
        transaction.commit()?;
        Ok(NewToken { device_id, token })
    }

    /// Revokes the console's tokens and makes a new one.
    pub fn renew_token(&mut self, device: &DeviceId, now: f64) -> Result<NewToken, EditError> {
        let transaction = self.connection.transaction()?;
        require_device(&transaction, device)?;
        revoke_tokens(&transaction, device, now)?;
        let token = insert_token(&transaction, device, now)?;
        transaction.commit()?;
        Ok(NewToken { device_id: device.clone(), token })
    }

    pub fn revoke_tokens(&mut self, device: &DeviceId, now: f64) -> Result<(), EditError> {
        require_device(&self.connection, device)?;
        revoke_tokens(&self.connection, device, now)?;
        Ok(())
    }

    /// The console that `token` belongs to, unless revoked.
    pub fn device_for_token(&self, token: &str) -> rusqlite::Result<Option<DeviceId>> {
        let select = Query::select()
            .column(Tokens::DeviceId)
            .from(Tokens::Table)
            .and_where(Expr::col(Tokens::Hash).eq(ids::sha256_hex(token)))
            .and_where(Expr::col(Tokens::RevokedAt).is_null())
            .to_owned();
        row(&self.connection, &select, |row| Ok(DeviceId(row.get(0)?)))
    }

    pub fn devices(&self) -> rusqlite::Result<Vec<DeviceRow>> {
        let has_token = Expr::exists(
            Query::select()
                .expr(Expr::val(1))
                .from(Tokens::Table)
                .and_where(Expr::col((Tokens::Table, Tokens::DeviceId)).equals((Devices::Table, Devices::Id)))
                .and_where(Expr::col((Tokens::Table, Tokens::RevokedAt)).is_null())
                .to_owned(),
        );
        let select = Query::select()
            .columns([
                (Devices::Table, Devices::Id),
                (Devices::Table, Devices::Name),
                (Devices::Table, Devices::CreatedAt),
                (Devices::Table, Devices::LastSeen),
                (Devices::Table, Devices::SkewS),
                (Devices::Table, Devices::Status),
                (Devices::Table, Devices::StatusAt),
                (Devices::Table, Devices::UnknownUid),
                (Devices::Table, Devices::UnknownSeenAt),
                (Devices::Table, Devices::UnknownReceivedAt),
            ])
            .expr(has_token)
            .from(Devices::Table)
            .order_by((Devices::Table, Devices::Name), Order::Asc)
            .to_owned();
        rows(&self.connection, &select, |row| {
            let status: Option<String> = row.get(5)?;
            let unknown_uid: Option<String> = row.get(7)?;
            let unknown = match (unknown_uid, row.get::<_, Option<f64>>(8)?, row.get::<_, Option<f64>>(9)?) {
                (Some(uid), Some(seen_at), Some(received_at)) => {
                    Some(Sighting { uid: CartridgeUid(uid), seen_at, received_at })
                }
                _ => None,
            };
            Ok(DeviceRow {
                id: DeviceId(row.get(0)?),
                name: row.get(1)?,
                created_at: row.get(2)?,
                last_seen: row.get(3)?,
                skew_s: row.get(4)?,
                status: status.and_then(|status| serde_json::from_str(&status).ok()),
                status_at: row.get(6)?,
                unknown,
                has_token: row.get(10)?,
            })
        })
    }

    /// Records a request from the console: last seen, and the skew of its clock `device_time`.
    pub fn record_contact(&self, device: &DeviceId, now: f64, device_time: Option<f64>) -> rusqlite::Result<()> {
        let mut update = Query::update();
        update.table(Devices::Table).value(Devices::LastSeen, now).and_where(Expr::col(Devices::Id).eq(device.0.as_str()));
        if let Some(device_time) = device_time {
            update.value(Devices::SkewS, device_time - now);
        }
        execute(&self.connection, &update)?;
        Ok(())
    }

    /// Records a console's status and the unknown cartridge that it reports, if newer.
    pub fn record_status(
        &self,
        device: &DeviceId,
        now: f64,
        status: Option<&Status>,
        unknown: Option<&UnknownCartridge>,
    ) -> rusqlite::Result<()> {
        if let Some(status) = status {
            let mut update = Query::update();
            update
                .table(Devices::Table)
                .value(Devices::Status, serde_json::to_string(status).expect("a status serializes"))
                .value(Devices::StatusAt, now)
                .and_where(Expr::col(Devices::Id).eq(device.0.as_str()));
            if let Some(clock) = status.clock {
                update.value(Devices::SkewS, clock - now);
            }
            execute(&self.connection, &update)?;
        }
        if let Some(unknown) = unknown {
            let update = Query::update()
                .table(Devices::Table)
                .values([
                    (Devices::UnknownUid, unknown.uid.as_str().to_lowercase().into()),
                    (Devices::UnknownSeenAt, unknown.seen_at.into()),
                    (Devices::UnknownReceivedAt, now.into()),
                ])
                .and_where(Expr::col(Devices::Id).eq(device.0.as_str()))
                .cond_where(
                    Expr::col(Devices::UnknownSeenAt)
                        .is_null()
                        .or(Expr::col(Devices::UnknownSeenAt).lt(unknown.seen_at))
                        .or(Expr::col(Devices::UnknownUid).ne(unknown.uid.as_str().to_lowercase())),
                )
                .to_owned();
            execute(&self.connection, &update)?;
        }
        Ok(())
    }

    // --- Play ---

    /// Stores segments of `device` (upsert by `(device, epoch, seq)`: a segment's latest version
    /// wins, an older one sent late is ignored) and returns the ack.
    pub fn upsert_segments(
        &mut self,
        device: &DeviceId,
        epoch: &str,
        segments: &[Segment],
        now: f64,
    ) -> rusqlite::Result<Upsert> {
        let transaction = self.connection.transaction()?;
        let insert_epoch = Query::insert()
            .into_table(Epochs::Table)
            .columns([Epochs::DeviceId, Epochs::Epoch, Epochs::AckedSeq])
            .values_panic([device.0.clone().into(), epoch.into(), 0.into()])
            .on_conflict(OnConflict::columns([Epochs::DeviceId, Epochs::Epoch]).do_nothing().to_owned())
            .to_owned();
        execute(&transaction, &insert_epoch)?;
        let change_seq = seq_column(&transaction, Settings::ChangeSeq)? + 1;
        let mut changed_starts = Vec::new();
        for segment in segments {
            if upsert_segment(&transaction, device, epoch, segment, now, change_seq)? {
                changed_starts.push(segment.play.start);
            }
        }
        if !changed_starts.is_empty() {
            execute(&transaction, Query::update().table(Settings::Table).value(Settings::ChangeSeq, change_seq))?;
        }
        let acked_seq = advance_ack(&transaction, device, epoch, now)?;
        transaction.commit()?;
        Ok(Upsert { acked_seq, changed_starts })
    }

    /// Every epoch of every console with its ack.
    pub fn epochs(&self) -> rusqlite::Result<Vec<EpochRow>> {
        let highest = Query::select()
            .expr(Func::max(Expr::col((Segments::Table, Segments::Seq))))
            .from(Segments::Table)
            .and_where(Expr::col((Segments::Table, Segments::DeviceId)).equals((Epochs::Table, Epochs::DeviceId)))
            .and_where(Expr::col((Segments::Table, Segments::Epoch)).equals((Epochs::Table, Epochs::Epoch)))
            .to_owned();
        let select = Query::select()
            .columns([
                (Epochs::Table, Epochs::DeviceId),
                (Epochs::Table, Epochs::Epoch),
                (Epochs::Table, Epochs::AckedSeq),
            ])
            .expr(Func::coalesce([Expr::SubQuery(None, Box::new(highest.into())), Expr::val(0)]))
            .from(Epochs::Table)
            .to_owned();
        rows(&self.connection, &select, |row| {
            Ok(EpochRow {
                device_id: DeviceId(row.get(0)?),
                epoch: row.get(1)?,
                acked_seq: row.get(2)?,
                highest_seq: row.get(3)?,
            })
        })
    }

    /// Segments that ended after `end_after`, any console.
    pub fn plays_ending_after(&self, end_after: f64) -> rusqlite::Result<Vec<StoredPlay>> {
        let select = Query::select()
            .columns(segment_columns())
            .from(Segments::Table)
            .and_where(Expr::col(Segments::End).gt(end_after))
            .order_by(Segments::Start, Order::Asc)
            .to_owned();
        rows(&self.connection, &select, stored_play)
    }

    /// Segments that started in `from..until`, any console, by start.
    pub fn plays_starting_in(&self, from: f64, until: f64) -> rusqlite::Result<Vec<StoredPlay>> {
        let select = Query::select()
            .columns(segment_columns())
            .from(Segments::Table)
            .and_where(Expr::col(Segments::Start).gte(from))
            .and_where(Expr::col(Segments::Start).lt(until))
            .order_by(Segments::Start, Order::Asc)
            .to_owned();
        rows(&self.connection, &select, stored_play)
    }

    /// The document's `rev` for `device`: changes with the configuration and with other consoles'
    /// play of the last [`REMOTE_PLAY_WINDOW_S`].
    pub fn device_rev(&self, device: &DeviceId, now: f64) -> rusqlite::Result<u64> {
        let select = Query::select()
            .expr(Func::max(Expr::col(Segments::ChangeSeq)))
            .from(Segments::Table)
            .and_where(Expr::col(Segments::DeviceId).ne(device.0.as_str()))
            .and_where(Expr::col(Segments::End).gt(now - REMOTE_PLAY_WINDOW_S))
            .to_owned();
        let play_seq: Option<u64> = row(&self.connection, &select, |row| row.get(0))?.flatten();
        let config_seq = seq_column(&self.connection, Settings::ConfigSeq)?;
        Ok(play_seq.map_or(config_seq, |play_seq| Ord::max(play_seq, config_seq)))
    }

    /// The configuration document for `device`, with the other consoles' recent play.
    pub fn document_for(&self, device: &DeviceId, now: f64) -> rusqlite::Result<Document> {
        let mut document = configuration(&self.connection)?;
        document.rev = self.device_rev(device, now)?;
        let names: HashMap<DeviceId, String> =
            self.devices()?.into_iter().map(|device| (device.id, device.name)).collect();
        let players: HashSet<&PlayerId> = document.players.iter().map(|player| &player.id).collect();
        let remote_play = self
            .plays_ending_after(now - REMOTE_PLAY_WINDOW_S)?
            .into_iter()
            .filter(|stored| &stored.device_id != device && players.contains(&stored.play.player_id))
            .map(|stored| RemoteSegment {
                key: format!("{}/{}/{}", stored.device_id, stored.epoch, stored.seq),
                device: names.get(&stored.device_id).cloned().unwrap_or_else(|| stored.device_id.0.clone()),
                play: stored.play,
            })
            .collect();
        document.remote_play = remote_play;
        Ok(document)
    }

    // --- Parent sessions ---

    /// Starts a login session; returns the cookie value.
    pub fn create_web_session(&self, expires_at: f64) -> rusqlite::Result<String> {
        let cookie = ids::random_hex(32);
        let insert = Query::insert()
            .into_table(WebSessions::Table)
            .columns([WebSessions::Hash, WebSessions::Csrf, WebSessions::ExpiresAt])
            .values_panic([ids::sha256_hex(&cookie).into(), ids::random_hex(16).into(), expires_at.into()])
            .to_owned();
        execute(&self.connection, &insert)?;
        Ok(cookie)
    }

    pub fn web_session(&self, cookie: &str, now: f64) -> rusqlite::Result<Option<WebSession>> {
        let select = Query::select()
            .column(WebSessions::Csrf)
            .from(WebSessions::Table)
            .and_where(Expr::col(WebSessions::Hash).eq(ids::sha256_hex(cookie)))
            .and_where(Expr::col(WebSessions::ExpiresAt).gt(now))
            .to_owned();
        row(&self.connection, &select, |row| Ok(WebSession { csrf: row.get(0)? }))
    }

    pub fn delete_web_session(&self, cookie: &str) -> rusqlite::Result<()> {
        let delete = Query::delete()
            .from_table(WebSessions::Table)
            .and_where(Expr::col(WebSessions::Hash).eq(ids::sha256_hex(cookie)))
            .to_owned();
        execute(&self.connection, &delete)?;
        Ok(())
    }

    pub fn delete_expired_web_sessions(&self, now: f64) -> rusqlite::Result<()> {
        let delete =
            Query::delete().from_table(WebSessions::Table).and_where(Expr::col(WebSessions::ExpiresAt).lte(now)).to_owned();
        execute(&self.connection, &delete)?;
        Ok(())
    }

    // --- Reports ---

    fn report_select() -> sea_query::SelectStatement {
        Query::select()
            .columns([
                Reports::Id,
                Reports::WindowStart,
                Reports::WindowEnd,
                Reports::GeneratedAt,
                Reports::AmendedAt,
                Reports::Body,
                Reports::DeliveredAt,
            ])
            .from(Reports::Table)
            .to_owned()
    }

    fn stored_report(row: &Row<'_>) -> rusqlite::Result<StoredReport> {
        Ok(StoredReport {
            id: row.get(0)?,
            window_start: row.get(1)?,
            window_end: row.get(2)?,
            generated_at: row.get(3)?,
            amended_at: row.get(4)?,
            body: row.get(5)?,
            delivered_at: row.get(6)?,
        })
    }

    pub fn insert_report(&self, window_start: f64, window_end: f64, body: &str, now: f64) -> rusqlite::Result<i64> {
        let insert = Query::insert()
            .into_table(Reports::Table)
            .columns([Reports::WindowStart, Reports::WindowEnd, Reports::GeneratedAt, Reports::Body])
            .values_panic([window_start.into(), window_end.into(), now.into(), body.into()])
            .to_owned();
        execute(&self.connection, &insert)?;
        Ok(self.connection.last_insert_rowid())
    }

    /// Replaces a report's body, marking it amended at `now`.
    pub fn amend_report(&self, id: i64, body: &str, now: f64) -> rusqlite::Result<()> {
        let update = Query::update()
            .table(Reports::Table)
            .values([(Reports::Body, body.into()), (Reports::AmendedAt, now.into())])
            .and_where(Expr::col(Reports::Id).eq(id))
            .to_owned();
        execute(&self.connection, &update)?;
        Ok(())
    }

    pub fn mark_delivered(&self, id: i64, now: f64) -> rusqlite::Result<()> {
        let update = Query::update()
            .table(Reports::Table)
            .value(Reports::DeliveredAt, now)
            .and_where(Expr::col(Reports::Id).eq(id))
            .to_owned();
        execute(&self.connection, &update)?;
        Ok(())
    }

    pub fn report(&self, id: i64) -> rusqlite::Result<Option<StoredReport>> {
        let select = Self::report_select().and_where(Expr::col(Reports::Id).eq(id)).to_owned();
        row(&self.connection, &select, Self::stored_report)
    }

    pub fn report_ending_at(&self, window_end: f64) -> rusqlite::Result<Option<StoredReport>> {
        let select = Self::report_select().and_where(Expr::col(Reports::WindowEnd).eq(window_end)).to_owned();
        row(&self.connection, &select, Self::stored_report)
    }

    /// Reports whose window ended after `after`, latest first.
    pub fn reports_ending_after(&self, after: f64) -> rusqlite::Result<Vec<StoredReport>> {
        let select = Self::report_select()
            .and_where(Expr::col(Reports::WindowEnd).gt(after))
            .order_by(Reports::WindowEnd, Order::Desc)
            .to_owned();
        rows(&self.connection, &select, Self::stored_report)
    }

    pub fn undelivered_reports(&self) -> rusqlite::Result<Vec<StoredReport>> {
        let select = Self::report_select()
            .and_where(Expr::col(Reports::DeliveredAt).is_null())
            .order_by(Reports::WindowEnd, Order::Asc)
            .to_owned();
        rows(&self.connection, &select, Self::stored_report)
    }
}

fn require_device(connection: &Connection, device: &DeviceId) -> Result<(), EditError> {
    let select =
        Query::select().column(Devices::Id).from(Devices::Table).and_where(Expr::col(Devices::Id).eq(device.0.as_str())).to_owned();
    if row(connection, &select, |_| Ok(()))?.is_some() { Ok(()) } else { Err(EditError::NoSuchDevice) }
}

fn insert_token(connection: &Connection, device: &DeviceId, now: f64) -> rusqlite::Result<String> {
    let token = ids::random_hex(32);
    let insert = Query::insert()
        .into_table(Tokens::Table)
        .columns([Tokens::Hash, Tokens::DeviceId, Tokens::CreatedAt])
        .values_panic([ids::sha256_hex(&token).into(), device.0.clone().into(), now.into()])
        .to_owned();
    execute(connection, &insert)?;
    Ok(token)
}

fn revoke_tokens(connection: &Connection, device: &DeviceId, now: f64) -> rusqlite::Result<()> {
    let update = Query::update()
        .table(Tokens::Table)
        .value(Tokens::RevokedAt, now)
        .and_where(Expr::col(Tokens::DeviceId).eq(device.0.as_str()))
        .and_where(Expr::col(Tokens::RevokedAt).is_null())
        .to_owned();
    execute(connection, &update)?;
    Ok(())
}

/// Inserts or updates one segment; whether it was new or newer than the held one.
fn upsert_segment(
    connection: &Connection,
    device: &DeviceId,
    epoch: &str,
    segment: &Segment,
    now: f64,
    change_seq: u64,
) -> rusqlite::Result<bool> {
    let play = &segment.play;
    let held = |column: Segments| Expr::col((Segments::Table, column));
    let excluded = |column: Segments| Expr::col((Alias::new("excluded"), column));
    let is_newer = excluded(Segments::End).gt(held(Segments::End)).or(excluded(Segments::End)
        .eq(held(Segments::End))
        .and(excluded(Segments::PlayedS).gt(held(Segments::PlayedS)).or(excluded(Segments::IsOpen).lt(held(Segments::IsOpen)))));
    let mut columns = segment_columns().to_vec();
    columns.extend([Segments::ReceivedAt, Segments::ChangeSeq]);
    let insert = Query::insert()
        .into_table(Segments::Table)
        .columns(columns)
        .values_panic([
            device.0.clone().into(),
            epoch.into(),
            segment.seq.into(),
            play.player_id.as_str().into(),
            play.start.into(),
            play.end.into(),
            play.played_s.into(),
            play.is_open.into(),
            play.game.kind.as_str().into(),
            play.game.id.clone().into(),
            play.game.name.clone().into(),
            now.into(),
            change_seq.into(),
        ])
        .on_conflict(
            OnConflict::columns([Segments::DeviceId, Segments::Epoch, Segments::Seq])
                .update_columns([
                    Segments::PlayerId,
                    Segments::Start,
                    Segments::End,
                    Segments::PlayedS,
                    Segments::IsOpen,
                    Segments::GameKind,
                    Segments::GameId,
                    Segments::GameName,
                    Segments::ReceivedAt,
                    Segments::ChangeSeq,
                ])
                .action_and_where(is_newer)
                .to_owned(),
        )
        .to_owned();
    Ok(execute(connection, &insert)? > 0)
}

/// Moves the ack of `(device, epoch)` up over every held seq in a row, and over gaps that the
/// console can no longer fill (older than its retention); returns it.
fn advance_ack(connection: &Connection, device: &DeviceId, epoch: &str, now: f64) -> rusqlite::Result<u64> {
    let select = Query::select()
        .column(Epochs::AckedSeq)
        .from(Epochs::Table)
        .and_where(Expr::col(Epochs::DeviceId).eq(device.0.as_str()))
        .and_where(Expr::col(Epochs::Epoch).eq(epoch))
        .to_owned();
    let mut acked: u64 = row(connection, &select, |row| row.get(0))?.unwrap_or(0);
    let select = Query::select()
        .columns([Segments::Seq, Segments::Start])
        .from(Segments::Table)
        .and_where(Expr::col(Segments::DeviceId).eq(device.0.as_str()))
        .and_where(Expr::col(Segments::Epoch).eq(epoch))
        .and_where(Expr::col(Segments::Seq).gt(acked))
        .order_by(Segments::Seq, Order::Asc)
        .to_owned();
    for (seq, start) in rows(connection, &select, |row| Ok((row.get::<_, u64>(0)?, row.get::<_, f64>(1)?)))? {
        if seq != acked + 1 && start >= now - CONSOLE_RETENTION_S {
            break;
        }
        acked = seq;
    }
    let update = Query::update()
        .table(Epochs::Table)
        .value(Epochs::AckedSeq, acked)
        .and_where(Expr::col(Epochs::DeviceId).eq(device.0.as_str()))
        .and_where(Expr::col(Epochs::Epoch).eq(epoch))
        .to_owned();
    execute(connection, &update)?;
    Ok(acked)
}
