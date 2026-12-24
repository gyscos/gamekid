//! Play time limits on the GameKid: a player's NFC cartridge in the slot unlocks the console, and
//! their caps (from the gamekid-admin service) lock it again.
//!
//! Usage:
//!     gamekid-timekeeper              run the service (root, gamekid-timekeeper.service)
//!     gamekid-timekeeper send LINE    send one command to the running service, e.g.
//!                                     "insert NAME" or "remove" (a stand-in for the reader),
//!                                     "status", "dump PATH.bmp" (the lock screen's next frame)
//!     gamekid-timekeeper nfc          print what the NFC reader sees (stop the service first)
//!     gamekid-timekeeper catalog      print the catalog of games that the service gets
//!
//! The cartridges are NFC tags read by a PN532 (see `nfc`). Locking keeps the running game: the
//! service saves it where it can (RetroArch: a save state that it resumes from), freezes it
//! (cgroup freezer of gamekid-game.scope, where gamekid-game-run starts every game, and of the
//! scopes that Steam runs its games in), and draws gamekid-lockscreen over it with a screenshot of
//! that moment. gamekid-pad stops forwarding the controls while it is locked and reports the
//! buttons here instead: holding A closes the frozen game, holding Start unlocks for the
//! cartridge in the slot if its player has time left, the other buttons do nothing. Putting a
//! cartridge in unlocks for its player if they have time left; taking it out locks at once. A
//! cartridge left in never unlocks by itself (the end of a wait, a new day, a reset, a new
//! configuration): Start must be held. A cartridge put in while the screen sleeps wakes it first.
//!
//! A session is continuous play: a break of at least the player's "wait" starts a new one. When a
//! session reaches its cap, the player waits "wait" from that moment; when the day's total reaches
//! its cap, until the next `day_start` (in the configuration's timezone). Time counts only while a
//! game runs, not in the menus; `idle_lock_min` without input during a game locks the console. The
//! rules are gamekid-core's, shared with the service.
//!
//! Players and settings come from the service's configuration document (admin/PROTOCOL.md),
//! long-polled with the URL and token of /etc/gamekid/admin.toml and cached in the database, so
//! the console works offline and after an offline reboot. Every player comes from it, the
//! unlimited ones (the parents) included. The settings of /etc/gamekid/players.toml apply until a
//! first document arrives. While no player is known (no document yet, or one without players),
//! the console is open: play is unlimited and not recorded, as before the time limits. Play is recorded as
//! segments (one per stretch of play by one player in one game) in
//! /var/lib/gamekid/timekeeper.sqlite and uploaded to the service, which also gets the console's
//! status. Usage is derived from the segments (and the other consoles' play in the document),
//! never stored as counters. The wall clock never goes back past the latest time it has shown.
//!
//! The service also gets the catalog of every game that the console has or can install (see
//! `catalog`), so that the parents choose from it. Their choice comes back in the configuration:
//! which players see which game, and whether the next player goes on with it (see `access`). At a
//! login, the paused game closes first if the player must not go on with it, and ES-DE restarts
//! behind the lock screen if they see other games than it shows (see `shelf` and `menu`). While
//! the service says nothing about games, every player sees those of /etc/gamekid/games.conf. The
//! lock screen shows the splash in place of a game, or of a list, that is not for every player.

mod access;
mod catalog;
mod clock;
mod config;
mod control;
mod game;
mod keeper;
mod ledger;
mod lockscreen;
mod menu;
mod nfc;
mod roster;
mod shelf;
mod steam;
mod store;
mod sync;
mod systems;
mod text;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gamekid_core::CartridgeUid;
use log::{error, info};
use tokio::signal::unix::{SignalKind, signal};

use crate::clock::{Clock, WallClock};
use crate::config::{AdminConfig, Fallback};
use crate::game::{GameScope, LIBRARY_DIR, ROMS_DIR};
use crate::keeper::{Games, Keeper, Parts, Screen, TICK};
use crate::ledger::Ledger;
use crate::lockscreen::{KioskUser, LockScreen, Scene};
use crate::menu::{EsDe, Menu};
use crate::roster::{Roster, read_document};
use crate::shelf::Shelf;
use crate::store::Store;
use crate::sync::{CatalogSync, ConfigPoll, HttpTransport};

const PLAYERS_PATH: &str = "/etc/gamekid/players.toml";
const ADMIN_PATH: &str = "/etc/gamekid/admin.toml";
const SYSTEMS_PATH: &str = "/etc/gamekid/systems.toml";
const GAMES_CONF_PATH: &str = "/etc/gamekid/games.conf";
/// What gamekid-link-roms and gamekid-fetch-media read: `enabled.json` and `wanted`.
const MENU_DIR: &str = "/var/lib/gamekid/menu";
/// Exists while the lock screen covers ES-DE.
const COVER_PATH: &str = "/run/gamekid/lock-screen-up";
const DATABASE_PATH: &str = "/var/lib/gamekid/timekeeper.sqlite";
const SOCKET_PATH: &str = "/run/gamekid/timekeeper.sock";
const KIOSK_USER: &str = "gamekid";

/// RGB.
pub type Colour = [u8; 3];

#[derive(Debug, thiserror::Error)]
enum StartError {
    #[error(transparent)]
    Config(#[from] config::ConfigError),
    #[error(transparent)]
    Store(#[from] store::StoreError),
    #[error(transparent)]
    Rules(#[from] gamekid_core::Error),
    #[error("user {0}: {1}")]
    User(&'static str, String),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

/// Logs the message alone (journald adds the rest).
struct MessageLogger;

impl log::Log for MessageLogger {
    fn enabled(&self, metadata: &log::Metadata<'_>) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            eprintln!("{}", record.args());
        }
    }

    fn flush(&self) {}
}

static LOGGER: MessageLogger = MessageLogger;

impl Screen for LockScreen {
    fn send(&self, lines: &[&str]) -> bool {
        LockScreen::send(self, lines)
    }

    fn keep_alive(&self) {
        LockScreen::keep_alive(self);
    }

    fn show_scene(&self, scene: &Scene) {
        LockScreen::show_scene(self, scene);
    }

    async fn screenshot(&self) -> bool {
        LockScreen::screenshot(self).await
    }

    fn shot_command(&self) -> String {
        format!("shot {}", self.shot_path.display())
    }

    fn is_locked(&self) -> bool {
        LockScreen::is_locked(self)
    }

    async fn locked(&self) {
        LockScreen::locked(self).await;
    }

    fn stop(&self) {
        LockScreen::stop(self);
    }
}

impl Games for GameScope {
    fn running(&self) -> Option<game::Running> {
        GameScope::running(self)
    }

    fn set_frozen(&self, is_frozen: bool) {
        GameScope::set_frozen(self, is_frozen);
    }

    async fn save(&self, running: &game::Running) {
        GameScope::save(self, running).await;
    }

    async fn close(&self) -> game::Closed {
        GameScope::close(self).await
    }

    fn identify(&self, running: &game::Running) -> gamekid_core::Game {
        GameScope::identify(self, running)
    }
}

/// The roster to start with: the cached document's, else players.toml's settings and nobody.
fn initial_roster(store: &Store, fallback: &Fallback) -> Result<Roster, StartError> {
    let Some(json) = store.document()? else {
        info!("no configuration from the service yet");
        return Ok(Roster::fallback(fallback)?);
    };
    match read_document(&json) {
        Ok(document) => Ok(Roster::from_document(document)?),
        Err(error) => {
            error!("cached configuration: {error}: ignored");
            Ok(Roster::fallback(fallback)?)
        }
    }
}

fn kiosk_user() -> Result<nix::unistd::User, StartError> {
    nix::unistd::User::from_name(KIOSK_USER)
        .map_err(|error| StartError::User(KIOSK_USER, error.to_string()))?
        .ok_or_else(|| StartError::User(KIOSK_USER, "missing".into()))
}

/// Where the games of the kiosk user, whose home is `home`, are.
fn game_sources(home: &Path) -> catalog::Sources {
    catalog::Sources {
        library: PathBuf::from(LIBRARY_DIR),
        systems: PathBuf::from(SYSTEMS_PATH),
        scummvm_ini: home.join(".config/scummvm/scummvm.ini"),
        steam: home.join(".local/share/Steam"),
    }
}

fn es_de(user: &nix::unistd::User, kiosk: KioskUser) -> EsDe {
    let menu_dir = Path::new(MENU_DIR);
    let shelf = Shelf {
        sources: game_sources(&user.dir),
        games_conf: PathBuf::from(GAMES_CONF_PATH),
        all: Path::new(ROMS_DIR).join("all"),
        shown: Path::new(ROMS_DIR).join("games"),
        shown_owner: user.uid.as_raw(),
        enabled_file: menu_dir.join("enabled.json"),
    };
    EsDe::new(
        shelf,
        kiosk,
        menu_dir.join("wanted"),
        PathBuf::from(COVER_PATH),
    )
}

async fn run() -> Result<(), StartError> {
    let fallback = Fallback::load(Path::new(PLAYERS_PATH))?;
    let admin = AdminConfig::load(Path::new(ADMIN_PATH)).unwrap_or_else(|error| {
        error!("{error}: not syncing");
        None
    });
    let store = Store::open(Path::new(DATABASE_PATH))?;
    let clock: Arc<dyn Clock> = Arc::new(WallClock::new(store.clock_floor()?));
    let ledger = Ledger::load(&store, clock.now())?;
    let roster = initial_roster(&store, &fallback)?;
    let user = kiosk_user()?;
    let sources = game_sources(&user.dir);
    let runtime_dir = PathBuf::from(format!("/run/user/{}", user.uid));
    let games = GameScope::new(user.uid.as_raw(), &user.dir, &runtime_dir);
    let kiosk = KioskUser {
        name: KIOSK_USER.into(),
        runtime_dir,
    };
    let menu = es_de(&user, kiosk.clone());
    let screen = LockScreen::new(kiosk);

    let (events, mut event_receiver) = tokio::sync::mpsc::unbounded_channel();
    let uploads = if let Some(admin) = &admin {
        let rev = match roster.source {
            roster::Source::Document { rev } => Some(rev),
            roster::Source::Fallback => None,
        };
        Some(sync::start(
            Arc::new(HttpTransport::new(admin)),
            ConfigPoll::new(rev),
            CatalogSync::new(Box::new(move || sources.catalog())),
            clock.clone(),
            events,
        ))
    } else {
        info!("no {ADMIN_PATH}: not syncing with the service");
        None
    };
    let keeper = Keeper::new(Parts {
        roster,
        store,
        ledger,
        clock,
        games,
        screen,
        menu,
        uploads,
    });
    let _fail_open = FailOpen(keeper.clone());
    let listener = control::listen(Path::new(SOCKET_PATH))?;
    tokio::task::spawn_local(control::serve(listener, keeper.clone()));
    keeper.start();

    let (cartridges, mut cartridge_receiver) =
        tokio::sync::mpsc::unbounded_channel::<Option<String>>();
    let stop_nfc = Arc::new(AtomicBool::new(false));
    {
        let stop_nfc = stop_nfc.clone();
        std::thread::Builder::new()
            .name("nfc".into())
            .spawn(move || {
                nfc::watch(|uid| drop(cartridges.send(uid)), &stop_nfc);
            })?;
    }
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let mut ticks = tokio::time::interval(TICK);
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = ticks.tick() => keeper.tick(),
            Some(event) = event_receiver.recv() => keeper.handle(event),
            Some(uid) = cartridge_receiver.recv() => {
                let keeper = keeper.clone();
                tokio::task::spawn_local(async move { keeper.read_cartridge(uid.map(CartridgeUid)).await });
            }
            _ = terminate.recv() => break,
            _ = interrupt.recv() => break,
        }
    }
    stop_nfc.store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

/// Unfreezes the game and takes the lock screen down when the service ends, however it ends.
struct FailOpen<S: Screen + 'static, G: Games + 'static, M: Menu + 'static>(Rc<Keeper<S, G, M>>);

impl<S: Screen + 'static, G: Games + 'static, M: Menu + 'static> Drop for FailOpen<S, G, M> {
    fn drop(&mut self) {
        self.0.stop();
    }
}

fn print_cartridges() -> i32 {
    let stop = AtomicBool::new(false);
    nfc::watch(
        |uid| {
            let time = jiff::ZonedDateTime::now().strftime("%H:%M:%S").to_string();
            println!("{time} {}", uid.as_deref().unwrap_or("none"));
        },
        &stop,
    );
    0
}

fn print_catalog() -> i32 {
    let user = match kiosk_user() {
        Ok(user) => user,
        Err(error) => {
            error!("{error}");
            return 1;
        }
    };
    let catalog = game_sources(&user.dir).catalog();
    for entry in &catalog.games {
        let state = if entry.is_installed { "installed" } else { "-" };
        println!(
            "{}\t{state}\t{}\t{}",
            entry.system, entry.game.name, entry.game.id
        );
    }
    println!("{} games, hash {}", catalog.games.len(), catalog.hash);
    0
}

fn main() {
    log::set_logger(&LOGGER).expect("one logger");
    log::set_max_level(log::LevelFilter::Info);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(String::as_str) {
        Some("send") => {
            control::send(Path::new(SOCKET_PATH), &args[1..].join(" ")).unwrap_or_else(|error| {
                eprintln!("{SOCKET_PATH}: {error}");
                1
            })
        }
        Some("nfc") if args.len() == 1 => print_cartridges(),
        Some("catalog") if args.len() == 1 => print_catalog(),
        None => {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("tokio runtime");
            let local = tokio::task::LocalSet::new();
            match local.block_on(&runtime, run()) {
                Ok(()) => 0,
                Err(error) => {
                    error!("{error}");
                    1
                }
            }
        }
        _ => {
            let usage: String = include_str!("main.rs")
                .lines()
                .skip_while(|line| !line.starts_with("//! Usage:"))
                .take_while(|line| *line != "//!")
                .fold(String::new(), |usage, line| {
                    usage
                        + line
                            .trim_start_matches("//!")
                            .strip_prefix(' ')
                            .unwrap_or("")
                        + "\n"
                });
            eprint!("{usage}");
            2
        }
    };
    std::process::exit(code);
}

/// A fresh directory for a test's files: under $`GAMEKID_TEST_DIR`, else the system's temporary
/// directory.
#[cfg(test)]
pub fn test_dir(name: &str) -> PathBuf {
    let root = std::env::var_os("GAMEKID_TEST_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let directory = root.join(format!("timekeeper-{name}"));
    let _ = std::fs::remove_dir_all(&directory);
    std::fs::create_dir_all(&directory).unwrap();
    directory
}
