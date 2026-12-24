//! gamekid-lockscreen (lockscreen/lockscreen.c), an SDL overlay fed commands on its stdin.

use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use log::warn;
use tokio::sync::watch;

use crate::Colour;

const LOCKSCREEN_PATH: &str = "/usr/local/lib/gamekid/gamekid-lockscreen";
const FONT_PATH: &str = "/usr/share/fonts/noto/NotoSans-Bold.ttf";
/// The font of ES-DE's clock, so that the lock screen's looks the same.
const CLOCK_FONT_PATH: &str =
    "/home/gamekid/ES-DE/themes/art-book-next-es-de/_inc/fonts/Mulish-Light.ttf";
const RESPAWN_INTERVAL: Duration = Duration::from_secs(2);
const SCREENSHOT_TIMEOUT: Duration = Duration::from_secs(2);
const SCREENSHOT_POLL: Duration = Duration::from_millis(50);
/// A lock screen action: a button held to do something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    /// Closes the frozen game.
    Close,
    /// Unlocks for the player whose cartridge is in.
    Play,
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Close => "FERMER",
            Self::Play => "JOUER",
        }
    }

    /// The button, as the lock screen shows it ("PLAY": a play symbol).
    pub fn key(self) -> &'static str {
        match self {
            Self::Close => "A",
            Self::Play => "PLAY",
        }
    }

    /// The action of a button, as gamekid-pad names it in "key" commands.
    pub fn from_pad_key(name: &str) -> Option<Self> {
        match name {
            "a" => Some(Self::Close),
            "start" => Some(Self::Play),
            _ => None,
        }
    }

    /// Fills the button's ring over `duration` (zero: empties it).
    pub fn hold_command(self, duration: Duration) -> String {
        format!("hold {} {}", duration.as_millis(), self.key())
    }
}

const LINE_COUNT: usize = 4;
const NEUTRAL_COLOUR: Colour = [90, 90, 110];

/// What the lock screen shows besides the screenshot.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    pub title: String,
    pub name: String,
    pub colour: Colour,
    pub lines: Vec<String>,
    /// The bottom-right actions, from left to right.
    pub actions: Vec<Action>,
}

impl Scene {
    /// A scene with no player.
    pub fn titled(title: &str, actions: Vec<Action>) -> Self {
        Self {
            title: title.to_owned(),
            name: String::new(),
            colour: NEUTRAL_COLOUR,
            lines: Vec::new(),
            actions,
        }
    }
}

/// The kiosk user that the lock screen runs as.
#[derive(Debug, Clone)]
pub struct KioskUser {
    pub name: String,
    pub runtime_dir: PathBuf,
}

/// gamekid-lockscreen, run as the kiosk user on gamescope's X display. Restarted when it exits
/// (gamescope restarting takes it down); the last scene, warnings and lock state are replayed to a
/// new one.
pub struct LockScreen {
    user: KioskUser,
    pub shot_path: PathBuf,
    process: RefCell<Option<Child>>,
    last_spawn: Cell<Option<Instant>>,
    /// Setting -> the last line that set it, in the order first set; replayed after a restart.
    replayed: RefCell<Vec<(String, String)>>,
    /// The last "lock" command, until an "unlock"; replayed after a restart.
    lock_command: RefCell<Option<String>>,
    /// Whether the animation of the last "lock" has ended.
    is_locked: watch::Sender<bool>,
}

impl LockScreen {
    pub fn new(user: KioskUser) -> Self {
        let shot_path = user.runtime_dir.join("gamekid-lock.png");
        Self {
            user,
            shot_path,
            process: RefCell::new(None),
            last_spawn: Cell::new(None),
            replayed: RefCell::new(Vec::new()),
            lock_command: RefCell::new(None),
            is_locked: watch::Sender::new(false),
        }
    }

    /// Whether the lock screen is up: its lock animation has ended.
    pub fn is_locked(&self) -> bool {
        *self.is_locked.borrow()
    }

    /// Waits until the lock screen is up.
    pub async fn locked(&self) {
        // The sender lives as long as self: there is no error.
        let _ = self
            .is_locked
            .subscribe()
            .wait_for(|is_locked| *is_locked)
            .await;
    }

    fn is_running(&self) -> bool {
        let mut process = self.process.borrow_mut();
        match process.as_mut() {
            Some(child) => matches!(child.try_wait(), Ok(None)),
            None => false,
        }
    }

    /// Starts the lock screen and replays the settings to it; false if it isn't running.
    fn spawn(&self) -> bool {
        if self.is_running() {
            return true;
        }
        if self
            .last_spawn
            .get()
            .is_some_and(|last| last.elapsed() < RESPAWN_INTERVAL)
        {
            return false;
        }
        self.last_spawn.set(Some(Instant::now()));
        self.is_locked.send_replace(false);
        let child = Command::new("runuser")
            .args(["-u", &self.user.name, "--", "env", "DISPLAY=:0"])
            .arg(format!(
                "XDG_RUNTIME_DIR={}",
                self.user.runtime_dir.display()
            ))
            .args([LOCKSCREEN_PATH, FONT_PATH, CLOCK_FONT_PATH])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn();
        match child {
            Ok(mut child) => {
                if let Some(stdout) = child.stdout.take() {
                    follow(stdout, self.is_locked.clone());
                }
                *self.process.borrow_mut() = Some(child);
            }
            Err(error) => {
                warn!("gamekid-lockscreen didn't start: {error}");
                return false;
            }
        }
        let mut replay: Vec<String> = self
            .replayed
            .borrow()
            .iter()
            .map(|(_, line)| line.clone())
            .collect();
        replay.extend(self.lock_command.borrow().clone());
        self.write(&replay)
    }

    fn write(&self, lines: &[String]) -> bool {
        let mut process = self.process.borrow_mut();
        let Some(stdin) = process.as_mut().and_then(|child| child.stdin.as_mut()) else {
            return false;
        };
        let text = lines
            .iter()
            .fold(String::new(), |text, line| text + line + "\n");
        match stdin
            .write_all(text.as_bytes())
            .and_then(|()| stdin.flush())
        {
            Ok(()) => true,
            Err(error) if error.kind() == ErrorKind::BrokenPipe => {
                warn!("gamekid-lockscreen exited");
                false
            }
            Err(error) => {
                warn!("gamekid-lockscreen: {error}");
                false
            }
        }
    }

    /// Sends commands to the lock screen, starting it if needed; false if it isn't running.
    pub fn send<S: AsRef<str>>(&self, lines: &[S]) -> bool {
        let lines: Vec<String> = lines.iter().map(|line| line.as_ref().to_owned()).collect();
        for line in &lines {
            match line.split(' ').next().unwrap_or_default() {
                "lock" => {
                    *self.lock_command.borrow_mut() = Some(line.clone());
                    self.is_locked.send_replace(false);
                }
                "unlock" => {
                    *self.lock_command.borrow_mut() = None;
                    self.is_locked.send_replace(false);
                }
                // Momentary: not replayed.
                "hold" | "card" | "backdrop" | "swap" | "dump" => {}
                _ => remember(&mut self.replayed.borrow_mut(), line),
            }
        }
        if !self.is_running() {
            return self.spawn();
        }
        self.write(&lines)
    }

    pub fn keep_alive(&self) {
        if !self.is_running() {
            self.spawn();
        }
    }

    pub fn show_scene(&self, scene: &Scene) {
        let [r, g, b] = scene.colour;
        let mut lines = vec![
            format!("title {}", scene.title),
            format!("name {}", scene.name),
            format!("colour {r} {g} {b}"),
        ];
        lines.extend(
            (0..LINE_COUNT)
                .map(|i| format!("line {i} {}", scene.lines.get(i).map_or("", String::as_str))),
        );
        lines.push("action".to_owned());
        lines.extend(
            scene
                .actions
                .iter()
                .map(|action| format!("action {} {}", action.label(), action.key())),
        );
        self.send(&lines);
    }

    /// Takes a screenshot of what gamescope shows under the overlays into `shot_path`; false if
    /// none came.
    pub async fn screenshot(&self) -> bool {
        let started = SystemTime::now();
        let status = Command::new("runuser")
            .args(["-u", &self.user.name, "--", "env"])
            .arg(format!(
                "XDG_RUNTIME_DIR={}",
                self.user.runtime_dir.display()
            ))
            .args(["gamescopectl", "screenshot"])
            .arg(&self.shot_path)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if let Err(error) = status {
            warn!("gamescopectl: {error}");
        }
        let deadline = Instant::now() + SCREENSHOT_TIMEOUT;
        while Instant::now() < deadline {
            let modified =
                std::fs::metadata(&self.shot_path).and_then(|metadata| metadata.modified());
            if modified.is_ok_and(|modified| modified >= started) {
                tokio::time::sleep(SCREENSHOT_POLL).await; // finish writing
                return true;
            }
            tokio::time::sleep(SCREENSHOT_POLL).await;
        }
        warn!("no screenshot from gamescope");
        false
    }

    pub fn stop(&self) {
        if !self.is_running() {
            return;
        }
        self.write(&["quit".to_owned()]);
        let mut process = self.process.borrow_mut();
        let Some(child) = process.as_mut() else {
            return;
        };
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline {
            if !matches!(child.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// Notes in `is_locked` when gamekid-lockscreen says "locked", in a thread, until it exits.
fn follow(stdout: ChildStdout, is_locked: watch::Sender<bool>) {
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if line == "locked" {
                is_locked.send_replace(true);
            }
        }
    });
}

/// Keeps a setting's line for the replay: the last line of each setting, in the order first set.
fn remember(replayed: &mut Vec<(String, String)>, line: &str) {
    let mut words = line.split(' ');
    let setting = match words.next().unwrap_or_default() {
        "line" => format!("line {}", words.next().unwrap_or_default()),
        // One per key; without a key, clears them all.
        "action" => {
            if let Some(key) = words.next_back() {
                format!("action {key}")
            } else {
                replayed.retain(|(setting, _)| !setting.starts_with("action"));
                "action".to_owned()
            }
        }
        setting => setting.to_owned(),
    };
    match replayed.iter_mut().find(|(key, _)| *key == setting) {
        Some(entry) => line.clone_into(&mut entry.1),
        None => replayed.push((setting, line.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replays_the_last_scene_and_its_actions() {
        let mut replayed = Vec::new();
        for line in [
            "title Pause",
            "line 0 A",
            "action",
            "action FERMER A",
            "title Pas encore",
            "line 0 B",
            "action",
            "action JOUER PLAY",
            "action FERMER A",
            "action JOUER PLAY",
        ] {
            remember(&mut replayed, line);
        }
        let lines: Vec<&str> = replayed.iter().map(|(_, line)| line.as_str()).collect();
        assert_eq!(
            lines,
            [
                "title Pas encore",
                "line 0 B",
                "action",
                "action JOUER PLAY",
                "action FERMER A"
            ]
        );
    }

    #[test]
    fn actions_name_pad_keys() {
        assert_eq!(Action::from_pad_key("start"), Some(Action::Play));
        assert_eq!(Action::from_pad_key("a"), Some(Action::Close));
        assert_eq!(Action::from_pad_key("other"), None);
        assert_eq!(
            Action::Play.hold_command(Duration::from_millis(1500)),
            "hold 1500 PLAY"
        );
    }
}
