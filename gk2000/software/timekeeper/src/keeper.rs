//! The timekeeper: locks and unlocks the console for the cartridge in the slot, counts play while
//! a game runs, enforces the caps, and keeps the service informed.
//!
//! Everything runs on one thread (a tokio `LocalSet`): the state is in a `RefCell`, never borrowed
//! across an await. Lock, unlock and close are transitions, one at a time (`transition`); the tick
//! goes on during them, as do the events, which wait for the transition when they need one.
//! Players are referred to by id everywhere, so a player edited while playing stays the same one.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use gamekid_core::{
    Availability, CartridgeUid, Game, Play, Player, PlayerId, SegmentsRequest, Standing, Status,
    UnknownCartridge,
};
use log::{error, info, warn};
use serde::Serialize;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::Instant;

use crate::access::{GameRules, Paused};
use crate::clock::Clock;
use crate::game::{Closed, Running};
use crate::ledger::{Ledger, Recorded};
use crate::lockscreen::{Action, Scene};
use crate::menu::{Menu, MenuList, Restarted};
use crate::roster::{Roster, Source, read_document};
use crate::shelf::ShelfGame;
use crate::store::{Store, StoreError};
use crate::sync::{ErrorLog, Event, OUTBOX_LIMIT, SyncState, Uplink, Upload};
use crate::text::{NNBSP, back_at_text, clock_text, duration_text};

pub const TICK: Duration = Duration::from_millis(250);
/// Longer gaps between ticks (a stalled system) aren't counted as play.
const MAX_TICK: Duration = Duration::from_secs(1);
/// Between writes of the open segment and the clock floor.
const FLUSH_INTERVAL: Duration = Duration::from_secs(30);
const WARNING_S: f64 = 60.0;
const COUNTDOWN_S: f64 = 10.0;
/// How long the lock screen's buttons are held: A to close the game, Start to play.
const HOLD_TO_CLOSE: Duration = Duration::from_millis(1500);
const HOLD_TO_PLAY: Duration = Duration::from_millis(1500);
/// gamekid-lockscreen's `UNLOCK_MS`.
const UNLOCK_ANIMATION: Duration = Duration::from_millis(500);
/// After "lock splash": `UNLOCK_MS`, then gamekid-lockscreen's `SPLASH_FADE_MS`.
const SPLASH_UNLOCK_ANIMATION: Duration = Duration::from_millis(1000);
/// A new player's name on the lock screen before it opens: `SWAP_MS`, then time to read it.
const GREETING: Duration = Duration::from_millis(1600);
/// How long a login at boot waits for the lock screen once ES-DE is ready: usually ~2 s (the boot
/// splash fades, then shrinks into the card).
const BOOT_LOCK_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a tag read waits for a sleeping screen: gamekid-pad's splash while the screen comes
/// back (`WAKE_SPLASH_S`), and its fade.
const WAKE_TIMEOUT: Duration = Duration::from_secs(12);
/// After an unlock, gamekid-pad ends ES-DE's screensaver once the lock screen is gone ("wake"):
/// while it is up, it has the keyboard focus, and ES-DE doesn't get the key.
const SCREENSAVER_DISMISS_DELAY: Duration = Duration::from_millis(300);
/// The boot splash: the lock screen's card at boot and for what not everyone may see, and its
/// background once the game is closed.
const SPLASH_PATH: &str = "/usr/share/plymouth/themes/gamekid/splash.png";

const TITLE_NOT_YET: &str = "Pas encore\u{202f}!";
const TITLE_GREETING: &str = "À toi de jouer\u{202f}!";
const TITLE_NO_MORE_TODAY: &str = "Plus de temps aujourd’hui";
/// While a game closes or ES-DE restarts.
const LINE_WAIT: &str = "Un petit instant…";

/// The lock screen, as the timekeeper drives it (`LockScreen`; a recorder in tests).
pub trait Screen {
    /// Sends commands, starting the lock screen if needed; false if it isn't running.
    fn send(&self, lines: &[&str]) -> bool;
    fn keep_alive(&self);
    fn show_scene(&self, scene: &Scene);
    /// Takes a screenshot of the game for the lock screen's background; false if none came.
    async fn screenshot(&self) -> bool;
    /// The `shot` command for the last screenshot.
    fn shot_command(&self) -> String;
    /// Whether the animation of the last "lock" has ended: at boot, not while the boot splash is up.
    fn is_locked(&self) -> bool;
    /// Waits until `is_locked`.
    async fn locked(&self);
    fn stop(&self);
}

/// The game processes, as the timekeeper handles them (`GameScope`; a fake in tests).
pub trait Games {
    fn running(&self) -> Option<Running>;
    fn set_frozen(&self, is_frozen: bool);
    async fn save(&self, running: &Running);
    async fn close(&self) -> Closed;
    fn identify(&self, running: &Running) -> Game;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LockReason {
    Startup,
    Removed,
    SessionOver,
    DayOver,
    Idle,
}

impl LockReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Removed => "removed",
            Self::SessionOver => "session_over",
            Self::DayOver => "day_over",
            Self::Idle => "idle",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Self::Startup => "Insère ta cartouche",
            Self::Removed => "Pause",
            Self::SessionOver => "C’est l’heure de la pause\u{202f}!",
            Self::DayOver => "C’est tout pour aujourd’hui\u{202f}!",
            Self::Idle => "Tu es toujours là\u{202f}?",
        }
    }
}

/// What a lock shows in the lock screen's card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Card {
    /// A screenshot of the screen under the lock screen (the frozen game, or ES-DE).
    Screenshot,
    /// The boot splash, which shrinks into the card once gamekid-splash-cover's splash is gone; a
    /// screenshot if a game runs (one that gamekid-frontend resumed).
    BootSplash,
}

impl Card {
    /// The lock screen's command to lock with this card.
    fn lock_command(self) -> &'static str {
        match self {
            Self::Screenshot => "lock",
            Self::BootSplash => "lock splash",
        }
    }
}

#[derive(Debug, Clone)]
struct Lock {
    reason: LockReason,
    /// Who was playing.
    player: Option<PlayerId>,
    /// Their session so far.
    played_s: f64,
    card: Card,
    /// What the card showed is gone (a closed game): the splash replaced it.
    is_card_hidden: bool,
}

impl Lock {
    /// When players become known while the console runs.
    const STARTUP: Self = Self {
        reason: LockReason::Startup,
        player: None,
        played_s: 0.0,
        card: Card::Screenshot,
        is_card_hidden: false,
    };
    /// When the timekeeper starts (at boot, behind the boot splash).
    const BOOT: Self = Self {
        card: Card::BootSplash,
        ..Self::STARTUP
    };

    /// How long the lock screen takes to unlock: the card grows back to full screen, and the boot
    /// splash then fades out to what is behind. Without the card, everything fades at once.
    fn unlock_animation(&self) -> Duration {
        match self.card {
            Card::BootSplash if !self.is_card_hidden => SPLASH_UNLOCK_ANIMATION,
            _ => UNLOCK_ANIMATION,
        }
    }
}

/// What a login (or the start of the open mode) changes behind the lock screen.
#[derive(Debug)]
struct Handoff {
    list: MenuList,
    /// The paused game closes first.
    is_game_closed: bool,
    /// ES-DE does not show `list` yet.
    is_menu_awaited: bool,
}

impl Handoff {
    fn takes_time(&self) -> bool {
        self.is_game_closed || self.is_menu_awaited
    }
}

/// Where `player` stands at `now`, from the console's own play and the other consoles'.
pub fn standing(roster: &Roster, ledger: &Ledger, player: &Player, now: f64) -> Standing {
    let plays: Vec<&Play> = ledger.plays().chain(roster.remote_play()).collect();
    gamekid_core::standing(player, &plays, &roster.days, now)
}

/// The list that ES-DE is to show, against the enabled games.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListAge {
    Current,
    /// The enabled games changed since. ES-DE gets the new list at the next login, or when the
    /// running game ends.
    Stale,
}

struct State {
    roster: Roster,
    /// The tag in the reader, known or not.
    slot: Option<CartridgeUid>,
    /// Whose cartridge is in the slot.
    cartridge: Option<PlayerId>,
    /// None: locked.
    unlocked_for: Option<PlayerId>,
    lock: Option<Lock>,
    /// The lock screen shows the current lock.
    is_presented: bool,
    /// The lock screen's scene offers to play (the "JOUER" action).
    is_play_shown: bool,
    /// A cartridge went in while someone else played: the lock that follows greets it.
    is_swapped: bool,
    last_input: Instant,
    last_tick: Instant,
    last_flush: Instant,
    /// The lock screen's buttons being held, until their action.
    holds: HashMap<Action, tokio::task::JoinHandle<()>>,
    warning_shown: String,
    /// The last tag read that is nobody's, for the service to assign.
    unknown_cartridge: Option<UnknownCartridge>,
    ledger: Ledger,
    /// The game being counted, by the scopes it was identified in.
    game: Option<(Vec<String>, Game)>,
    /// The enabled games that this console has.
    shelf: Vec<ShelfGame>,
    list_age: ListAge,
    /// Why the latest document was refused.
    config_error: Option<String>,
    uplink: Uplink,
    sync: SyncState,
    config_errors: ErrorLog,
    upload_errors: ErrorLog,
}

pub struct Keeper<S: Screen, G: Games, M: Menu> {
    state: RefCell<State>,
    store: RefCell<Store>,
    clock: Arc<dyn Clock>,
    pub games: G,
    pub screen: S,
    pub menu: M,
    transition: tokio::sync::Mutex<()>,
    subscribers: RefCell<Vec<UnboundedSender<String>>>,
    uploads: Option<mpsc::Sender<Upload>>,
    is_stopped: Cell<bool>,
    /// gamekid-pad says whether the screen is awake; without it, it counts as awake.
    screen_awake: tokio::sync::watch::Sender<bool>,
}

/// A store error is logged and the console goes on: the play counted in memory still holds.
fn logged<T>(result: Result<T, StoreError>) -> Option<T> {
    result.map_err(|error| error!("{error}")).ok()
}

/// What a keeper is made of.
pub struct Parts<S, G, M> {
    pub roster: Roster,
    pub store: Store,
    pub ledger: Ledger,
    pub clock: Arc<dyn Clock>,
    pub games: G,
    pub screen: S,
    pub menu: M,
    /// To the uploader thread; None without a service.
    pub uploads: Option<mpsc::Sender<Upload>>,
}

impl<S: Screen + 'static, G: Games + 'static, M: Menu + 'static> Keeper<S, G, M> {
    pub fn new(parts: Parts<S, G, M>) -> Rc<Self> {
        let Parts {
            roster,
            store,
            ledger,
            clock,
            games,
            screen,
            menu,
            uploads,
        } = parts;
        let now = Instant::now();
        let sync = SyncState {
            is_configured: uploads.is_some(),
            acked_seq: store.acked_seq().unwrap_or_default(),
            epoch: store.epoch().to_owned(),
            ..SyncState::default()
        };
        let is_open = roster.players().is_empty();
        let state = State {
            roster,
            slot: None,
            cartridge: None,
            unlocked_for: None,
            lock: (!is_open).then_some(Lock::BOOT),
            is_presented: false,
            is_play_shown: false,
            is_swapped: false,
            last_input: now,
            last_tick: now,
            last_flush: now,
            holds: HashMap::new(),
            warning_shown: String::new(),
            unknown_cartridge: None,
            ledger,
            game: None,
            shelf: Vec::new(),
            list_age: ListAge::Stale,
            config_error: None,
            uplink: Uplink::new(now.into_std()),
            sync,
            config_errors: ErrorLog::default(),
            upload_errors: ErrorLog::default(),
        };
        Rc::new(Self {
            state: RefCell::new(state),
            store: RefCell::new(store),
            clock,
            games,
            screen,
            menu,
            transition: tokio::sync::Mutex::new(()),
            subscribers: RefCell::new(Vec::new()),
            uploads,
            is_stopped: Cell::new(false),
            screen_awake: tokio::sync::watch::Sender::new(true),
        })
    }

    // Caps and usage

    /// The player's standing; None if they are no longer in the roster.
    fn standing(&self, id: &PlayerId, now: f64) -> Option<Standing> {
        let state = self.state.borrow();
        let player = state.roster.player(id)?;
        Some(standing(&state.roster, &state.ledger, player, now))
    }

    fn is_free(&self, id: &PlayerId, now: f64) -> bool {
        self.standing(id, now)
            .is_some_and(|standing| standing.availability == Availability::Free)
    }

    fn player(&self, id: &PlayerId) -> Option<Player> {
        self.state.borrow().roster.player(id).cloned()
    }

    fn is_in_transition(&self) -> bool {
        self.transition.try_lock().is_err()
    }

    // Locking

    fn broadcast(&self, line: &str) {
        self.subscribers
            .borrow_mut()
            .retain(|subscriber| subscriber.send(format!("{line}\n")).is_ok());
    }

    pub fn subscribe(&self, subscriber: UnboundedSender<String>) -> &'static str {
        self.subscribers.borrow_mut().push(subscriber);
        if self.state.borrow().lock.is_some() {
            "locked"
        } else {
            "unlocked"
        }
    }

    /// No player is known: play is unlimited and not recorded, as before the time limits. The
    /// console is then neither locked nor unlocked for a player.
    fn is_open(&self) -> bool {
        self.state.borrow().roster.players().is_empty()
    }

    /// The lock screen's lines for the time a player has left: in the session and in the day. None
    /// once the day is over (the scene says when they're back).
    fn left_lines(&self, player: &Player, now: f64) -> Vec<String> {
        let standing = {
            let state = self.state.borrow();
            standing(&state.roster, &state.ledger, player, now)
        };
        let (Some(session_left_s), Some(day_left_s)) =
            (standing.session_left_s, standing.day_left_s)
        else {
            return vec!["Temps illimité".to_owned()];
        };
        if day_left_s <= 0.0 {
            return Vec::new();
        }
        let session = if session_left_s > 0.0 {
            format!("encore {}", duration_text(session_left_s))
        } else {
            "terminée".to_owned()
        };
        vec![
            format!("Session{NNBSP}: {session}"),
            format!("Aujourd’hui{NNBSP}: encore {}", duration_text(day_left_s)),
        ]
    }

    /// The lock screen's text for a player (who played, or whose cartridge is in).
    fn scene(&self, player: Option<&PlayerId>, title: &str, played_s: f64) -> Scene {
        let close: Option<Action> = self.games.running().map(|_| Action::Close);
        let Some(player) = player.and_then(|id| self.player(id)) else {
            return Scene::titled(title, close.into_iter().collect());
        };
        let now = self.clock.now();
        let Some(standing) = self.standing(&player.id, now) else {
            return Scene::titled(title, close.into_iter().collect());
        };
        let can_play = standing.availability == Availability::Free
            && self.state.borrow().cartridge.as_ref() == Some(&player.id);
        let mut lines = Vec::new();
        if played_s >= 1.0 {
            lines.push(format!("A joué {}", duration_text(played_s)));
        }
        lines.extend(self.left_lines(&player, now));
        match standing.availability {
            Availability::Waiting => {
                let timezone = self.state.borrow().roster.days.timezone().clone();
                lines.push(back_at_text(standing.back_at.unwrap_or(now), &timezone));
            }
            Availability::DayOver => lines.push("Retour demain".to_owned()),
            Availability::Free if can_play => lines.push("Maintiens Start pour jouer".to_owned()),
            Availability::Free => {}
        }
        let play = can_play.then_some(Action::Play);
        Scene {
            title: title.to_owned(),
            name: player.name,
            colour: player.colour,
            lines,
            actions: play.into_iter().chain(close).collect(),
        }
    }

    fn show(&self, scene: &Scene) {
        self.state.borrow_mut().is_play_shown = scene.actions.contains(&Action::Play);
        self.screen.show_scene(scene);
    }

    pub async fn lock_console(self: &Rc<Self>, reason: LockReason) {
        let player = {
            let _guard = self.transition.lock().await;
            let now = self.clock.now();
            let Some(player) = self.state.borrow().unlocked_for.clone() else {
                return;
            };
            let played_s = self
                .standing(&player, now)
                .map_or(0.0, |standing| standing.session_s);
            {
                let mut state = self.state.borrow_mut();
                state.lock = Some(Lock {
                    reason,
                    player: Some(player.clone()),
                    played_s,
                    card: Card::Screenshot,
                    is_card_hidden: false,
                });
                state.unlocked_for = None;
                state.warning_shown.clear();
            }
            self.close_segment();
            self.broadcast("locked");
            self.screen.send(&["badge", "countdown 0"]);
            let name = self
                .player(&player)
                .map_or_else(|| player.to_string(), |player| player.name);
            info!(
                "locked ({}) after {name} played {}",
                reason.as_str(),
                duration_text(played_s)
            );
            if let Some(running) = self.games.running() {
                self.games.save(&running).await;
                self.games.set_frozen(true);
            }
            self.flush(now);
            self.state.borrow_mut().is_presented = false;
            self.present_lock().await;
            self.hurry_upload();
            player
        };
        let is_swapped = std::mem::take(&mut self.state.borrow_mut().is_swapped);
        let cartridge = self.state.borrow().cartridge.clone();
        if is_swapped && cartridge.is_some_and(|cartridge| cartridge != player) {
            // Swapped faster than a tick.
            self.greet_cartridge().await;
        }
    }

    /// Leaves the open mode (players are known now): locks as at startup, even in a game.
    async fn close_console(self: &Rc<Self>) {
        let _guard = self.transition.lock().await;
        {
            let mut state = self.state.borrow_mut();
            let is_open = state.lock.is_none() && state.unlocked_for.is_none();
            if !is_open || state.roster.players().is_empty() {
                return;
            }
            state.lock = Some(Lock::STARTUP);
            state.is_presented = false;
        }
        info!("players known: locked, play is limited and recorded");
        self.broadcast("locked");
        if let Some(running) = self.games.running() {
            self.games.save(&running).await;
            self.games.set_frozen(true);
        }
        self.present_lock().await;
    }

    /// Enters the open mode (no player is known any more): a locked console unlocks, and a
    /// player's game goes on, no longer recorded.
    async fn open_console(self: &Rc<Self>) {
        let _guard = self.transition.lock().await;
        if !self.is_open() {
            return;
        }
        self.cancel_holds();
        self.state.borrow_mut().warning_shown.clear();
        let player = self.state.borrow_mut().unlocked_for.take();
        if let Some(player) = player {
            info!("no players: {player}'s play goes on, no longer recorded");
            self.close_segment();
            self.screen.send(&["badge", "countdown 0"]);
            self.flush(self.clock.now());
            self.hurry_upload();
        }
        let lock = self.state.borrow().lock.clone();
        let Some(lock) = lock else {
            self.want_list_of(None);
            return;
        };
        let handoff = self.handoff(&lock, None);
        self.hand_off(&handoff).await;
        if !self.is_open() {
            return; // players again: still locked
        }
        info!("no players: unlocked, play is unlimited and not recorded");
        self.open_lock_screen().await;
        self.state.borrow_mut().lock = None;
        self.broadcast("unlocked");
    }

    /// Shows the current lock on screen: its card (a new screenshot, or the boot splash), the
    /// scene, the lock animation. Waits for the screen to be awake (the tick retries): nothing to
    /// shoot or see before.
    async fn present_lock(&self) {
        if !self.is_screen_awake() {
            return;
        }
        let Some(lock) = self
            .state
            .borrow()
            .lock
            .clone()
            .filter(|_| !self.state.borrow().is_presented)
        else {
            return;
        };
        let card = match (lock.card, self.games.running()) {
            (Card::BootSplash, None) => Card::BootSplash,
            _ => Card::Screenshot,
        };
        if let Some(lock) = self.state.borrow_mut().lock.as_mut() {
            lock.card = card;
        }
        let shot = if card == Card::Screenshot {
            if !self.screen.screenshot().await {
                return;
            }
            self.screen.shot_command()
        } else {
            format!("shot {SPLASH_PATH}")
        };
        self.show(&self.scene(lock.player.as_ref(), lock.reason.title(), lock.played_s));
        let is_presented = self.screen.send(&[&shot, card.lock_command()]);
        self.state.borrow_mut().is_presented = is_presented;
        if card != Card::BootSplash {
            // At boot, gamekid-splash-cover's splash covers ES-DE until it is ready.
            self.menu.set_covered(is_presented);
        }
    }

    // Which games

    /// The list of `player`; without one (the open mode), every enabled game.
    fn list_of(&self, player: Option<&PlayerId>) -> MenuList {
        let state = self.state.borrow();
        let rules = &state.roster.games;
        MenuList::new(
            state
                .shelf
                .iter()
                .filter(|game| player.is_none_or(|player| rules.sees(player, &game.key))),
        )
    }

    /// The games that every player sees.
    fn common_list(&self) -> MenuList {
        let state = self.state.borrow();
        let players = state.roster.players();
        MenuList::new(
            state
                .shelf
                .iter()
                .filter(|game| state.roster.games.is_seen_by_all(players, &game.key)),
        )
    }

    /// Looks up which enabled games this console has.
    fn restock(&self) {
        let enabled = self.state.borrow().roster.games.enabled();
        let games = self.menu.restock(enabled.as_deref());
        self.state.borrow_mut().shelf = games;
    }

    /// Has ES-DE show the list of `player` from its next start on.
    fn want_list_of(&self, player: Option<&PlayerId>) {
        self.menu.want(&self.list_of(player));
        self.state.borrow_mut().list_age = ListAge::Current;
    }

    /// Whose game is paused. After a restart, the play log tells.
    fn paused_games_player(&self, lock: &Lock, game: &Game) -> Option<PlayerId> {
        lock.player.clone().or_else(|| {
            logged(self.store.borrow().last_play())
                .flatten()
                .filter(|play| play.game.key() == game.key())
                .map(|play| play.player_id)
        })
    }

    /// What letting `next` in (`None`: the open mode) changes behind `lock`.
    fn handoff(&self, lock: &Lock, next: Option<&PlayerId>) -> Handoff {
        self.restock(); // a game can be installed since
        let list = self.list_of(next);
        let running = self.games.running();
        let is_game_closed = running.as_ref().zip(next).is_some_and(|(running, next)| {
            let game = self.games.identify(running);
            let owner = self.paused_games_player(lock, &game);
            let rules = &self.state.borrow().roster.games;
            rules.paused(&game, owner.as_ref(), next) == Paused::Closes
        });
        // ES-DE can't restart under a game: gamekid-game-run restarts it when the game ends.
        let is_menu_awaited = (running.is_none() || is_game_closed) && !self.menu.is_ready(&list);
        Handoff {
            list,
            is_game_closed,
            is_menu_awaited,
        }
    }

    /// Changes what is behind the lock screen, and waits until that is done. ES-DE can be late: its
    /// folder is right by then, so the player gets in all the same.
    async fn hand_off(&self, handoff: &Handoff) -> Closed {
        // First: gamekid-game-run looks at it when the game ends.
        self.menu.want(&handoff.list);
        self.state.borrow_mut().list_age = ListAge::Current;
        if !handoff.takes_time() {
            return Closed::Gone;
        }
        // Behind the boot splash, the lock screen covers nothing yet: the splash must stay.
        self.menu
            .set_covered(self.state.borrow().is_presented && !self.is_behind_splash());
        self.hide_card();
        if handoff.is_game_closed {
            info!("closing the paused game: it isn't for the next player");
            if self.games.close().await == Closed::Stuck {
                return Closed::Stuck;
            }
        }
        if handoff.is_menu_awaited {
            let started = Instant::now();
            match self.menu.restart(&handoff.list).await {
                Restarted::Ready => info!(
                    "ES-DE shows the list after {:.1} s",
                    started.elapsed().as_secs_f64()
                ),
                Restarted::Late => error!("ES-DE isn't ready with the new list: unlocking anyway"),
                Restarted::Superseded => error!("another list than the player's is wanted"),
            }
        }
        Closed::Gone
    }

    /// Whether the boot splash still hides the lock screen, which shrinks it into its card later.
    fn is_behind_splash(&self) -> bool {
        let state = self.state.borrow();
        let is_splash_lock = state
            .lock
            .as_ref()
            .is_some_and(|lock| lock.card == Card::BootSplash);
        is_splash_lock && state.is_presented && !self.screen.is_locked()
    }

    /// Shows `player`'s greeting, and changes what is behind the lock screen meanwhile.
    async fn welcome(&self, player: &Player, lock: &Lock, handoff: &Handoff) -> Closed {
        let now = self.clock.now();
        if self.is_behind_splash() {
            // The splash goes when ES-DE is ready: the lock screen then appears with the greeting.
            self.greet(player, now, None);
            let closed = self.hand_off(handoff).await;
            if tokio::time::timeout(BOOT_LOCK_TIMEOUT, self.screen.locked())
                .await
                .is_err()
            {
                warn!("the lock screen didn't appear after the boot splash");
            }
            tokio::time::sleep(GREETING).await;
            return closed;
        }
        let is_other_player = lock.player.as_ref() != Some(&player.id);
        let is_presented = self.state.borrow().is_presented;
        if is_presented && (is_other_player || handoff.takes_time()) {
            self.greet(player, now, handoff.takes_time().then_some(LINE_WAIT));
            // The unlock sound answers the cartridge at once, not after the greeting.
            self.screen.send(&["play unlock"]);
        }
        let greeting = if is_presented && is_other_player {
            GREETING
        } else {
            Duration::ZERO
        };
        let ((), closed) = tokio::join!(tokio::time::sleep(greeting), self.hand_off(handoff));
        closed
    }

    /// The card's screenshot no longer shows what is behind the lock screen: the card goes, the
    /// background becomes the splash screen, and the unlock fades out to the game list. A splash
    /// card fades out by itself.
    fn hide_card(&self) {
        {
            let mut state = self.state.borrow_mut();
            let Some(lock) = state.lock.as_mut() else {
                return;
            };
            if lock.is_card_hidden || lock.card != Card::Screenshot {
                return;
            }
            lock.is_card_hidden = true;
        }
        self.screen
            .send(&["card hide", &format!("backdrop {SPLASH_PATH}")]);
    }

    /// Unlocks on screen: what is behind shows again.
    async fn open_lock_screen(&self) {
        let animation = self
            .state
            .borrow()
            .lock
            .as_ref()
            .map_or(UNLOCK_ANIMATION, Lock::unlock_animation);
        self.screen.send(&["unlock"]);
        self.menu.set_covered(false);
        tokio::time::sleep(animation).await;
        self.games.set_frozen(false);
    }

    async fn retry_lock_screen(self: Rc<Self>) {
        let _guard = self.transition.lock().await;
        self.present_lock().await;
    }

    pub async fn unlock_console(self: &Rc<Self>, id: PlayerId) {
        let _guard = self.transition.lock().await;
        self.present_lock().await; // a cartridge read before the first tick
        let lock = {
            let state = self.state.borrow();
            match &state.lock {
                Some(lock) if state.unlocked_for.is_none() => lock.clone(),
                _ => return,
            }
        };
        let now = self.clock.now();
        let Some(player) = self.player(&id).filter(|_| self.is_free(&id, now)) else {
            return;
        };
        self.cancel_holds();
        let handoff = self.handoff(&lock, Some(&id));
        if self.welcome(&player, &lock, &handoff).await == Closed::Stuck {
            error!("the paused game can't be closed: {} stays out", player.name);
            self.show_lock();
            return;
        }
        if self.state.borrow().cartridge.as_ref() != Some(&id) {
            info!("{}'s cartridge is out again: still locked", player.name);
            self.show_lock();
            return;
        }
        self.open_lock_screen().await;
        {
            let mut state = self.state.borrow_mut();
            state.lock = None;
            state.unlocked_for = Some(id.clone());
            state.last_input = Instant::now();
            state.last_tick = Instant::now();
        }
        let [r, g, b] = player.colour;
        self.screen.send(&[&format!("colour {r} {g} {b}")]); // for the warnings
        self.broadcast("unlocked");
        tokio::task::spawn_local({
            let keeper = self.clone();
            async move {
                tokio::time::sleep(SCREENSAVER_DISMISS_DELAY).await;
                keeper.broadcast("wake");
            }
        });
        info!("unlocked for {} ({id})", player.name);
        self.flush(now);
        self.hurry_upload();
    }

    /// Lock screen: the previous player's panel fades out, the new player's name and the time
    /// they have left fade in, with `last_line` under it.
    fn greet(&self, player: &Player, now: f64, last_line: Option<&str>) {
        self.screen.send(&["swap"]);
        let mut lines = self.left_lines(player, now);
        lines.extend(last_line.map(ToOwned::to_owned));
        self.show(&Scene {
            title: TITLE_GREETING.to_owned(),
            name: player.name.clone(),
            colour: player.colour,
            lines,
            actions: Vec::new(),
        });
    }

    /// While locked: the scene for the player whose cartridge is in: when they can play, or that
    /// they can (holding Start).
    fn show_cartridge(&self, id: &PlayerId) {
        let Some(standing) = self.standing(id, self.clock.now()) else {
            return;
        };
        let title = match standing.availability {
            Availability::DayOver => TITLE_NO_MORE_TODAY,
            Availability::Waiting => TITLE_NOT_YET,
            Availability::Free => TITLE_GREETING,
        };
        let played_s = self
            .state
            .borrow()
            .lock
            .as_ref()
            .filter(|lock| lock.player.as_ref() == Some(id))
            .map_or(0.0, |lock| lock.played_s);
        self.show(&self.scene(Some(id), title, played_s));
    }

    /// While locked: shows again the scene, when it offers to play and the player can't, or the
    /// other way round (their wait ended, a reset).
    fn refresh_scene(&self) {
        let (cartridge, is_play_shown) = {
            let state = self.state.borrow();
            (state.cartridge.clone(), state.is_play_shown)
        };
        let can_play = cartridge
            .as_ref()
            .is_some_and(|id| self.is_free(id, self.clock.now()));
        if can_play != is_play_shown {
            self.show_lock();
        }
    }

    /// While locked: the scene for the cartridge that is in, or else for who played.
    fn show_lock(&self) {
        let (cartridge, lock) = {
            let state = self.state.borrow();
            (state.cartridge.clone(), state.lock.clone())
        };
        match (cartridge, lock) {
            (_, None) => {}
            (Some(id), Some(_)) => self.show_cartridge(&id),
            (None, Some(lock)) => {
                self.show(&self.scene(lock.player.as_ref(), lock.reason.title(), lock.played_s));
            }
        }
    }

    // Events

    /// A cartridge went in (its player) or out (None).
    pub async fn insert(self: &Rc<Self>, player: Option<PlayerId>) {
        if player == self.state.borrow().cartridge {
            return;
        }
        let name = player.as_ref().map_or_else(
            || "none".to_owned(),
            |id| self.player(id).map_or(id.to_string(), |p| p.name),
        );
        {
            let mut state = self.state.borrow_mut();
            state.is_swapped = player.is_some() && state.unlocked_for.is_some();
            state.cartridge = player;
        }
        info!("cartridge: {name}");
        self.cancel_hold(Action::Play);
        self.greet_cartridge().await;
    }

    /// The cartridge in the slot is someone else's now (a new configuration): unlike an insertion,
    /// it never unlocks, holding Start does.
    fn assign(&self, player: Option<PlayerId>) {
        if player == self.state.borrow().cartridge {
            return;
        }
        info!(
            "cartridge: {} (configuration)",
            player.as_ref().map_or("none", PlayerId::as_str)
        );
        {
            let mut state = self.state.borrow_mut();
            state.cartridge.clone_from(&player);
            state.is_swapped = false;
        }
        self.cancel_hold(Action::Play);
        if let Some(id) = player.filter(|_| self.state.borrow().lock.is_some()) {
            self.show_cartridge(&id);
        }
    }

    /// While locked: unlocks for the cartridge in the slot if its player may play, otherwise shows
    /// when they can. While unlocked, the tick locks if it isn't the player's cartridge.
    async fn greet_cartridge(self: &Rc<Self>) {
        let player = {
            let state = self.state.borrow();
            if state.unlocked_for.is_some() {
                return;
            }
            let Some(player) = state.cartridge.clone() else {
                return;
            };
            player
        };
        if self.is_free(&player, self.clock.now()) {
            self.unlock_console(player).await;
        } else {
            self.show_cartridge(&player);
        }
    }

    /// A button while locked (gamekid-pad sends them only then): A and Start are held for their
    /// action, the others do nothing.
    pub fn key(self: &Rc<Self>, name: &str, is_pressed: bool) {
        if self.state.borrow().lock.is_none() {
            return;
        }
        let Some(action) = Action::from_pad_key(name) else {
            return;
        };
        if is_pressed {
            self.start_hold(action);
        } else {
            self.cancel_hold(action);
        }
    }

    fn start_hold(self: &Rc<Self>, action: Action) {
        if self.state.borrow().holds.contains_key(&action) {
            return;
        }
        let (duration, is_possible) = match action {
            Action::Close => (HOLD_TO_CLOSE, self.games.running().is_some()),
            Action::Play => {
                let cartridge = self.state.borrow().cartridge.clone();
                let is_free = cartridge.is_some_and(|id| self.is_free(&id, self.clock.now()));
                (HOLD_TO_PLAY, is_free)
            }
        };
        if !is_possible {
            return;
        }
        self.screen.send(&[&action.hold_command(duration)]);
        let keeper = self.clone();
        let task = tokio::task::spawn_local(async move {
            tokio::time::sleep(duration).await;
            keeper.state.borrow_mut().holds.remove(&action);
            match action {
                Action::Close => keeper.close_after_hold().await,
                Action::Play => keeper.play_after_hold().await,
            }
        });
        self.state.borrow_mut().holds.insert(action, task);
    }

    fn cancel_hold(&self, action: Action) {
        let Some(task) = self.state.borrow_mut().holds.remove(&action) else {
            return;
        };
        task.abort();
        self.screen.send(&[&action.hold_command(Duration::ZERO)]);
    }

    fn cancel_holds(&self) {
        self.cancel_hold(Action::Close);
        self.cancel_hold(Action::Play);
    }

    async fn play_after_hold(self: Rc<Self>) {
        let cartridge = self.state.borrow().cartridge.clone();
        if let Some(id) = cartridge {
            self.unlock_console(id).await;
        }
    }

    async fn close_after_hold(self: Rc<Self>) {
        let _guard = self.transition.lock().await;
        if self.state.borrow().unlocked_for.is_some() {
            return;
        }
        info!("closing the game from the lock screen");
        self.screen.send(&["action"]);
        self.state.borrow_mut().is_play_shown = false; // the tick shows it again
        self.menu.set_covered(self.state.borrow().is_presented);
        if self.games.close().await == Closed::Stuck {
            error!("the game can't be closed");
            return;
        }
        self.hide_card();
    }

    fn is_screen_awake(&self) -> bool {
        *self.screen_awake.borrow()
    }

    /// gamekid-pad's "screen awake" / "screen asleep" (anything but fully awake).
    pub fn set_screen_awake(&self, is_awake: bool) {
        self.screen_awake.send_replace(is_awake);
    }

    /// gamekid-pad left: without it, the screen counts as awake.
    pub fn subscriber_left(&self) {
        self.set_screen_awake(true);
    }

    /// Asks gamekid-pad to wake the screen, and waits until it is awake (its splash faded).
    async fn wake_screen(&self) {
        info!("cartridge in: waking the screen");
        self.broadcast("wake");
        let mut awake = self.screen_awake.subscribe();
        if tokio::time::timeout(WAKE_TIMEOUT, awake.wait_for(|is_awake| *is_awake))
            .await
            .is_err()
        {
            warn!("the screen didn't wake within {}s", WAKE_TIMEOUT.as_secs());
        }
    }

    /// The reader sees a tag (uid) or none: unknown tags count as no cartridge. A tag going in
    /// wakes a sleeping screen first, and the lock screen shows before anything else happens; a
    /// tag going out doesn't wake it.
    pub async fn read_cartridge(self: &Rc<Self>, uid: Option<CartridgeUid>) {
        self.state.borrow_mut().slot.clone_from(&uid);
        if uid.is_some() && !self.is_open() && !self.is_screen_awake() {
            self.wake_screen().await;
            if self.state.borrow().slot != uid {
                return; // changed while the screen woke up: that read is handled
            }
            self.clone().retry_lock_screen().await;
        }
        let player = {
            let mut state = self.state.borrow_mut();
            let player = uid
                .as_ref()
                .and_then(|uid| state.roster.player_with_cartridge(uid))
                .map(|player| player.id.clone());
            if let Some(uid) = uid.filter(|_| player.is_none()) {
                if state.roster.players().is_empty() {
                    info!("cartridge {uid}: no players, the console is open");
                } else {
                    warn!("unknown cartridge {uid}");
                }
                state.unknown_cartridge = Some(UnknownCartridge {
                    uid,
                    seen_at: self.clock.now(),
                });
                state.uplink.hurry(Instant::now().into_std());
            }
            player
        };
        self.insert(player).await;
    }

    pub fn activity(&self) {
        self.state.borrow_mut().last_input = Instant::now();
    }

    pub fn dump(&self, path: &str) {
        self.screen.send(&[&format!("dump {path}")]);
    }

    // Configuration

    /// A document from the service: used if valid (and cached), else reported.
    pub fn apply_document(self: &Rc<Self>, json: &str) {
        let now = self.clock.now();
        let merged = read_document(json)
            .map_err(|error| error.to_string())
            .and_then(|document| {
                let rev = document.rev;
                Roster::from_document(document)
                    .map(|roster| (rev, roster))
                    .map_err(|error| error.to_string())
            });
        let (rev, roster) = match merged {
            Ok(merged) => merged,
            Err(problem) => {
                error!("configuration refused, keeping the previous one: {problem}");
                let mut state = self.state.borrow_mut();
                state.config_error = Some(problem);
                state.uplink.hurry(Instant::now().into_std());
                return;
            }
        };
        logged(self.store.borrow().set_document(rev, json, now));
        let was_fallback = {
            let mut state = self.state.borrow_mut();
            let is_new_error = state.config_error.take().is_some();
            if is_new_error {
                state.uplink.hurry(Instant::now().into_std());
            }
            state.roster.source == Source::Fallback
        };
        if was_fallback {
            info!("first configuration received (rev {rev})");
        }
        self.apply_roster(roster);
    }

    /// Uses a new roster at once: the cartridge in the slot is looked up again (a newly assigned
    /// one unlocks, a removed player's locks at the next tick), and a player whose cartridge is in
    /// and who may play again (a reset, a raised cap) is let in. The first player known closes the
    /// open mode, and the removal of the last one opens it.
    fn apply_roster(self: &Rc<Self>, roster: Roster) {
        let was_open = self.is_open();
        let is_menu_changed = self.state.borrow().roster.games != roster.games;
        let (cartridge, is_changed) =
            {
                let mut state = self.state.borrow_mut();
                state.roster = roster;
                // Without a tag in the reader, the cartridge comes from `insert NAME` (tests).
                let cartridge = match &state.slot {
                    Some(uid) => state
                        .roster
                        .player_with_cartridge(uid)
                        .map(|player| player.id.clone()),
                    None => state
                        .cartridge
                        .clone()
                        .filter(|id| state.roster.player(id).is_some()),
                };
                if state.unknown_cartridge.as_ref().is_some_and(|unknown| {
                    state.roster.player_with_cartridge(&unknown.uid).is_some()
                }) {
                    state.unknown_cartridge = None;
                }
                let is_changed = cartridge != state.cartridge;
                (cartridge, is_changed)
            };
        if is_menu_changed {
            self.restock();
            self.state.borrow_mut().list_age = ListAge::Stale;
        }
        let is_open = self.is_open();
        if is_open != was_open {
            tokio::task::spawn_local({
                let keeper = self.clone();
                async move {
                    if is_open {
                        keeper.open_console().await;
                    } else {
                        keeper.close_console().await;
                    }
                    keeper.assign(cartridge);
                }
            });
            return;
        }
        if is_changed {
            self.assign(cartridge);
        }
    }

    fn config_answered(&self) {
        let mut state = self.state.borrow_mut();
        state.config_errors.succeeded("configuration");
        state.sync.config_link_error = None;
        state.sync.last_config_at = Some(self.clock.now());
    }

    pub fn handle(self: &Rc<Self>, event: Event) {
        let now = Instant::now().into_std();
        match event {
            Event::Document(json) => {
                self.config_answered();
                self.apply_document(&json);
            }
            Event::ConfigCurrent => self.config_answered(),
            Event::ConfigFailed(error) => {
                let mut state = self.state.borrow_mut();
                state.config_errors.failed("configuration", &error);
                state.sync.config_link_error = Some(error.to_string());
            }
            Event::Uploaded { response, sent } => {
                logged(
                    self.store
                        .borrow_mut()
                        .acknowledge(response.acked_seq, &sent),
                );
                let unsent = logged(self.store.borrow().unsent_count()).unwrap_or_default();
                let mut state = self.state.borrow_mut();
                state.uplink.succeeded(now);
                state.upload_errors.succeeded("upload");
                state.sync.acked_seq = response.acked_seq;
                state.sync.unsent_segments = unsent;
                state.sync.last_upload_at = Some(self.clock.now());
                state.sync.upload_error = None;
            }
            Event::UploadFailed(error) => {
                let mut state = self.state.borrow_mut();
                state.uplink.failed(now);
                state.upload_errors.failed("upload", &error);
                state.sync.upload_error = Some(error.to_string());
            }
        }
    }

    // The clock

    pub fn tick(self: &Rc<Self>) {
        let now_mono = Instant::now();
        let elapsed_s = {
            let mut state = self.state.borrow_mut();
            let elapsed = (now_mono - state.last_tick).min(MAX_TICK);
            state.last_tick = now_mono;
            elapsed.as_secs_f64()
        };
        let now = self.clock.now();
        self.screen.keep_alive();
        let unlocked_for = self.state.borrow().unlocked_for.clone();
        match unlocked_for {
            None => {
                let (is_locked, is_presented, list_age) = {
                    let state = self.state.borrow();
                    (state.lock.is_some(), state.is_presented, state.list_age)
                };
                if !is_locked && list_age == ListAge::Stale && !self.is_in_transition() {
                    self.want_list_of(None);
                }
                if is_locked && !self.is_in_transition() {
                    if !is_presented && self.is_screen_awake() {
                        tokio::task::spawn_local(self.clone().retry_lock_screen());
                    } else if is_presented {
                        self.refresh_scene();
                    }
                }
            }
            Some(player) => {
                let running = self.games.running();
                match &running {
                    Some(running) => {
                        if self.state.borrow().list_age == ListAge::Stale {
                            self.want_list_of(Some(&player)); // for when the game ends
                        }
                        self.count_play(&player, running, elapsed_s, now);
                    }
                    None => self.close_segment(), // the game ended
                }
                self.check_unlocked(&player, now, now_mono, running.is_some());
            }
        }
        if now_mono - self.state.borrow().last_flush >= FLUSH_INTERVAL {
            self.flush(now);
        }
        self.upload_if_due();
    }

    fn count_play(self: &Rc<Self>, player: &PlayerId, running: &Running, elapsed_s: f64, now: f64) {
        let known = self
            .state
            .borrow()
            .game
            .clone()
            .filter(|(scopes, _)| *scopes == running.scopes);
        let game = if let Some((_, game)) = known {
            game
        } else {
            let game = self.games.identify(running);
            if self.is_too_late(player, running, &game) {
                self.spawn_close(&game);
                return;
            }
            info!("game: {} {:?} ({})", game.kind.as_str(), game.name, game.id);
            self.state.borrow_mut().game = Some((running.scopes.clone(), game.clone()));
            game
        };
        let recorded = {
            let store = self.store.borrow();
            let mut state = self.state.borrow_mut();
            logged(state.ledger.record(&store, player, &game, elapsed_s, now))
        };
        if recorded == Some(Recorded::Switched) {
            self.hurry_upload();
        }
    }

    /// Whether the running game started too late: a former player launched it, but Steam started it
    /// only after they were locked out, and `player` doesn't see it. A game that ES-DE launched for
    /// `player` is never too late, even if an edit just disabled it.
    fn is_too_late(&self, player: &PlayerId, running: &Running, game: &Game) -> bool {
        !running.is_launched_here() && !self.state.borrow().roster.games.sees(player, &game.key())
    }

    fn spawn_close(self: &Rc<Self>, game: &Game) {
        if self.is_in_transition() {
            return;
        }
        warn!("closing {}: it isn't for this player", game.key());
        let keeper = self.clone();
        tokio::task::spawn_local(async move {
            let _guard = keeper.transition.lock().await;
            keeper.games.close().await;
        });
    }

    /// Closes the open segment (a lock, the game's end) and forgets which game it was: the next
    /// one, even in the same scope, is identified again.
    fn close_segment(&self) {
        let closed = {
            let store = self.store.borrow();
            let mut state = self.state.borrow_mut();
            state.game = None;
            logged(state.ledger.close(&store))
        };
        if closed.flatten().is_some() {
            self.hurry_upload();
        }
    }

    fn check_unlocked(
        self: &Rc<Self>,
        player: &PlayerId,
        now: f64,
        now_mono: Instant,
        is_in_game: bool,
    ) {
        if self.is_in_transition() {
            return;
        }
        if self.state.borrow().cartridge.as_ref() != Some(player) {
            self.spawn_lock(LockReason::Removed);
            return;
        }
        let Some(standing) = self.standing(player, now) else {
            self.spawn_lock(LockReason::Removed); // gone from the roster
            return;
        };
        match standing.availability {
            Availability::Free => {}
            Availability::DayOver => return self.spawn_lock(LockReason::DayOver),
            Availability::Waiting => return self.spawn_lock(LockReason::SessionOver),
        }
        if !is_in_game {
            // The clock is stopped in the menus: no idle lock, no warning.
            self.state.borrow_mut().last_input = now_mono;
            self.show_warning(None);
            return;
        }
        let is_idle = {
            let state = self.state.borrow();
            now_mono - state.last_input >= state.roster.idle_lock
        };
        if is_idle {
            self.spawn_lock(LockReason::Idle);
            return;
        }
        self.show_warning(standing.left_s);
    }

    fn spawn_lock(self: &Rc<Self>, reason: LockReason) {
        let keeper = self.clone();
        tokio::task::spawn_local(async move { keeper.lock_console(reason).await });
    }

    fn show_warning(&self, left_s: Option<f64>) {
        let warning = match left_s {
            Some(left_s) if left_s <= COUNTDOWN_S => {
                format!("countdown {}", left_s.max(0.0).ceil())
            }
            Some(left_s) if left_s <= WARNING_S => format!("badge {}", clock_text(left_s)),
            _ => String::new(),
        };
        let shown = self.state.borrow().warning_shown.clone();
        if warning == shown {
            return;
        }
        if warning.is_empty() {
            self.screen.send(&["badge", "countdown 0"]);
        } else if warning.starts_with("countdown") && !shown.starts_with("countdown") {
            self.screen.send(&["badge", &warning]);
        } else {
            self.screen.send(&[&warning]);
        }
        self.state.borrow_mut().warning_shown = warning;
    }

    /// Writes the open segment's growth and the clock floor.
    fn flush(&self, now: f64) {
        let store = self.store.borrow();
        let mut state = self.state.borrow_mut();
        state.last_flush = Instant::now();
        logged(state.ledger.flush(&store));
        logged(state.ledger.prune(&store, now));
        logged(store.set_clock_floor(now));
    }

    // The service

    fn hurry_upload(&self) {
        self.state
            .borrow_mut()
            .uplink
            .hurry(Instant::now().into_std());
    }

    fn upload_if_due(&self) {
        let Some(uploads) = &self.uploads else { return };
        if !self.state.borrow().uplink.is_due(Instant::now().into_std()) {
            return;
        }
        let now = self.clock.now();
        let store = self.store.borrow();
        let mut state = self.state.borrow_mut();
        logged(state.ledger.flush(&store));
        let Some(outbox) = logged(store.outbox(OUTBOX_LIMIT)) else {
            return;
        };
        let config_rev = match state.roster.source {
            Source::Document { rev } => Some(rev),
            Source::Fallback => None,
        };
        let request = SegmentsRequest {
            epoch: store.epoch().to_owned(),
            segments: outbox.segments,
            unknown_cartridge: state.unknown_cartridge.clone(),
            status: Some(Status {
                playing: state.unlocked_for.clone(),
                clock: Some(now),
                config_rev,
                config_error: state.config_error.clone(),
            }),
        };
        if uploads
            .send(Upload {
                request,
                sent: outbox.versions,
            })
            .is_err()
        {
            error!("the upload thread is gone");
            return;
        }
        state.uplink.sending();
    }

    // Startup and stop

    /// At startup: a game from before a restart is kept, frozen, behind the lock.
    pub fn start(self: &Rc<Self>) {
        self.restock();
        if self.is_open() {
            info!("no players: the console is open, play is unlimited and not recorded");
            self.want_list_of(None);
            let list = self.list_of(None);
            if self.games.running().is_none() && !self.menu.is_ready(&list) {
                let keeper = self.clone();
                tokio::task::spawn_local(async move { keeper.menu.restart(&list).await });
            }
            return;
        }
        if self.menu.wanted().is_none() {
            // The first start: ES-DE gets what everyone may see until the first login.
            self.menu.want(&self.common_list());
        }
        if self.games.running().is_some() {
            self.games.set_frozen(true);
        }
    }

    /// Fail open: without this service the console is unlocked and the game runs.
    pub fn stop(&self) {
        if self.is_stopped.replace(true) {
            return;
        }
        self.games.set_frozen(false);
        self.screen.stop();
        self.menu.set_covered(false);
        self.close_segment();
        self.flush(self.clock.now());
    }

    pub fn status(&self) -> serde_json::Value {
        let now = self.clock.now();
        let state = self.state.borrow();
        let timezone = state.roster.days.timezone().clone();
        let iso = |at: f64| {
            gamekid_core::days::timestamp(at)
                .to_zoned_datetime(timezone.clone())
                .to_string()
        };
        let players: serde_json::Map<String, serde_json::Value> = state
            .roster
            .players()
            .iter()
            .map(|player| {
                let standing = standing(&state.roster, &state.ledger, player, now);
                let value = serde_json::json!({
                    "name": player.name,
                    "availability": standing.availability,
                    "left_s": standing.left_s.map(f64::round),
                    "back_at": standing.back_at.map(iso),
                    "today_s": standing.today_s.round(),
                    "session_s": standing.session_s.round(),
                    "caps": player.caps,
                });
                (player.id.to_string(), value)
            })
            .collect();
        let game = self.games.running().map(|running| {
            state
                .game
                .as_ref()
                .filter(|(scopes, _)| *scopes == running.scopes)
                .map_or_else(
                    || serde_json::json!({"kind": "unidentified"}),
                    |(_, game)| serde_json::to_value(game).unwrap_or_default(),
                )
        });
        let (source, rev) = match state.roster.source {
            Source::Document { rev } => ("document", Some(rev)),
            Source::Fallback => ("fallback", None),
        };
        let mode = match (&state.lock, &state.unlocked_for) {
            (Some(_), _) => "locked",
            (None, Some(_)) => "unlocked",
            (None, None) => "open",
        };
        serde_json::json!({
            "mode": mode,
            "unlocked_for": state.unlocked_for,
            "cartridge": state.cartridge,
            "lock": state.lock.as_ref().map(|lock| lock.reason),
            "game": game,
            "games": {
                "managed": state.roster.games != GameRules::Unmanaged,
                "on_console": state.shelf.len(),
                "is_list_stale": state.list_age == ListAge::Stale,
            },
            "unknown_cartridge": state.unknown_cartridge.as_ref().map(|unknown| &unknown.uid),
            "players": players,
            "config": {"source": source, "rev": rev, "error": state.config_error},
            "sync": state.sync,
            "clock": now,
        })
    }

    /// The player called `name` (any case), for the `insert` command.
    pub fn player_named(&self, name: &str) -> Option<PlayerId> {
        self.state
            .borrow()
            .roster
            .player_named(name)
            .map(|player| player.id.clone())
    }
}
