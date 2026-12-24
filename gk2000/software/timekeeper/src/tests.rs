//! Tests of the timekeeper with fakes of the lock screen, the games, the clock and the service.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::future::Future;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use gamekid_core::{
    Access, Audience, Caps, CartridgeUid, DayStart, Document, Game, GameAccess, GameKey, GameKind,
    Handover, Play, Player, PlayerId, SegmentsRequest, SegmentsResponse,
};

use crate::clock::Clock;
use crate::config::{AdminConfig, Fallback};
use crate::game::{Closed, Running, Saver};
use crate::keeper::{Games, Keeper, Parts, Screen, TICK, standing};
use crate::ledger::Ledger;
use crate::lockscreen::{Action, Scene};
use crate::menu::{Menu, MenuList, Restarted};
use crate::roster::{Roster, read_document};
use crate::shelf::{PLACEHOLDER_FILE, ShelfGame};
use crate::store::Store;
use crate::sync::{ConfigPoll, Event, HttpTransport, Polled, Transport, Uplink, Upload};

// --- Fakes ---------------------------------------------------------------------------------------

/// Wall clock set by the test, from `START`.
struct TestClock(AtomicU64);

/// 2026-12-19 15:00 EST.
const START: f64 = 1_797_710_400.0;

impl TestClock {
    fn new() -> Arc<Self> {
        Arc::new(Self(AtomicU64::new(START.to_bits())))
    }

    fn advance(&self, seconds: f64) {
        self.0
            .store((self.now() + seconds).to_bits(), Ordering::Relaxed);
    }
}

impl Clock for TestClock {
    fn now(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }
}

/// From ES-DE being ready to the end of the lock animation, at boot.
const BOOT_LOCK: Duration = Duration::from_millis(2000);

#[derive(Default)]
struct FakeScreen {
    lines: RefCell<Vec<String>>,
    scenes: RefCell<Vec<Scene>>,
    screenshots: Cell<u32>,
    /// The boot splash hides the lock screen until ES-DE is ready.
    is_booting: Cell<bool>,
}

impl FakeScreen {
    fn has_sent(&self, line: &str) -> bool {
        self.lines.borrow().iter().any(|sent| sent == line)
    }

    fn last_scene(&self) -> Scene {
        self.scenes.borrow().last().cloned().expect("a scene")
    }
}

impl Screen for FakeScreen {
    fn send(&self, lines: &[&str]) -> bool {
        self.lines
            .borrow_mut()
            .extend(lines.iter().map(|line| (*line).to_owned()));
        true
    }

    fn keep_alive(&self) {}

    fn show_scene(&self, scene: &Scene) {
        self.scenes.borrow_mut().push(scene.clone());
    }

    async fn screenshot(&self) -> bool {
        self.screenshots.set(self.screenshots.get() + 1);
        tokio::task::yield_now().await;
        true
    }

    fn shot_command(&self) -> String {
        "shot /run/user/1000/gamekid-lock.png".to_owned()
    }

    fn is_locked(&self) -> bool {
        !self.is_booting.get()
    }

    /// The splash goes, then shrinks into the card.
    async fn locked(&self) {
        if self.is_booting.get() {
            tokio::time::sleep(BOOT_LOCK).await;
            self.is_booting.set(false);
        }
    }

    fn stop(&self) {
        self.lines.borrow_mut().push("<stopped>".to_owned());
    }
}

#[derive(Default)]
struct FakeGames {
    /// The game running, by its scope.
    game: RefCell<Option<(String, Game)>>,
    is_frozen: Cell<bool>,
    saves: Cell<u32>,
    closes: Cell<u32>,
    /// How long the game takes to close.
    close_time: Cell<Duration>,
    /// The game doesn't go, even killed.
    is_stuck: Cell<bool>,
}

impl FakeGames {
    fn start(&self, scope: &str, id: &str) {
        let game = Game {
            kind: GameKind::Retroarch,
            id: id.into(),
            name: id.into(),
        };
        *self.game.borrow_mut() = Some((scope.to_owned(), game));
    }

    fn end(&self) {
        *self.game.borrow_mut() = None;
    }
}

impl Games for FakeGames {
    fn running(&self) -> Option<Running> {
        let game = self.game.borrow();
        let (scope, _) = game.as_ref()?;
        Some(Running {
            saver: Saver::RetroArch,
            scopes: vec![scope.clone()],
        })
    }

    fn set_frozen(&self, is_frozen: bool) {
        self.is_frozen.set(is_frozen);
    }

    async fn save(&self, _running: &Running) {
        self.saves.set(self.saves.get() + 1);
    }

    async fn close(&self) -> Closed {
        self.closes.set(self.closes.get() + 1);
        tokio::time::sleep(self.close_time.get()).await;
        if self.is_stuck.get() {
            return Closed::Stuck;
        }
        self.end();
        Closed::Gone
    }

    fn identify(&self, _running: &Running) -> Game {
        self.game.borrow().as_ref().expect("a game").1.clone()
    }
}

/// ES-DE on a console that has every game but `MISSING_GAME`, each with one file named after its id.
struct FakeMenu {
    wanted: RefCell<Option<MenuList>>,
    shown: RefCell<Option<MenuList>>,
    is_covered: Cell<bool>,
    /// For each restart, whether the lock screen covered it.
    restarts: RefCell<Vec<bool>>,
    /// ES-DE doesn't come back.
    is_broken: Cell<bool>,
}

const MISSING_GAME: &str = "missing";
const MENU_RESTART: Duration = Duration::from_millis(2500);

impl Default for FakeMenu {
    fn default() -> Self {
        Self {
            wanted: RefCell::default(),
            shown: RefCell::new(Some(MenuList::new([]))),
            is_covered: Cell::default(),
            restarts: RefCell::default(),
            is_broken: Cell::default(),
        }
    }
}

impl FakeMenu {
    fn wanted_files(&self) -> Vec<String> {
        let wanted = self.wanted.borrow();
        let files = wanted.as_ref().expect("a list").files();
        files.into_iter().map(ToOwned::to_owned).collect()
    }

    /// ES-DE starts again: after a crash, or when a game ends (gamekid-game-run).
    fn start_again(&self) {
        self.shown.replace(self.wanted.borrow().clone());
    }
}

impl Menu for FakeMenu {
    fn restock(&self, enabled: Option<&[GameKey]>) -> Vec<ShelfGame> {
        enabled
            .unwrap_or_default()
            .iter()
            .filter(|key| key.id != MISSING_GAME)
            .map(|key| ShelfGame {
                key: key.clone(),
                files: vec![key.id.clone()],
            })
            .collect()
    }

    fn wanted(&self) -> Option<MenuList> {
        self.wanted.borrow().clone()
    }

    fn want(&self, list: &MenuList) {
        self.wanted.replace(Some(list.clone()));
    }

    fn is_ready(&self, list: &MenuList) -> bool {
        self.shown.borrow().as_ref() == Some(list)
    }

    fn set_covered(&self, is_covered: bool) {
        self.is_covered.set(is_covered);
    }

    async fn restart(&self, list: &MenuList) -> Restarted {
        assert_eq!(self.wanted().as_ref(), Some(list));
        self.restarts.borrow_mut().push(self.is_covered.get());
        tokio::time::sleep(MENU_RESTART).await;
        if self.is_broken.get() {
            return Restarted::Late;
        }
        self.start_again();
        Restarted::Ready
    }
}

type TestKeeper = Keeper<FakeScreen, FakeGames, FakeMenu>;

fn uid(text: &str) -> CartridgeUid {
    CartridgeUid(text.into())
}

fn id(text: &str) -> PlayerId {
    PlayerId(text.into())
}

const KID_CARTRIDGE: &str = "0a0a0a0a";
const OTHER_KID_CARTRIDGE: &str = "0b0b0b0b";
const GROWN_CARTRIDGE: &str = "0c0c0c0c";
const NEW_CARTRIDGE: &str = "0e0e0e0e";
/// Start held long enough to play (`HOLD_TO_PLAY`).
const HOLD_S: f64 = 1.6;

fn fallback() -> Fallback {
    Fallback {
        day_start: DayStart::new(4, 0).unwrap(),
        idle_lock_min: 10,
        timezone: "America/New_York".into(),
    }
}

/// Kid and Other: 5 min sessions, 15 min a day, 20 min wait; Grown: unlimited.
fn document(rev: u64) -> Document {
    let caps = Some(Caps {
        session_min: 5,
        daily_min: 15,
        wait_min: 20,
    });
    let player = |id_text: &str, name: &str, caps: Option<Caps>, cartridge: &str| Player {
        id: id(id_text),
        name: name.into(),
        colour: [150, 92, 200],
        caps,
        cartridges: vec![uid(cartridge)],
        ..Player::default()
    };
    Document {
        rev,
        day_start: DayStart::new(4, 0).unwrap(),
        idle_lock_min: 10,
        timezone: "America/New_York".into(),
        players: vec![
            player("p_kid", "Kid", caps, KID_CARTRIDGE),
            player("p_other", "Other", caps, OTHER_KID_CARTRIDGE),
            player("p_grown", "Grown", None, GROWN_CARTRIDGE),
        ],
        ..Document::default()
    }
}

/// How the fake service answers the keeper's uploads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Service {
    /// The test answers.
    Manual,
    /// Every upload is acknowledged at the next tick; the segments are kept in `received`.
    Acking,
}

struct Setup {
    keeper: Rc<TestKeeper>,
    clock: Arc<TestClock>,
    uploads: mpsc::Receiver<Upload>,
    service: Service,
    /// The latest version of each segment received, by seq.
    received: RefCell<std::collections::BTreeMap<u64, Play>>,
    last_request: RefCell<Option<SegmentsRequest>>,
}

/// A keeper with `document` (None: players.toml alone) and a link to a fake service.
fn setup(document: Option<&Document>) -> Setup {
    setup_with(document, &[])
}

/// As `setup`, with `plays` in the console's play log.
fn setup_with(document: Option<&Document>, plays: &[Play]) -> Setup {
    let clock = TestClock::new();
    let store = Store::open_in_memory().unwrap();
    for play in plays {
        store.insert(play).unwrap();
    }
    let roster = match document {
        Some(document) => Roster::from_document(document.clone()).unwrap(),
        None => Roster::fallback(&fallback()).unwrap(),
    };
    let ledger = Ledger::load(&store, clock.now()).unwrap();
    let (sender, uploads) = mpsc::channel();
    let keeper = Keeper::new(Parts {
        roster,
        store,
        ledger,
        clock: clock.clone(),
        games: FakeGames::default(),
        screen: FakeScreen::default(),
        menu: FakeMenu::default(),
        uploads: Some(sender),
    });
    Setup {
        keeper,
        clock,
        uploads,
        service: Service::Acking,
        received: RefCell::default(),
        last_request: RefCell::default(),
    }
}

/// Runs `test` on a single-threaded runtime whose clock only moves when told (or when idle).
fn run_local<F: Future>(test: F) -> F::Output {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();
    tokio::task::LocalSet::new().block_on(&runtime, test)
}

impl Setup {
    /// Ticks for `seconds`, both clocks moving together.
    #[expect(clippy::cast_sign_loss, reason = "tests play forward")]
    async fn play(&self, seconds: f64) {
        let ticks = (seconds / TICK.as_secs_f64()).round() as u32;
        for _ in 0..ticks {
            tokio::time::advance(TICK).await;
            self.clock.advance(TICK.as_secs_f64());
            self.keeper.tick();
            tokio::task::yield_now().await;
            if self.service == Service::Acking {
                self.acknowledge();
            }
        }
    }

    fn acknowledge(&self) {
        for upload in self.uploads.try_iter() {
            *self.last_request.borrow_mut() = Some(upload.request.clone());
            let mut received = self.received.borrow_mut();
            for segment in upload.request.segments {
                received.insert(segment.seq, segment.play);
            }
            let acked_seq = received.keys().last().copied().unwrap_or_default();
            self.keeper.handle(Event::Uploaded {
                response: SegmentsResponse {
                    acked_seq,
                    ..Default::default()
                },
                sent: upload.sent,
            });
        }
    }

    /// Lets the spawned transitions (greetings, animations) finish.
    async fn settle(&self) {
        tokio::time::sleep(Duration::from_secs(5)).await;
    }

    fn status(&self) -> serde_json::Value {
        self.keeper.status()
    }

    fn unlocked_for(&self) -> serde_json::Value {
        self.status()["unlocked_for"].clone()
    }

    /// A cartridge goes in; then a tick, as the ticks go on during the unlock.
    async fn insert(&self, cartridge: &str) {
        self.keeper.read_cartridge(Some(uid(cartridge))).await;
        self.settle().await;
        self.keeper.tick();
    }

    /// Holds Start for `seconds` (the hold to play), then lets the unlock finish.
    async fn hold_start(&self, seconds: f64) {
        self.keeper.key("start", true);
        tokio::time::sleep(Duration::from_secs_f64(seconds)).await;
        self.keeper.key("start", false);
        self.settle().await;
    }

    /// Locked, with the cartridge's player free: the scene says to hold Start.
    fn assert_offers_to_play(&self) {
        assert_eq!(self.unlocked_for(), serde_json::Value::Null);
        let scene = self.keeper.screen.last_scene();
        assert!(scene.actions.contains(&Action::Play), "{scene:?}");
        assert_eq!(scene.lines.last().unwrap(), "Maintiens Start pour jouer");
    }

    /// The last upload that the keeper handed to the uploader.
    fn last_upload(&self) -> Option<Upload> {
        self.uploads.try_iter().last()
    }
}

// --- Keeper: locking and identity ----------------------------------------------------------------

#[test]
fn the_boot_splash_unlock_waits_for_its_fade() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.play(0.25).await;
        setup.settle().await;
        let (subscriber, mut received) = tokio::sync::mpsc::unbounded_channel();
        setup.keeper.subscribe(subscriber);
        let keeper = setup.keeper.clone();
        let read = tokio::task::spawn_local(async move {
            keeper.read_cartridge(Some(uid(KID_CARTRIDGE))).await;
        });
        // The greeting (1.6 s), then the card grows back (0.5 s) and the splash fades out (0.5 s).
        tokio::time::sleep(Duration::from_millis(2500)).await;
        assert!(setup.keeper.screen.has_sent("unlock"));
        assert!(received.try_recv().is_err(), "still fading");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(received.try_recv().unwrap(), "unlocked\n");
        read.await.unwrap();
    });
}

#[test]
fn a_cartridge_that_is_in_at_boot_unlocks_after_the_lock_screen_appeared() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.screen.is_booting.set(true);
        let keeper = setup.keeper.clone();
        let read = tokio::task::spawn_local(async move {
            keeper.read_cartridge(Some(uid(KID_CARTRIDGE))).await;
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        // Even before the first tick. The boot splash covers ES-DE's start, not the lock screen.
        assert!(setup.keeper.screen.has_sent("lock splash"));
        assert!(!setup.keeper.menu.is_covered.get());
        let greeting = setup.keeper.screen.last_scene();
        assert_eq!(greeting.name, "Kid");
        assert!(!greeting.lines.contains(&"Un petit instant…".to_owned()));
        // ES-DE starts, the splash shrinks into the card, and the greeting stays for 1.6 s.
        tokio::time::sleep(MENU_RESTART + BOOT_LOCK + Duration::from_millis(1400)).await;
        assert!(!setup.keeper.screen.has_sent("unlock"));
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert!(setup.keeper.screen.has_sent("unlock"));
        read.await.unwrap();
        assert_eq!(setup.unlocked_for(), "p_kid");
        // The boot sound, then the sound of the unlock itself.
        assert!(!setup.keeper.screen.has_sent("play unlock"));
    });
}

#[test]
fn a_new_players_cartridge_plays_the_unlock_sound_during_the_greeting() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.play(0.25).await;
        setup.settle().await;
        let keeper = setup.keeper.clone();
        let read = tokio::task::spawn_local(async move {
            keeper.read_cartridge(Some(uid(KID_CARTRIDGE))).await;
        });
        // The greeting lasts 1.6 s: the sound comes at its start, the unlock at its end.
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(setup.keeper.screen.has_sent("play unlock"));
        assert!(!setup.keeper.screen.has_sent("unlock"));
        read.await.unwrap();
        assert!(setup.keeper.screen.has_sent("unlock"));
    });
}

#[test]
fn a_game_resumed_at_boot_is_the_startup_lock_card() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(0.25).await;
        setup.settle().await;
        assert!(
            setup
                .keeper
                .screen
                .has_sent("shot /run/user/1000/gamekid-lock.png")
        );
        assert_eq!(lines_sent(&setup, "lock"), 1);
        assert!(!setup.keeper.screen.has_sent("lock splash"));
    });
}

#[test]
fn presents_the_startup_lock_then_unlocks_for_a_cartridge() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.play(0.25).await;
        setup.settle().await;
        // At boot, the splash shrinks into the card (no game runs: no screenshot).
        assert!(
            setup
                .keeper
                .screen
                .has_sent("shot /usr/share/plymouth/themes/gamekid/splash.png")
        );
        assert!(setup.keeper.screen.has_sent("lock splash"));
        assert_eq!(
            setup.keeper.screen.last_scene().title,
            "Insère ta cartouche"
        );
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
        // The greeting: the new player's name and time left.
        let scenes = setup.keeper.screen.scenes.borrow().clone();
        let greeting = scenes
            .iter()
            .find(|scene| scene.title == "À toi de jouer\u{202f}!")
            .unwrap();
        assert_eq!(greeting.name, "Kid");
        assert_eq!(
            greeting.lines,
            [
                "Session\u{202f}: encore 5\u{202f}min",
                "Aujourd’hui\u{202f}: encore 15\u{202f}min"
            ]
        );
        assert!(setup.keeper.screen.has_sent("swap") && setup.keeper.screen.has_sent("unlock"));
    });
}

#[test]
fn counts_play_only_in_a_game_and_locks_at_the_session_cap() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(KID_CARTRIDGE).await;
        setup.play(60.0).await; // in the menus
        assert_eq!(setup.status()["players"]["p_kid"]["today_s"], 0.0);
        setup.keeper.games.start("gamekid-game.scope", "snes/a.sfc");
        setup.play(240.0).await;
        assert_eq!(setup.status()["players"]["p_kid"]["today_s"], 240.0);
        assert!(setup.keeper.screen.has_sent("badge 1:00"));
        setup.play(61.0).await;
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["unlocked_for"], serde_json::Value::Null);
        assert_eq!(status["lock"], "session_over");
        assert_eq!(status["players"]["p_kid"]["availability"], "waiting");
        assert!(setup.keeper.games.is_frozen.get());
        assert_eq!(setup.keeper.games.saves.get(), 1);
        let scene = setup.keeper.screen.last_scene();
        assert_eq!(scene.title, "C’est l’heure de la pause\u{202f}!");
        // Unlocked at 15:00, 1 min in the menus, 5 min of play: 15:06; back 20 min later.
        assert_eq!(
            scene.lines,
            [
                "A joué 5\u{202f}min",
                "Session\u{202f}: terminée",
                "Aujourd’hui\u{202f}: encore 10\u{202f}min",
                "Retour à 15\u{202f}h\u{202f}26"
            ]
        );
        assert_eq!(scene.actions, [Action::Close]);
    });
}

#[test]
fn segments_follow_unlock_games_and_lock() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(GROWN_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(10.0).await;
        setup.keeper.games.end(); // game end: closed
        setup.play(5.0).await;
        setup.keeper.games.start("app-steam-app42-1.scope", "b");
        setup.play(10.0).await;
        setup.keeper.games.end();
        setup.play(1.0).await;
        setup.keeper.games.start("app-steam-app42-1.scope", "c"); // the same scope name
        setup.play(10.0).await;
        setup.keeper.read_cartridge(None).await; // lock: closed
        setup.play(0.25).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "removed");
        setup.play(30.0).await; // locked: nothing counts
        let received = setup.received.borrow();
        assert_eq!(received.keys().copied().collect::<Vec<_>>(), [1, 2, 3]);
        let (first, second) = (&received[&1], &received[&2]);
        assert!(
            received
                .values()
                .all(|play| play.player_id == id("p_grown") && !play.is_open)
        );
        assert_eq!(
            (
                first.game.id.as_str(),
                second.game.id.as_str(),
                received[&3].game.id.as_str()
            ),
            ("a", "b", "c")
        );
        assert!((first.played_s - 10.0).abs() < 0.3, "{first:?}");
        assert!((second.played_s - 10.0).abs() < 0.3, "{second:?}");
        assert!(second.start - first.end >= 5.0);
    });
}

#[test]
fn edits_while_playing_keep_the_player() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(60.0).await;
        let mut edited = document(2);
        edited.players[0].name = "Kiddo".into();
        edited.players[0].colour = [1, 2, 3];
        edited.players[0].caps = Some(Caps {
            session_min: 30,
            daily_min: 60,
            wait_min: 10,
        });
        setup
            .keeper
            .apply_document(&serde_json::to_string(&edited).unwrap());
        setup.play(10.0).await;
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["unlocked_for"], "p_kid");
        assert_eq!(status["players"]["p_kid"]["name"], "Kiddo");
        assert_eq!(status["config"]["rev"], 2);
        assert_eq!(status["players"]["p_kid"]["today_s"], 70.0);
        // Still one segment.
        assert_eq!(
            setup.received.borrow().keys().copied().collect::<Vec<_>>(),
            [1]
        );
    });
}

#[test]
fn a_removed_player_is_locked_at_once() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(5.0).await;
        let mut removed = document(2);
        removed.players.remove(0);
        setup
            .keeper
            .apply_document(&serde_json::to_string(&removed).unwrap());
        setup.play(0.5).await;
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["unlocked_for"], serde_json::Value::Null);
        assert_eq!(status["lock"], "removed");
        assert_eq!(status["cartridge"], serde_json::Value::Null);
    });
}

#[test]
fn a_newly_assigned_cartridge_unlocks_with_start_held() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(NEW_CARTRIDGE).await;
        assert_eq!(setup.status()["unknown_cartridge"], NEW_CARTRIDGE);
        setup.play(0.25).await;
        let request = setup.last_request.borrow().clone().unwrap();
        assert_eq!(request.unknown_cartridge.unwrap().uid, uid(NEW_CARTRIDGE));
        let mut assigned = document(2);
        assigned.players[1].cartridges.push(uid(NEW_CARTRIDGE));
        setup
            .keeper
            .apply_document(&serde_json::to_string(&assigned).unwrap());
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["unlocked_for"], serde_json::Value::Null);
        assert_eq!(status["unknown_cartridge"], serde_json::Value::Null);
        setup.assert_offers_to_play();
        setup.hold_start(HOLD_S).await;
        assert_eq!(setup.unlocked_for(), "p_other");
    });
}

#[test]
fn the_end_of_the_wait_needs_start_held() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(301.0).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "session_over");
        assert!(
            !setup
                .keeper
                .screen
                .last_scene()
                .actions
                .contains(&Action::Play)
        );
        setup.hold_start(HOLD_S).await; // still waiting: nothing
        assert!(!setup.keeper.screen.has_sent("hold 1500 PLAY"));
        setup.clock.advance(20.0 * 60.0);
        setup.play(1.0).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "session_over");
        assert_eq!(setup.status()["players"]["p_kid"]["availability"], "free");
        setup.assert_offers_to_play();
        setup.hold_start(HOLD_S).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
    });
}

#[test]
fn a_new_day_needs_start_held() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        for _ in 0..3 {
            setup.play(301.0).await;
            setup.settle().await;
            setup.clock.advance(20.0 * 60.0);
            setup.hold_start(HOLD_S).await;
        }
        assert_eq!(setup.status()["lock"], "day_over");
        assert_eq!(
            setup.status()["players"]["p_kid"]["availability"],
            "day_over"
        );
        // 04:00 the next day.
        setup.clock.advance(12.0 * 3600.0);
        setup.play(1.0).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "day_over");
        setup.assert_offers_to_play();
        setup.hold_start(HOLD_S).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
    });
}

#[test]
fn a_reset_lets_a_waiting_player_in_with_start_held() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(301.0).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "session_over");
        let mut reset = document(2);
        reset.players[0].reset_at = Some(setup.clock.now());
        setup
            .keeper
            .apply_document(&serde_json::to_string(&reset).unwrap());
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "session_over");
        setup.play(0.25).await;
        setup.assert_offers_to_play();
        // A short press, the other buttons: nothing.
        setup.hold_start(1.0).await;
        assert!(setup.keeper.screen.has_sent("hold 0 PLAY"));
        setup.keeper.key("other", true);
        setup.keeper.key("b", true);
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "session_over");
        setup.hold_start(HOLD_S).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
    });
}

#[test]
fn an_invalid_document_keeps_the_previous_one() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        let mut invalid = document(2);
        invalid.players[0].caps.as_mut().unwrap().session_min = 0; // caps are at least 1
        setup
            .keeper
            .apply_document(&serde_json::to_string(&invalid).unwrap());
        let status = setup.status();
        assert_eq!(status["config"]["rev"], 1);
        assert_eq!(
            status["config"]["error"],
            "invalid document: session_min of player p_kid is 0, not within 1..=1440"
        );
        setup.play(0.25).await;
        let status = setup.last_request.borrow().clone().unwrap().status.unwrap();
        assert_eq!(
            (status.config_rev, status.config_error.is_some()),
            (Some(1), true)
        );
        setup
            .keeper
            .apply_document(&serde_json::to_string(&document(3)).unwrap());
        assert_eq!(setup.status()["config"]["error"], serde_json::Value::Null);
    });
}

/// A valid document without players.
fn empty_document(rev: u64) -> String {
    let mut document = document(rev);
    document.players.clear();
    serde_json::to_string(&document).unwrap()
}

fn lines_sent(setup: &Setup, line: &str) -> usize {
    let lines = setup.keeper.screen.lines.borrow();
    lines.iter().filter(|sent| *sent == line).count()
}

#[test]
fn without_players_play_is_open() {
    run_local(async {
        let setup = setup(None);
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.keeper.start();
        let (subscriber, mut broadcasts) = tokio::sync::mpsc::unbounded_channel();
        assert_eq!(setup.keeper.subscribe(subscriber), "unlocked");
        setup.keeper.set_screen_awake(false);
        setup.insert(GROWN_CARTRIDGE).await;
        setup.play(120.0).await;
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["mode"], "open");
        assert_eq!(status["config"]["source"], "fallback");
        assert_eq!(status["unknown_cartridge"], GROWN_CARTRIDGE);
        assert_eq!(status["unlocked_for"], serde_json::Value::Null);
        assert!(!setup.keeper.games.is_frozen.get());
        assert_eq!(lines_sent(&setup, "lock"), 0);
        assert!(broadcasts.try_recv().is_err(), "no wake, no lock");
        assert!(setup.received.borrow().is_empty());
        // A document without players: still open.
        setup.keeper.apply_document(&empty_document(1));
        setup.play(1.0).await;
        setup.settle().await;
        assert_eq!(setup.status()["mode"], "open");
        assert_eq!(setup.status()["config"]["rev"], 1);
        assert_eq!(lines_sent(&setup, "lock"), 0);
    });
}

#[test]
fn a_first_player_locks_the_open_console_mid_game() {
    run_local(async {
        let setup = setup(None);
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.keeper.start();
        let (subscriber, mut broadcasts) = tokio::sync::mpsc::unbounded_channel();
        setup.keeper.subscribe(subscriber);
        setup.play(60.0).await;
        setup
            .keeper
            .apply_document(&serde_json::to_string(&document(1)).unwrap());
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["mode"], "locked");
        assert_eq!(status["lock"], "startup");
        assert_eq!(broadcasts.try_recv().unwrap(), "locked\n");
        assert!(setup.keeper.games.is_frozen.get());
        assert_eq!(setup.keeper.games.saves.get(), 1);
        assert_eq!(lines_sent(&setup, "lock"), 1);
        assert_eq!(
            setup.keeper.screen.last_scene().title,
            "Insère ta cartouche"
        );
        // Then as usual: a cartridge unlocks, and play is recorded.
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
        assert!(!setup.keeper.games.is_frozen.get());
        setup.play(30.0).await;
        let received = setup.received.borrow();
        assert_eq!(received.len(), 1);
        assert_eq!(received[&1].player_id, id("p_kid"));
    });
}

#[test]
fn removing_the_last_player_while_locked_unlocks() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.keeper.start();
        let (subscriber, mut broadcasts) = tokio::sync::mpsc::unbounded_channel();
        assert_eq!(setup.keeper.subscribe(subscriber), "locked");
        setup.play(1.0).await;
        setup.settle().await;
        assert!(setup.keeper.games.is_frozen.get());
        setup.keeper.apply_document(&empty_document(2));
        setup.settle().await;
        assert_eq!(setup.status()["mode"], "open");
        assert!(!setup.keeper.games.is_frozen.get());
        assert!(setup.keeper.screen.has_sent("unlock"));
        assert_eq!(broadcasts.try_recv().unwrap(), "unlocked\n");
        setup.play(60.0).await;
        assert_eq!(setup.status()["mode"], "open");
        assert!(setup.received.borrow().is_empty());
    });
}

#[test]
fn removing_the_last_player_while_unlocked_lets_play_go_on() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        let (subscriber, mut broadcasts) = tokio::sync::mpsc::unbounded_channel();
        setup.keeper.subscribe(subscriber);
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(60.0).await;
        while broadcasts.try_recv().is_ok() {}
        let locks = lines_sent(&setup, "lock");
        setup.keeper.apply_document(&empty_document(2));
        setup.settle().await;
        setup.play(120.0).await; // past the kid's 5 min session if it still counted
        setup.settle().await;
        let status = setup.status();
        assert_eq!(status["mode"], "open");
        assert_eq!(status["unlocked_for"], serde_json::Value::Null);
        assert!(!setup.keeper.games.is_frozen.get());
        assert_eq!(setup.keeper.games.saves.get(), 0);
        assert_eq!(lines_sent(&setup, "lock"), locks);
        assert!(broadcasts.try_recv().is_err(), "the pad stays unlocked");
        // The kid's segment is closed with the play before the removal, and nothing new is recorded.
        let received = setup.received.borrow();
        assert_eq!(received.len(), 1);
        let play = &received[&1];
        assert!(!play.is_open, "{play:?}");
        assert!((55.0..=61.0).contains(&play.played_s), "{play:?}");
    });
}

#[test]
fn unlimited_play_is_recorded_and_uploaded() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(GROWN_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(120.0).await;
        let status = setup.status();
        assert_eq!(status["players"]["p_grown"]["today_s"], 120.0);
        assert_eq!(
            status["players"]["p_grown"]["left_s"],
            serde_json::Value::Null
        );
        let received = setup.received.borrow();
        let play = &received[&1];
        assert_eq!(play.player_id, id("p_grown"));
        assert!(play.is_open && play.played_s >= 90.0, "{play:?}");
    });
}

#[test]
fn idle_locks_only_in_a_game() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(GROWN_CARTRIDGE).await;
        setup.play(11.0 * 60.0).await; // menus: no idle lock
        assert_eq!(setup.unlocked_for(), "p_grown");
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(9.0 * 60.0).await;
        setup.keeper.activity();
        setup.play(9.0 * 60.0).await;
        assert_eq!(setup.unlocked_for(), "p_grown");
        setup.play(61.0).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "idle");
        let scene = setup.keeper.screen.last_scene();
        assert_eq!(scene.title, "Tu es toujours là\u{202f}?");
        assert_eq!(
            scene.lines,
            [
                "A joué 19\u{202f}min",
                "Temps illimité",
                "Maintiens Start pour jouer"
            ]
        );
        assert_eq!(scene.actions, [Action::Play, Action::Close]);
        setup.hold_start(HOLD_S).await;
        assert_eq!(setup.unlocked_for(), "p_grown");
    });
}

#[test]
fn a_cartridge_wakes_a_sleeping_screen_first() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        let (subscriber, mut received) = tokio::sync::mpsc::unbounded_channel();
        assert_eq!(setup.keeper.subscribe(subscriber), "locked");
        setup.keeper.set_screen_awake(false);
        setup.play(1.0).await; // asleep: the lock screen waits
        assert!(!setup.keeper.screen.has_sent("lock splash"));
        let keeper = setup.keeper.clone();
        let read = tokio::task::spawn_local(async move {
            keeper.read_cartridge(Some(uid(KID_CARTRIDGE))).await;
        });
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert_eq!(received.try_recv().unwrap(), "wake\n");
        assert_eq!(setup.unlocked_for(), serde_json::Value::Null);
        setup.keeper.set_screen_awake(true);
        read.await.unwrap();
        setup.settle().await;
        assert!(setup.keeper.screen.has_sent("lock splash"));
        assert_eq!(setup.unlocked_for(), "p_kid");
        assert_eq!(received.try_recv().unwrap(), "unlocked\n");
        assert_eq!(received.try_recv().unwrap(), "wake\n"); // ends ES-DE's screensaver
        // A removal doesn't wake; the pad leaving makes the screen count as awake.
        setup.keeper.set_screen_awake(false);
        setup.keeper.read_cartridge(None).await;
        assert!(received.try_recv().is_err());
        setup.keeper.subscriber_left();
        setup.play(0.25).await;
        setup.settle().await;
        assert_eq!(setup.status()["lock"], "removed");
        assert_eq!(
            setup
                .keeper
                .screen
                .lines
                .borrow()
                .iter()
                .filter(|line| line.starts_with("lock"))
                .count(),
            2
        );
    });
}

#[test]
fn holding_a_closes_the_frozen_game() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.insert(GROWN_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(1.0).await;
        setup.keeper.read_cartridge(None).await;
        setup.play(0.25).await;
        setup.settle().await;
        setup.keeper.key("a", true);
        setup.settle().await;
        assert!(setup.keeper.games.running().is_none());
        assert!(setup.keeper.screen.has_sent("hold 1500 A"));
        assert!(setup.keeper.screen.has_sent("card hide"));
        assert!(
            setup
                .keeper
                .screen
                .has_sent("backdrop /usr/share/plymouth/themes/gamekid/splash.png")
        );
    });
}

#[test]
fn stopping_fails_open() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.keeper.start();
        assert!(setup.keeper.games.is_frozen.get());
        setup.keeper.stop();
        assert!(!setup.keeper.games.is_frozen.get());
        assert!(setup.keeper.screen.has_sent("<stopped>"));
    });
}

// --- Keeper: game access -------------------------------------------------------------------------

const GAME_SCOPE: &str = "gamekid-game.scope";

fn record(id: &str, audience: Audience, handover: Handover) -> GameAccess {
    GameAccess {
        key: GameKey {
            kind: GameKind::Retroarch,
            id: id.into(),
        },
        access: Access { audience, handover },
    }
}

fn only(players: &[&str]) -> Audience {
    Audience::Only(players.iter().map(|player| id(player)).collect())
}

/// Two games for everyone (one closes for the next player), one for Kid alone, one for Kid and
/// Grown, and one that the console doesn't have.
fn games_document(rev: u64) -> Document {
    Document {
        games: Some(vec![
            record("shared", Audience::Everyone, Handover::Continue),
            record("shared, closes", Audience::Everyone, Handover::Close),
            record("kid", only(&["p_kid"]), Handover::Close),
            record("not other", only(&["p_kid", "p_grown"]), Handover::Continue),
            record(MISSING_GAME, Audience::Everyone, Handover::Continue),
        ]),
        ..document(rev)
    }
}

/// Every game for everyone.
fn shared_games_document(rev: u64) -> Document {
    Document {
        games: Some(vec![
            record("a", Audience::Everyone, Handover::Continue),
            record("b", Audience::Everyone, Handover::Close),
        ]),
        ..document(rev)
    }
}

impl Setup {
    fn apply(&self, document: &Document) {
        self.keeper
            .apply_document(&serde_json::to_string(document).unwrap());
    }

    /// The cartridge comes out: locked.
    async fn remove(&self) {
        self.keeper.read_cartridge(None).await;
        self.play(0.25).await;
        self.settle().await;
        assert_eq!(self.unlocked_for(), serde_json::Value::Null);
    }

    /// `cartridge` plays `game` for some seconds, then comes out: the game is paused.
    async fn pause_game(&self, cartridge: &str, game: &str) {
        self.insert(cartridge).await;
        self.keeper.games.start(GAME_SCOPE, game);
        self.play(5.0).await;
        self.remove().await;
        assert!(self.keeper.games.is_frozen.get());
    }

    fn restart_count(&self) -> usize {
        self.keeper.menu.restarts.borrow().len()
    }

    /// The commands sent since `from`, an index into them.
    fn lines_from(&self, from: usize) -> Vec<String> {
        self.keeper.screen.lines.borrow()[from..].to_vec()
    }

    fn line_count(&self) -> usize {
        self.keeper.screen.lines.borrow().len()
    }
}

/// A login after a game paused by Kid.
struct Login {
    game: &'static str,
    cartridge: &'static str,
    player: &'static str,
    goes_on: bool,
}

#[test]
fn a_login_continues_or_closes_the_paused_game() {
    let login = |game, cartridge, player, goes_on| Login {
        game,
        cartridge,
        player,
        goes_on,
    };
    for login in [
        login("shared", KID_CARTRIDGE, "p_kid", true),
        login("shared", OTHER_KID_CARTRIDGE, "p_other", true),
        login("shared, closes", KID_CARTRIDGE, "p_kid", true),
        login("shared, closes", OTHER_KID_CARTRIDGE, "p_other", false),
        login("kid", KID_CARTRIDGE, "p_kid", true),
        login("kid", OTHER_KID_CARTRIDGE, "p_other", false),
        login("not other", GROWN_CARTRIDGE, "p_grown", true),
        login("not other", OTHER_KID_CARTRIDGE, "p_other", false),
    ] {
        run_local(async {
            let setup = setup(Some(&games_document(1)));
            setup.keeper.start();
            setup.pause_game(KID_CARTRIDGE, login.game).await;
            setup.insert(login.cartridge).await;
            let case = format!("{} for {}", login.game, login.player);
            assert_eq!(setup.unlocked_for(), login.player, "{case}");
            assert_eq!(
                setup.keeper.games.running().is_some(),
                login.goes_on,
                "{case}"
            );
            assert_eq!(
                setup.keeper.games.closes.get(),
                u32::from(!login.goes_on),
                "{case}"
            );
            assert!(!setup.keeper.games.is_frozen.get(), "{case}");
        });
    }
}

#[test]
fn a_login_changes_the_menu_behind_the_lock_screen() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.play(0.25).await;
        setup.settle().await;
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(
            setup.keeper.menu.wanted_files(),
            ["kid", "not other", "shared", "shared, closes"]
        );
        setup.remove().await;
        let from = setup.line_count();
        let keeper = setup.keeper.clone();
        let login = tokio::task::spawn_local(async move {
            keeper.read_cartridge(Some(uid(OTHER_KID_CARTRIDGE))).await;
        });
        // The greeting is over, ES-DE isn't ready.
        tokio::time::sleep(Duration::from_millis(2400)).await;
        assert!(!setup.lines_from(from).contains(&"unlock".to_owned()));
        let greeting = setup.keeper.screen.last_scene();
        assert_eq!(greeting.name, "Other");
        assert_eq!(greeting.lines.last().unwrap(), "Un petit instant…");
        login.await.unwrap();
        assert_eq!(setup.unlocked_for(), "p_other");
        assert_eq!(
            setup.keeper.menu.wanted_files(),
            ["shared", "shared, closes"]
        );
        assert!(!setup.keeper.menu.is_covered.get());
        // Both restarts were behind the lock screen, so without the splash.
        assert_eq!(*setup.keeper.menu.restarts.borrow(), [true, true]);
    });
}

#[test]
fn the_first_start_shows_what_everyone_sees() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        let wanted = setup.keeper.menu.wanted_files();
        assert_eq!(wanted, ["shared", "shared, closes"]);
        setup.insert(KID_CARTRIDGE).await;
        setup.remove().await;
        // Later starts keep the last list: its player can come back.
        let list = setup.keeper.menu.wanted();
        setup.keeper.start();
        assert_eq!(setup.keeper.menu.wanted(), list);
    });
}

#[test]
fn the_same_list_keeps_es_de() {
    run_local(async {
        let setup = setup(Some(&shared_games_document(1)));
        setup.keeper.start();
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.restart_count(), 1); // it showed another list at first
        for cartridge in [OTHER_KID_CARTRIDGE, GROWN_CARTRIDGE, KID_CARTRIDGE] {
            setup.remove().await;
            setup.insert(cartridge).await;
        }
        assert_eq!(setup.unlocked_for(), "p_kid");
        assert_eq!(setup.restart_count(), 1);
        // A game that closes for the next player: the menu is the same.
        setup.keeper.games.start(GAME_SCOPE, "b");
        setup.play(1.0).await;
        setup.remove().await;
        setup.insert(OTHER_KID_CARTRIDGE).await;
        assert!(setup.keeper.games.running().is_none());
        assert_eq!(setup.restart_count(), 1);
    });
}

#[test]
fn a_waiting_players_cartridge_closes_nothing() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        // Other uses their session up.
        setup.insert(OTHER_KID_CARTRIDGE).await;
        setup.keeper.games.start(GAME_SCOPE, "shared");
        setup.play(301.0).await;
        setup.settle().await;
        setup.keeper.games.end();
        setup.keeper.menu.start_again();
        setup.keeper.read_cartridge(None).await;
        setup.pause_game(KID_CARTRIDGE, "kid").await;
        let restarts = setup.restart_count();
        setup.insert(OTHER_KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), serde_json::Value::Null);
        assert_eq!(
            setup.keeper.screen.last_scene().title,
            "Pas encore\u{202f}!"
        );
        assert_eq!(setup.keeper.games.closes.get(), 0);
        assert_eq!(setup.restart_count(), restarts);
        assert!(setup.keeper.games.is_frozen.get());
        // Kid comes back to their game.
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
        assert!(setup.keeper.games.running().is_some());
    });
}

#[test]
fn after_a_reboot_the_play_log_tells_whose_game_is_paused() {
    let last_play = |player: &str, game: &str| Play {
        player_id: id(player),
        start: START - 600.0,
        end: START - 500.0,
        played_s: 100.0,
        is_open: false,
        game: Game {
            kind: GameKind::Retroarch,
            id: game.into(),
            name: game.into(),
        },
    };
    // The game that gamekid-frontend resumed is "shared, closes".
    for (logged, goes_on) in [
        (Some(last_play("p_kid", "shared, closes")), true),
        (Some(last_play("p_other", "shared, closes")), false),
        (Some(last_play("p_kid", "shared")), false),
        (None, false), // unknown: another player's
    ] {
        run_local(async {
            let setup = setup_with(Some(&games_document(1)), logged.as_slice());
            setup.keeper.start();
            setup.keeper.games.start(GAME_SCOPE, "shared, closes");
            setup.play(0.25).await;
            setup.settle().await;
            setup.insert(KID_CARTRIDGE).await;
            assert_eq!(setup.unlocked_for(), "p_kid");
            assert_eq!(
                setup.keeper.games.running().is_some(),
                goes_on,
                "{logged:?}"
            );
        });
    }
}

#[test]
fn a_shared_game_goes_on_for_a_player_with_another_list() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.pause_game(KID_CARTRIDGE, "shared").await;
        let restarts = setup.restart_count();
        setup.insert(OTHER_KID_CARTRIDGE).await;
        // ES-DE can't restart under the game: gamekid-game-run does it at the game's end, for the
        // list that is wanted by then.
        assert_eq!(setup.restart_count(), restarts);
        assert_eq!(
            setup.keeper.menu.wanted_files(),
            ["shared", "shared, closes"]
        );
        setup.play(2.0).await;
        setup.keeper.games.end();
        setup.keeper.menu.start_again();
        setup.play(2.0).await;
        setup.remove().await;
        setup.insert(OTHER_KID_CARTRIDGE).await;
        assert_eq!(setup.restart_count(), restarts);
    });
}

#[test]
fn an_edit_waits_for_the_next_login_or_the_end_of_the_game() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.insert(KID_CARTRIDGE).await;
        let before = setup.keeper.menu.wanted_files();
        let restarts = setup.restart_count();
        // "kid" is disabled while Kid is in the menu: nothing changes for now.
        let mut edited = games_document(2);
        edited.games.as_mut().unwrap().remove(2);
        setup.apply(&edited);
        setup.play(5.0).await;
        assert_eq!(setup.keeper.menu.wanted_files(), before);
        // During a game, the list is ready for its end, and the game goes on.
        setup.keeper.games.start(GAME_SCOPE, "kid");
        setup.keeper.menu.start_again();
        setup.play(5.0).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
        setup.play(5.0).await;
        assert!(setup.keeper.games.running().is_some());
        assert_eq!(setup.status()["players"]["p_kid"]["today_s"], 10.0);
        assert_eq!(
            setup.keeper.menu.wanted_files(),
            ["not other", "shared", "shared, closes"]
        );
        assert_eq!(setup.restart_count(), restarts);
    });
}

#[test]
fn an_edit_during_a_game_closes_it_at_the_next_login() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.insert(KID_CARTRIDGE).await;
        setup.keeper.games.start(GAME_SCOPE, "kid");
        setup.play(5.0).await;
        let mut edited = games_document(2);
        edited.games.as_mut().unwrap().remove(2);
        setup.apply(&edited);
        setup.play(60.0).await;
        assert!(setup.keeper.games.running().is_some());
        assert_eq!(setup.keeper.games.closes.get(), 0);
        assert_eq!(setup.status()["players"]["p_kid"]["today_s"], 65.0);
        setup.remove().await;
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
        assert!(setup.keeper.games.running().is_none());
        // An edit in the menu, then the same player again: the new list.
        setup.apply(&shared_games_document(3));
        setup.remove().await;
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.keeper.menu.wanted_files(), ["a", "b"]);
        assert!(
            setup
                .keeper
                .menu
                .is_ready(&setup.keeper.menu.wanted().unwrap())
        );
    });
}

#[test]
fn the_open_mode_shows_every_enabled_game() {
    run_local(async {
        let mut document = games_document(1);
        document.players.clear();
        for game in document.games.as_mut().unwrap() {
            if let Audience::Only(players) = &mut game.access.audience {
                players.clear();
            }
        }
        let setup = setup(Some(&document));
        setup.keeper.start();
        setup.settle().await;
        let all = ["kid", "not other", "shared", "shared, closes"];
        assert_eq!(setup.keeper.menu.wanted_files(), all);
        assert_eq!(*setup.keeper.menu.restarts.borrow(), [false]); // with the splash
        // An edit waits for the end of a game, or for the next start.
        document.rev = 2;
        document.games.as_mut().unwrap().pop();
        document.games.as_mut().unwrap().pop();
        setup.apply(&document);
        setup.play(1.0).await;
        assert_eq!(
            setup.keeper.menu.wanted_files(),
            ["kid", "shared", "shared, closes"]
        );
        assert_eq!(setup.restart_count(), 1);
    });
}

#[test]
fn removing_the_last_player_while_locked_shows_every_enabled_game() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.insert(OTHER_KID_CARTRIDGE).await;
        setup.remove().await;
        let mut empty = shared_games_document(2);
        empty.players.clear();
        setup.apply(&empty);
        setup.settle().await;
        assert_eq!(setup.status()["mode"], "open");
        assert_eq!(setup.keeper.menu.wanted_files(), ["a", "b"]);
        assert_eq!(setup.restart_count(), 2);
    });
}

#[test]
fn unmanaged_games_are_the_same_for_everyone() {
    run_local(async {
        let setup = setup(Some(&document(1)));
        setup.keeper.start();
        setup.pause_game(KID_CARTRIDGE, "anything").await;
        setup.insert(OTHER_KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_other");
        assert!(setup.keeper.games.running().is_some());
        assert_eq!(setup.keeper.games.closes.get(), 0);
        assert_eq!(setup.restart_count(), 0);
    });
}

#[test]
fn the_lock_screen_shows_what_was_on() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        // The menu, a shared game, and a game that only Kid sees.
        for game in [None, Some("shared"), Some("kid")] {
            setup.insert(KID_CARTRIDGE).await;
            if let Some(game) = game {
                setup.keeper.games.start(GAME_SCOPE, game);
                setup.play(1.0).await;
            }
            let (from, screenshots) = (setup.line_count(), setup.keeper.screen.screenshots.get());
            setup.remove().await;
            let lines = setup.lines_from(from);
            assert!(lines.iter().any(|line| line == "lock"), "{game:?}");
            let taken = setup.keeper.screen.screenshots.get() - screenshots;
            assert_eq!(taken, 1, "{game:?}");
            assert!(setup.keeper.menu.is_covered.get());
            setup.keeper.games.end();
        }
    });
}

#[test]
fn the_card_of_a_closed_game_goes() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.pause_game(KID_CARTRIDGE, "shared, closes").await;
        let from = setup.line_count();
        setup.insert(OTHER_KID_CARTRIDGE).await;
        let lines = setup.lines_from(from);
        let at = |line: &str| lines.iter().position(|sent| sent == line).expect(line);
        assert!(at("card hide") < at("unlock"));
        assert_eq!(lines.iter().filter(|line| *line == "card hide").count(), 1);
    });
}

#[test]
fn a_cartridge_that_leaves_while_the_game_closes_stays_out() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.pause_game(KID_CARTRIDGE, "kid").await;
        setup.keeper.games.close_time.set(Duration::from_secs(8));
        let unlocks = lines_sent(&setup, "unlock");
        let keeper = setup.keeper.clone();
        let login = tokio::task::spawn_local(async move {
            keeper.read_cartridge(Some(uid(OTHER_KID_CARTRIDGE))).await;
        });
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert_eq!(lines_sent(&setup, "unlock"), unlocks); // the lock screen stays up
        setup.keeper.read_cartridge(None).await;
        login.await.unwrap();
        assert_eq!(setup.unlocked_for(), serde_json::Value::Null);
        assert_eq!(lines_sent(&setup, "unlock"), unlocks);
        assert_eq!(setup.keeper.screen.last_scene().title, "Pause");
        // The next one gets in as usual.
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
    });
}

#[test]
fn a_game_that_cant_be_closed_keeps_the_console_locked() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.pause_game(KID_CARTRIDGE, "kid").await;
        setup.keeper.games.is_stuck.set(true);
        setup.insert(OTHER_KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), serde_json::Value::Null);
        setup.assert_offers_to_play(); // to try again
        setup.keeper.games.is_stuck.set(false);
        setup.hold_start(HOLD_S).await;
        assert_eq!(setup.unlocked_for(), "p_other");
        assert!(setup.keeper.games.running().is_none());
    });
}

#[test]
fn a_late_es_de_locks_nobody_out() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.keeper.menu.is_broken.set(true);
        setup.insert(KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_kid");
    });
}

/// Steam starts a game some time after it was launched: the player can be another one by then.
#[test]
fn a_game_that_starts_too_late_closes() {
    run_local(async {
        let setup = setup(Some(&games_document(1)));
        setup.keeper.start();
        setup.insert(OTHER_KID_CARTRIDGE).await;
        setup.play(5.0).await;
        setup.keeper.games.start("app-steam-app42-1.scope", "kid");
        setup.play(1.0).await;
        assert!(setup.keeper.games.running().is_none());
        assert_eq!(setup.unlocked_for(), "p_other");
        assert!(setup.received.borrow().is_empty());
    });
}

#[test]
fn a_player_without_games_gets_a_menu_all_the_same() {
    run_local(async {
        let mut document = document(1);
        document.games = Some(vec![record("kid", only(&["p_kid"]), Handover::Close)]);
        let setup = setup(Some(&document));
        setup.keeper.start();
        setup.insert(OTHER_KID_CARTRIDGE).await;
        assert_eq!(setup.unlocked_for(), "p_other");
        assert_eq!(setup.keeper.menu.wanted_files(), [PLACEHOLDER_FILE]);
    });
}

#[test]
fn uploads_and_acknowledgements() {
    run_local(async {
        let setup = Setup {
            service: Service::Manual,
            ..setup(Some(&document(1)))
        };
        setup.play(0.25).await;
        let startup = setup.last_upload().expect("an upload at startup");
        assert_eq!(startup.request.segments, [] as [gamekid_core::Segment; 0]);
        let status = startup.request.status.unwrap();
        assert_eq!((status.playing, status.config_rev), (None, Some(1)));
        assert!(startup.request.epoch.starts_with("e_"));
        // In flight: nothing more until the answer.
        setup.insert(GROWN_CARTRIDGE).await;
        setup.keeper.games.start("gamekid-game.scope", "a");
        setup.play(40.0).await;
        assert!(setup.last_upload().is_none());
        // The unlock hurried one: right after the answer, with the segment opened meanwhile.
        setup.keeper.handle(Event::Uploaded {
            response: SegmentsResponse {
                acked_seq: 0,
                ..Default::default()
            },
            sent: startup.sent,
        });
        setup.play(0.25).await;
        let open = setup.last_upload().unwrap();
        assert_eq!(open.request.segments.len(), 1);
        assert!(open.request.segments[0].play.is_open);
        assert_eq!(open.request.status.unwrap().playing, Some(id("p_grown")));
        // Acknowledged: then every 30 s while open, with the open segment.
        setup.keeper.handle(Event::Uploaded {
            response: SegmentsResponse {
                acked_seq: 1,
                ..Default::default()
            },
            sent: open.sent,
        });
        setup.play(29.0).await;
        assert!(setup.last_upload().is_none());
        setup.play(1.5).await;
        let regrown = setup.last_upload().unwrap();
        assert_eq!(regrown.request.segments.len(), 1);
        assert!(regrown.request.segments[0].play.end > open.request.segments[0].play.end);
        // An error: backoff.
        setup
            .keeper
            .handle(Event::UploadFailed(crate::sync::SyncError::Network(
                "down".into(),
            )));
        setup.play(1.5).await;
        assert!(setup.last_upload().is_none());
        setup.play(1.0).await;
        assert!(setup.last_upload().is_some());
        assert_eq!(setup.status()["sync"]["upload_error"], "down");
    });
}

// --- The shared usage cases through the console's path --------------------------------------------

#[derive(serde::Deserialize)]
struct UsageCases {
    cases: Vec<UsageCase>,
}

#[derive(serde::Deserialize)]
struct UsageCase {
    name: String,
    config: serde_json::Value,
    segments: Vec<Play>,
    now: f64,
    expected: std::collections::BTreeMap<PlayerId, ExpectedStanding>,
}

#[derive(serde::Deserialize)]
struct ExpectedStanding {
    today_s: f64,
    session_s: f64,
    availability: gamekid_core::Availability,
    left_s: Option<f64>,
    back_at: Option<f64>,
}

const TOLERANCE: f64 = 0.001;

fn is_close(actual: Option<f64>, expected: Option<f64>) -> bool {
    match (actual, expected) {
        (Some(actual), Some(expected)) => (actual - expected).abs() <= TOLERANCE,
        (None, None) => true,
        _ => false,
    }
}

/// core/usage-cases.json: the document as received (validated), the
/// segments through the database and the ledger, then the standing that the keeper uses.
#[test]
fn shared_usage_cases() {
    let cases: UsageCases =
        serde_json::from_str(include_str!("../../core/usage-cases.json")).unwrap();
    assert!(!cases.cases.is_empty());
    for case in cases.cases {
        let document = read_document(&case.config.to_string())
            .unwrap_or_else(|error| panic!("{}: {error}", case.name));
        let roster = Roster::from_document(document).unwrap();
        let store = Store::open_in_memory().unwrap();
        for play in &case.segments {
            store.insert(play).unwrap();
        }
        let ledger = Ledger::load(&store, case.now).unwrap();
        for (player_id, expected) in &case.expected {
            let player = roster
                .player(player_id)
                .unwrap_or_else(|| panic!("{}: no {player_id}", case.name));
            let actual = standing(&roster, &ledger, player, case.now);
            let is_match = actual.availability == expected.availability
                && is_close(Some(actual.today_s), Some(expected.today_s))
                && is_close(Some(actual.session_s), Some(expected.session_s))
                && is_close(actual.left_s, expected.left_s)
                && is_close(actual.back_at, expected.back_at);
            assert!(is_match, "{}: {player_id}: {actual:?}", case.name);
        }
    }
}

// --- Sync against a fake HTTP service ------------------------------------------------------------

#[derive(Debug, Clone)]
struct Request {
    method: String,
    target: String,
    headers: Vec<(String, String)>,
    body: String,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// An HTTP service that answers scripted responses in order (500 once they run out) and records
/// the requests.
struct FakeService {
    url: String,
    requests: Arc<Mutex<Vec<Request>>>,
}

fn read_request(reader: &mut impl BufRead) -> Request {
    let mut request_line = String::new();
    reader.read_line(&mut request_line).unwrap();
    let mut parts = request_line.split_whitespace();
    let (method, target) = (
        parts.next().unwrap().to_owned(),
        parts.next().unwrap().to_owned(),
    );
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        let (key, value) = line.split_once(':').unwrap();
        headers.push((key.trim().to_owned(), value.trim().to_owned()));
    }
    let length: usize = headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, value)| value.parse().unwrap());
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    Request {
        method,
        target,
        headers,
        body: String::from_utf8(body).unwrap(),
    }
}

impl FakeService {
    fn start(responses: Vec<(u16, String)>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = requests.clone();
        let mut responses: VecDeque<(u16, String)> = responses.into();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let request = read_request(&mut BufReader::new(stream.try_clone().unwrap()));
                recorded.lock().unwrap().push(request);
                let (status, body) = responses
                    .pop_front()
                    .unwrap_or((500, "out of script".into()));
                let reply = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                stream.write_all(reply.as_bytes()).unwrap();
            }
        });
        Self { url, requests }
    }

    fn transport(&self) -> HttpTransport {
        HttpTransport::new(&AdminConfig {
            url: format!("{}/", self.url),
            token: "console-token".into(),
        })
    }

    fn requests(&self) -> Vec<Request> {
        self.requests.lock().unwrap().clone()
    }
}

#[test]
fn config_long_poll() {
    let first = serde_json::to_string(&document(5)).unwrap();
    let service = FakeService::start(vec![
        (200, first.clone()),
        (204, String::new()),
        (500, "boom".into()),
        (200, "{\"no\": \"rev\"}".into()),
        (200, serde_json::to_string(&document(6)).unwrap()),
    ]);
    let transport = service.transport();
    let mut poll = ConfigPoll::new(None);
    assert!(matches!(poll.poll(&transport, 1000.5), Polled::Document(json) if json == first));
    assert!(matches!(poll.poll(&transport, 1001.0), Polled::Unchanged));
    let Polled::Failed { error, retry_in } = poll.poll(&transport, 1002.0) else {
        panic!("an error")
    };
    assert_eq!(
        (error.to_string().as_str(), retry_in),
        ("HTTP 500: boom", Duration::from_secs(2))
    );
    let Polled::Failed { retry_in, .. } = poll.poll(&transport, 1003.0) else {
        panic!("an error")
    };
    assert_eq!(retry_in, Duration::from_secs(4));
    assert!(matches!(poll.poll(&transport, 1004.0), Polled::Document(_)));
    let requests = service.requests();
    assert_eq!(requests[0].target, "/api/device/config");
    assert_eq!(requests[1].target, "/api/device/config?rev=5&wait=60");
    assert_eq!(requests[4].target, "/api/device/config?rev=5&wait=60"); // the doc without rev changed nothing
    assert!(requests.iter().all(|request| request.method == "GET"));
    assert_eq!(
        requests[0].header("authorization"),
        Some("Bearer console-token")
    );
    assert_eq!(requests[0].header("x-device-time"), Some("1000.500"));
}

#[test]
fn unreachable_service_backs_off_to_a_minute() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    drop(listener);
    let transport = HttpTransport::new(&AdminConfig {
        url,
        token: "t".into(),
    });
    let mut poll = ConfigPoll::new(Some(3));
    let delays: Vec<u64> = (0..7)
        .map(|_| match poll.poll(&transport, 0.0) {
            Polled::Failed { retry_in, .. } => retry_in.as_secs(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(delays, [2, 4, 8, 16, 32, 60, 60]);
}

#[test]
fn uplink_schedule() {
    let start = std::time::Instant::now();
    let mut uplink = Uplink::new(start);
    assert!(uplink.is_due(start)); // at startup
    uplink.sending();
    assert!(!uplink.is_due(start + Duration::from_secs(100)));
    uplink.succeeded(start);
    assert!(!uplink.is_due(start + Duration::from_secs(29)));
    assert!(uplink.is_due(start + Duration::from_secs(30)));
    uplink.hurry(start + Duration::from_secs(1));
    assert!(uplink.is_due(start + Duration::from_secs(1)));
    uplink.sending();
    assert_eq!(uplink.failed(start), Duration::from_secs(2));
    uplink.hurry(start); // backing off: no hurry
    assert!(!uplink.is_due(start + Duration::from_secs(1)));
    uplink.sending();
    assert_eq!(uplink.failed(start), Duration::from_secs(4));
}

fn play_of(player: &str, start: f64, is_open: bool) -> Play {
    Play {
        player_id: id(player),
        start,
        end: start + 60.0,
        played_s: 60.0,
        is_open,
        game: Game {
            kind: GameKind::Scummvm,
            id: "fish".into(),
            name: "Fish".into(),
        },
    }
}

/// The outbox, an upload through HTTP and the acknowledgement, as the keeper does them; returns
/// the seqs sent.
fn upload_round(store: &mut Store, transport: &HttpTransport) -> Vec<u64> {
    let outbox = store.outbox(crate::sync::OUTBOX_LIMIT).unwrap();
    let seqs = outbox.segments.iter().map(|segment| segment.seq).collect();
    let request = SegmentsRequest {
        epoch: store.epoch().to_owned(),
        segments: outbox.segments,
        unknown_cartridge: None,
        status: None,
    };
    if let Ok(response) = transport.segments(&request, 0.0) {
        store
            .acknowledge(response.acked_seq, &outbox.versions)
            .unwrap();
    }
    seqs
}

#[test]
fn segment_upload_with_gaps_and_epochs() {
    let ack = |seq: u64| (200, format!("{{\"acked_seq\": {seq}}}"));
    let service = FakeService::start(vec![ack(2), (503, "busy".into()), ack(4), ack(4)]);
    let transport = service.transport();
    let mut store = Store::open_in_memory().unwrap();
    for start in [0.0, 100.0, 200.0, 300.0] {
        store.insert(&play_of("p_kid", start, false)).unwrap();
    }
    // The service holds 1, 2 and 4 (3 got lost): it acks 2, and 3 and 4 are sent again.
    assert_eq!(upload_round(&mut store, &transport), [1, 2, 3, 4]);
    // An error: nothing acknowledged, the same again.
    assert_eq!(upload_round(&mut store, &transport), [3, 4]);
    assert_eq!(upload_round(&mut store, &transport), [3, 4]);
    assert_eq!(upload_round(&mut store, &transport), Vec::<u64>::new()); // nothing left: a heartbeat
    // The service lost everything (restored from an old backup): all of it again.
    store.acknowledge(0, &[]).unwrap();
    assert_eq!(upload_round(&mut store, &transport), [1, 2, 3, 4]);

    let requests = service.requests();
    assert_eq!(requests.len(), 5);
    assert!(
        requests
            .iter()
            .all(|request| request.method == "POST" && request.target == "/api/device/segments")
    );
    let body: SegmentsRequest = serde_json::from_str(&requests[0].body).unwrap();
    assert_eq!(body.epoch, store.epoch());
    assert_eq!(body.segments[0].seq, 1);
    let json: serde_json::Value = serde_json::from_str(&requests[0].body).unwrap();
    assert_eq!(json["segments"][0]["game"]["kind"], "scummvm");
    assert_eq!(json["segments"][0]["player_id"], "p_kid");
    // A wiped /var: a new epoch, seq from 1 again.
    let fresh = Store::open_in_memory().unwrap();
    assert_ne!(fresh.epoch(), store.epoch());
    assert_eq!(fresh.insert(&play_of("p_kid", 0.0, true)).unwrap(), 1);
}
