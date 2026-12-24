//! The SQLite file: opening and schema migrations.

use std::path::Path;

use rusqlite::Connection;

/// Schema versions, in order; `PRAGMA user_version` is how many have been applied.
const MIGRATIONS: &[&str] = &[r#"
CREATE TABLE settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    day_start TEXT NOT NULL,
    idle_lock_min INTEGER NOT NULL,
    timezone TEXT NOT NULL,
    -- Bumped by every change that a configuration document can show (edits, play).
    change_seq INTEGER NOT NULL,
    -- change_seq of the latest configuration edit.
    config_seq INTEGER NOT NULL,
    created_at REAL NOT NULL
);

-- Removed players stay (removed_at set): their ids are never reused and their play stays named.
CREATE TABLE players (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    colour_r INTEGER NOT NULL,
    colour_g INTEGER NOT NULL,
    colour_b INTEGER NOT NULL,
    session_min INTEGER,
    daily_min INTEGER,
    wait_min INTEGER,
    reset_at REAL,
    created_at REAL NOT NULL,
    removed_at REAL,
    CHECK ((session_min IS NULL) = (daily_min IS NULL) AND (daily_min IS NULL) = (wait_min IS NULL))
);

CREATE TABLE cartridges (
    uid TEXT PRIMARY KEY,
    player_id TEXT NOT NULL REFERENCES players (id)
);

CREATE TABLE devices (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    created_at REAL NOT NULL,
    last_seen REAL,
    -- Console clock minus service clock at the last request, in seconds.
    skew_s REAL,
    status TEXT,
    status_at REAL,
    unknown_uid TEXT,
    unknown_seen_at REAL,
    unknown_received_at REAL
);

-- Console tokens, by SHA-256 (hex).
CREATE TABLE tokens (
    hash TEXT PRIMARY KEY,
    device_id TEXT NOT NULL REFERENCES devices (id),
    created_at REAL NOT NULL,
    revoked_at REAL
);

CREATE TABLE epochs (
    device_id TEXT NOT NULL REFERENCES devices (id),
    epoch TEXT NOT NULL,
    acked_seq INTEGER NOT NULL,
    PRIMARY KEY (device_id, epoch)
);

CREATE TABLE segments (
    device_id TEXT NOT NULL,
    epoch TEXT NOT NULL,
    seq INTEGER NOT NULL,
    player_id TEXT NOT NULL,
    start REAL NOT NULL,
    "end" REAL NOT NULL,
    played_s REAL NOT NULL,
    is_open INTEGER NOT NULL,
    game_kind TEXT NOT NULL,
    game_id TEXT NOT NULL,
    game_name TEXT NOT NULL,
    received_at REAL NOT NULL,
    change_seq INTEGER NOT NULL,
    PRIMARY KEY (device_id, epoch, seq),
    FOREIGN KEY (device_id, epoch) REFERENCES epochs (device_id, epoch)
);
CREATE INDEX segments_end ON segments ("end");
CREATE INDEX segments_start ON segments (start);

-- Parent login sessions, by SHA-256 (hex) of the cookie.
CREATE TABLE web_sessions (
    hash TEXT PRIMARY KEY,
    csrf TEXT NOT NULL,
    expires_at REAL NOT NULL
);

CREATE TABLE reports (
    id INTEGER PRIMARY KEY,
    window_start REAL NOT NULL,
    window_end REAL NOT NULL UNIQUE,
    generated_at REAL NOT NULL,
    amended_at REAL,
    -- JSON, report::Body.
    body TEXT NOT NULL,
    delivered_at REAL
);
"#, r"
-- The player who gets the next unknown cartridge that a console reads (one at a time). uid is set
-- once a cartridge was given to them; the row stays until the next wait, for the waiting page.
CREATE TABLE enrolment (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    player_id TEXT NOT NULL REFERENCES players (id),
    since REAL NOT NULL,
    until REAL NOT NULL,
    uid TEXT
);
", r"
-- Hash of the catalog that the console sent last.
ALTER TABLE devices ADD COLUMN catalog_hash TEXT;

-- Every game that a console has or can install, as it sent them.
CREATE TABLE catalog_games (
    device_id TEXT NOT NULL REFERENCES devices (id),
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    name TEXT NOT NULL,
    system TEXT NOT NULL,
    is_installed INTEGER NOT NULL,
    PRIMARY KEY (device_id, kind, id)
) WITHOUT ROWID;

-- The enabled games; every other game is off.
CREATE TABLE games (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    -- 0: for its game_players only (nobody if there are none).
    is_for_everyone INTEGER NOT NULL,
    -- When another player logs in: continue, close.
    handover TEXT NOT NULL,
    PRIMARY KEY (kind, id)
) WITHOUT ROWID;

CREATE TABLE game_players (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    player_id TEXT NOT NULL REFERENCES players (id),
    PRIMARY KEY (kind, id, player_id),
    FOREIGN KEY (kind, id) REFERENCES games (kind, id)
) WITHOUT ROWID;
", r"
-- Rough guesses of how well games suit the consoles: no, maybe or yes.
CREATE TABLE game_ratings (
    kind TEXT NOT NULL,
    id TEXT NOT NULL,
    controls TEXT NOT NULL,
    xbox TEXT NOT NULL,
    n100 TEXT NOT NULL,
    note TEXT NOT NULL,
    PRIMARY KEY (kind, id)
) WITHOUT ROWID;
"];

/// Opens (creating if needed) the database at `path` and brings its schema up to date.
pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    prepare(Connection::open(path)?)
}

/// An empty database in memory, for tests.
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    prepare(Connection::open_in_memory()?)
}

fn prepare(mut connection: Connection) -> rusqlite::Result<Connection> {
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    connection.busy_timeout(std::time::Duration::from_secs(5))?;
    let applied: usize = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    for (index, migration) in MIGRATIONS.iter().enumerate().skip(applied) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(migration)?;
        transaction.pragma_update(None, "user_version", index + 1)?;
        transaction.commit()?;
    }
    Ok(connection)
}
