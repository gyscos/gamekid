//! Games: the catalog that each console sends, which games are enabled, for whom, and how well they
//! suit the consoles.

use std::collections::{BTreeMap, HashMap, HashSet};

use gamekid_admin_api::{GameEdit, GameInstall, GameState, Likelihood, Rating};
use gamekid_core::{Access, Audience, Catalog, Game, GameAccess, GameKey, GameKind, Handover, PlayerId};
use rusqlite::{Connection, Transaction};
use sea_query::{Expr, ExprTrait, Iden, OnConflict, Order, Query};

use super::{Devices, DeviceId, EditError, Segments, Store, execute, player_exists, row, rows};

/// Rows of one INSERT: 6 values each, and SQLite takes 32766 values.
const CATALOG_BATCH: usize = 1000;

#[derive(Iden)]
enum CatalogGames {
    Table,
    DeviceId,
    Kind,
    Id,
    Name,
    System,
    IsInstalled,
}

#[derive(Iden)]
enum Games {
    Table,
    Kind,
    Id,
    IsForEveryone,
    Handover,
}

#[derive(Iden)]
enum GamePlayers {
    Table,
    Kind,
    Id,
    PlayerId,
}

#[derive(Iden)]
enum GameRatings {
    Table,
    Kind,
    Id,
    Controls,
    Xbox,
    N100,
    Note,
}

fn likelihood(row: &rusqlite::Row<'_>, index: usize) -> rusqlite::Result<Likelihood> {
    let text: String = row.get(index)?;
    Likelihood::from_name(&text).ok_or_else(|| {
        let error = format!("{text:?} is not a likelihood");
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, error.into())
    })
}

fn ratings(connection: &Connection) -> rusqlite::Result<HashMap<GameKey, Rating>> {
    let select = Query::select()
        .columns([
            GameRatings::Kind,
            GameRatings::Id,
            GameRatings::Controls,
            GameRatings::Xbox,
            GameRatings::N100,
            GameRatings::Note,
        ])
        .from(GameRatings::Table)
        .to_owned();
    let ratings = rows(connection, &select, |row| {
        let rating = Rating {
            controls: likelihood(row, 2)?,
            xbox: likelihood(row, 3)?,
            n100: likelihood(row, 4)?,
            note: row.get(5)?,
        };
        Ok((key(row)?, rating))
    })?;
    Ok(ratings.into_iter().collect())
}

fn key(row: &rusqlite::Row<'_>) -> rusqlite::Result<GameKey> {
    let kind: String = row.get(0)?;
    Ok(GameKey { kind: GameKind::from_name(&kind), id: row.get(1)? })
}

/// The enabled games, by key.
pub(super) fn enabled(connection: &Connection) -> rusqlite::Result<Vec<GameAccess>> {
    let select = Query::select()
        .columns([GamePlayers::Kind, GamePlayers::Id, GamePlayers::PlayerId])
        .from(GamePlayers::Table)
        .order_by(GamePlayers::PlayerId, Order::Asc)
        .to_owned();
    let mut players: HashMap<GameKey, Vec<PlayerId>> = HashMap::new();
    for (game, player) in rows(connection, &select, |row| Ok((key(row)?, PlayerId(row.get(2)?))))? {
        players.entry(game).or_default().push(player);
    }
    let select = Query::select()
        .columns([Games::Kind, Games::Id, Games::IsForEveryone, Games::Handover])
        .from(Games::Table)
        .order_by(Games::Kind, Order::Asc)
        .order_by(Games::Id, Order::Asc)
        .to_owned();
    rows(connection, &select, |row| {
        let key = key(row)?;
        let handover: String = row.get(3)?;
        let audience = if row.get(2)? { Audience::Everyone } else { Audience::Only(players.remove(&key).unwrap_or_default()) };
        let handover = if handover == Handover::Close.as_str() { Handover::Close } else { Handover::Continue };
        Ok(GameAccess { key, access: Access { audience, handover } })
    })
}

/// Takes `player` out of every game's audience.
pub(super) fn forget_player(transaction: &Transaction<'_>, player: &PlayerId) -> rusqlite::Result<()> {
    let delete = Query::delete()
        .from_table(GamePlayers::Table)
        .and_where(Expr::col(GamePlayers::PlayerId).eq(player.as_str()))
        .to_owned();
    execute(transaction, &delete)?;
    Ok(())
}

fn disable(transaction: &Transaction<'_>, game: &GameKey) -> rusqlite::Result<()> {
    let players = Query::delete()
        .from_table(GamePlayers::Table)
        .and_where(Expr::col(GamePlayers::Kind).eq(game.kind.as_str()))
        .and_where(Expr::col(GamePlayers::Id).eq(game.id.as_str()))
        .to_owned();
    execute(transaction, &players)?;
    let record = Query::delete()
        .from_table(Games::Table)
        .and_where(Expr::col(Games::Kind).eq(game.kind.as_str()))
        .and_where(Expr::col(Games::Id).eq(game.id.as_str()))
        .to_owned();
    execute(transaction, &record)?;
    Ok(())
}

/// Enables a game that is off.
fn enable(transaction: &Transaction<'_>, game: &GameKey, access: &Access) -> rusqlite::Result<()> {
    let record = Query::insert()
        .into_table(Games::Table)
        .columns([Games::Kind, Games::Id, Games::IsForEveryone, Games::Handover])
        .values_panic([
            game.kind.as_str().into(),
            game.id.as_str().into(),
            (access.audience == Audience::Everyone).into(),
            access.handover.as_str().into(),
        ])
        .to_owned();
    execute(transaction, &record)?;
    let Audience::Only(players) = &access.audience else { return Ok(()) };
    for player in players {
        let insert = Query::insert()
            .into_table(GamePlayers::Table)
            .columns([GamePlayers::Kind, GamePlayers::Id, GamePlayers::PlayerId])
            .values_panic([game.kind.as_str().into(), game.id.as_str().into(), player.as_str().into()])
            .on_conflict(OnConflict::new().do_nothing().to_owned())
            .to_owned();
        execute(transaction, &insert)?;
    }
    Ok(())
}

impl Store {
    /// Applies all the edits, or none.
    pub fn edit_games(&mut self, edits: &[GameEdit]) -> Result<(), EditError> {
        let mut seen = HashSet::new();
        for GameEdit { key, .. } in edits {
            if key.id.is_empty() || key.kind == GameKind::Other {
                return Err(EditError::BadInput(format!("{:?} is not a game that can be enabled", key.id)));
            }
            if !seen.insert(key) {
                return Err(EditError::BadInput(format!("the game {key} is in the request twice")));
            }
        }
        self.edit(|transaction| {
            for GameEdit { key, access } in edits {
                disable(transaction, key)?;
                let Some(access) = access else { continue };
                if let Audience::Only(players) = &access.audience {
                    for player in players {
                        if !player_exists(transaction, player)? {
                            return Err(EditError::BadInput(format!("the game {key} is for an unknown player {player}")));
                        }
                    }
                }
                enable(transaction, key, access)?;
            }
            Ok(())
        })
    }

    /// Rates these games, whatever their former rating; the other games keep theirs.
    pub fn rate_games(&mut self, ratings: &[(GameKey, Rating)]) -> rusqlite::Result<()> {
        let transaction = self.connection.transaction()?;
        for (game, rating) in ratings {
            let upsert = Query::insert()
                .into_table(GameRatings::Table)
                .columns([
                    GameRatings::Kind,
                    GameRatings::Id,
                    GameRatings::Controls,
                    GameRatings::Xbox,
                    GameRatings::N100,
                    GameRatings::Note,
                ])
                .values_panic([
                    game.kind.as_str().into(),
                    game.id.as_str().into(),
                    rating.controls.as_str().into(),
                    rating.xbox.as_str().into(),
                    rating.n100.as_str().into(),
                    rating.note.as_str().into(),
                ])
                .on_conflict(
                    OnConflict::columns([GameRatings::Kind, GameRatings::Id])
                        .update_columns([
                            GameRatings::Controls,
                            GameRatings::Xbox,
                            GameRatings::N100,
                            GameRatings::Note,
                        ])
                        .to_owned(),
                )
                .to_owned();
            execute(&transaction, &upsert)?;
        }
        transaction.commit()
    }

    /// Replaces the catalog of `device`.
    pub fn set_catalog(&mut self, device: &DeviceId, catalog: &Catalog) -> rusqlite::Result<()> {
        let transaction = self.connection.transaction()?;
        let delete = Query::delete()
            .from_table(CatalogGames::Table)
            .and_where(Expr::col(CatalogGames::DeviceId).eq(device.0.as_str()))
            .to_owned();
        execute(&transaction, &delete)?;
        for batch in catalog.games.chunks(CATALOG_BATCH) {
            let mut insert = Query::insert();
            insert
                .into_table(CatalogGames::Table)
                .columns([
                    CatalogGames::DeviceId,
                    CatalogGames::Kind,
                    CatalogGames::Id,
                    CatalogGames::Name,
                    CatalogGames::System,
                    CatalogGames::IsInstalled,
                ])
                .on_conflict(OnConflict::new().do_nothing().to_owned());
            for entry in batch {
                insert.values_panic([
                    device.0.as_str().into(),
                    entry.game.kind.as_str().into(),
                    entry.game.id.as_str().into(),
                    entry.game.name.as_str().into(),
                    entry.system.as_str().into(),
                    entry.is_installed.into(),
                ]);
            }
            execute(&transaction, &insert)?;
        }
        let update = Query::update()
            .table(Devices::Table)
            .value(Devices::CatalogHash, catalog.hash.as_str())
            .and_where(Expr::col(Devices::Id).eq(device.0.as_str()))
            .to_owned();
        execute(&transaction, &update)?;
        transaction.commit()
    }

    /// The hash of the catalog that `device` sent last; empty if none.
    pub fn catalog_hash(&self, device: &DeviceId) -> rusqlite::Result<String> {
        let select = Query::select()
            .column(Devices::CatalogHash)
            .from(Devices::Table)
            .and_where(Expr::col(Devices::Id).eq(device.0.as_str()))
            .to_owned();
        Ok(row(&self.connection, &select, |row| row.get::<_, Option<String>>(0))?.flatten().unwrap_or_default())
    }

    /// Every game of every console's catalog, and the enabled games that no catalog has; by name.
    pub fn games(&self) -> rusqlite::Result<Vec<GameState>> {
        let mut access: HashMap<GameKey, Access> =
            enabled(&self.connection)?.into_iter().map(|game| (game.key, game.access)).collect();
        let mut ratings = ratings(&self.connection)?;
        let select = Query::select()
            .columns([
                (CatalogGames::Table, CatalogGames::Kind),
                (CatalogGames::Table, CatalogGames::Id),
                (CatalogGames::Table, CatalogGames::Name),
                (CatalogGames::Table, CatalogGames::System),
                (CatalogGames::Table, CatalogGames::IsInstalled),
            ])
            .column((Devices::Table, Devices::Name))
            .from(CatalogGames::Table)
            .inner_join(
                Devices::Table,
                Expr::col((Devices::Table, Devices::Id)).equals((CatalogGames::Table, CatalogGames::DeviceId)),
            )
            .order_by((Devices::Table, Devices::Name), Order::Asc)
            .to_owned();
        let mut games: BTreeMap<GameKey, GameState> = BTreeMap::new();
        let entries = rows(&self.connection, &select, |row| {
            let install = GameInstall { console: row.get(5)?, is_installed: row.get(4)? };
            Ok((key(row)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?, install))
        })?;
        for (key, name, system, install) in entries {
            let access = access.remove(&key);
            let rating = ratings.remove(&key);
            games
                .entry(key.clone())
                .or_insert_with(|| GameState {
                    game: Game { kind: key.kind, id: key.id, name },
                    system,
                    installs: Vec::new(),
                    access,
                    rating,
                })
                .installs
                .push(install);
        }
        for (key, access) in access {
            let name = self.played_name(&key)?.unwrap_or_else(|| key.id.clone());
            let game = Game { kind: key.kind, id: key.id.clone(), name };
            let state = GameState {
                game,
                system: key.kind.as_str().to_owned(),
                installs: Vec::new(),
                access: Some(access),
                rating: ratings.remove(&key),
            };
            games.insert(key, state);
        }
        let mut games: Vec<GameState> = games.into_values().collect();
        games.sort_by_cached_key(|state| state.game.name.to_lowercase());
        Ok(games)
    }

    /// The game's name in its latest play.
    fn played_name(&self, game: &GameKey) -> rusqlite::Result<Option<String>> {
        let select = Query::select()
            .column(Segments::GameName)
            .from(Segments::Table)
            .and_where(Expr::col(Segments::GameKind).eq(game.kind.as_str()))
            .and_where(Expr::col(Segments::GameId).eq(game.id.as_str()))
            .order_by(Segments::Start, Order::Desc)
            .limit(1)
            .to_owned();
        row(&self.connection, &select, |row| row.get(0))
    }
}
