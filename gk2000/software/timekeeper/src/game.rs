//! The running game: the one that gamekid-game-run started, in the kiosk user's
//! gamekid-game.scope, and a Steam game, in the scope that Steam starts it in. Saving, freezing and
//! closing it, and telling which game it is.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use gamekid_core::protocol::{Game, GameKind};
use log::{error, info};

use crate::steam;

const GAME_SCOPE: &str = "gamekid-game.scope";
const STEAM_SCOPE_PREFIX: &str = "app-steam-app";
const SCOPE_SUFFIX: &str = ".scope";
const RETROARCH_PROCESS: &str = "retroarch";
const RETROARCH_COMMAND_ADDRESS: &str = "127.0.0.1:55355";
const QUIT_COMMAND: &str = "/usr/local/bin/gamekid-quit-game";
/// Written by gamekid-game-run in the kiosk user's runtime dir: the game's command, NUL-separated.
const GAME_COMMAND_FILE: &str = "gamekid-game.cmd";
pub const LIBRARY_DIR: &str = "/games/library";
pub const ROMS_DIR: &str = "/games/roms";
pub const STEAM_RUN: &str = "gamekid-steam-run";
pub const SCUMMVM_RUN: &str = "gamekid-scummvm-run";
const SAVE_TIMEOUT: Duration = Duration::from_secs(3);
/// A save file counts as written once its size holds still this long.
const SAVE_SETTLE: Duration = Duration::from_millis(200);
const CLOSE_TIMEOUT: Duration = Duration::from_secs(15);
/// How long killed processes take to go, at most.
const KILL_TIMEOUT: Duration = Duration::from_secs(3);
const GAME_POLL: Duration = Duration::from_millis(100);

/// How a running game can be saved before it is frozen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Saver {
    /// A RetroArch save state that it resumes from.
    RetroArch,
    /// Steam and ScummVM games: nothing to save them with.
    Nothing,
}

/// What came of closing the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    Gone,
    /// Its processes are still there, even though they were killed.
    Stuck,
}

/// The game processes found in the game scopes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Running {
    pub saver: Saver,
    /// The scopes with processes in them, by name: they change when another game starts.
    pub scopes: Vec<String>,
}

impl Running {
    /// Whether ES-DE launched it (gamekid-game-run), and still waits for it.
    pub fn is_launched_here(&self) -> bool {
        self.scopes.iter().any(|scope| scope == GAME_SCOPE)
    }
}

/// Where the kiosk user's games run and keep their files.
pub struct GameScope {
    app_slice: PathBuf,
    retroarch_states: PathBuf,
    command_file: PathBuf,
    /// Steam's folder.
    steam: PathBuf,
}

impl GameScope {
    pub fn new(uid: u32, home: &Path, runtime_dir: &Path) -> Self {
        Self {
            app_slice: PathBuf::from(format!(
                "/sys/fs/cgroup/user.slice/user-{uid}.slice/user@{uid}.service/app.slice"
            )),
            retroarch_states: home.join("saves/savestates"),
            command_file: runtime_dir.join(GAME_COMMAND_FILE),
            steam: home.join(".local/share/Steam"),
        }
    }

    fn cgroups(&self) -> Vec<PathBuf> {
        let mut cgroups = vec![self.app_slice.join(GAME_SCOPE)];
        if let Ok(entries) = std::fs::read_dir(&self.app_slice) {
            let mut steam: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .filter(|entry| steam_app_id(&entry.file_name().to_string_lossy()).is_some())
                .map(|entry| entry.path())
                .collect();
            steam.sort();
            cgroups.extend(steam);
        }
        cgroups
    }

    /// The game processes, or None in the menus.
    pub fn running(&self) -> Option<Running> {
        let mut pids = Vec::new();
        let mut scopes = Vec::new();
        for cgroup in self.cgroups() {
            // No game, or it just ended.
            let Ok(procs) = std::fs::read_to_string(cgroup.join("cgroup.procs")) else {
                continue;
            };
            let found: Vec<u32> = procs
                .split_whitespace()
                .filter_map(|pid| pid.parse().ok())
                .collect();
            if found.is_empty() {
                continue;
            }
            pids.extend(found);
            scopes.push(
                cgroup
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
                    .unwrap_or_default(),
            );
        }
        if pids.is_empty() {
            return None;
        }
        let is_retroarch = pids
            .iter()
            .any(|pid| process_name(*pid) == RETROARCH_PROCESS);
        Some(Running {
            saver: if is_retroarch {
                Saver::RetroArch
            } else {
                Saver::Nothing
            },
            scopes,
        })
    }

    pub fn set_frozen(&self, is_frozen: bool) {
        for cgroup in self.cgroups() {
            // A missing scope: the game ended.
            let _ = std::fs::write(
                cgroup.join("cgroup.freeze"),
                if is_frozen { "1" } else { "0" },
            );
        }
    }

    /// Saves the game where it resumes from on its next launch, if it can; waits until written.
    pub async fn save(&self, running: &Running) {
        let started = SystemTime::now();
        match running.saver {
            Saver::RetroArch => {
                let sent = std::net::UdpSocket::bind("127.0.0.1:0")
                    .and_then(|udp| udp.send_to(b"SAVE_STATE", RETROARCH_COMMAND_ADDRESS));
                if let Err(error) = sent {
                    error!("RetroArch SAVE_STATE: {error}");
                    return;
                }
                if let Some(state) =
                    wait_for_new_file(&self.retroarch_states, ".state", started).await
                {
                    promote_retroarch_state(&state);
                }
            }
            Saver::Nothing => info!("other game: nothing to save it with"),
        }
    }

    /// Quits the game (its normal quit: RetroArch saves) and waits until it is gone. Kills it after
    /// `CLOSE_TIMEOUT`.
    pub async fn close(&self) -> Closed {
        if let Err(error) = std::process::Command::new(QUIT_COMMAND).status() {
            error!("{QUIT_COMMAND}: {error}");
        }
        self.set_frozen(false); // the quit signals are handled once the game runs again
        if self.wait_until_gone(CLOSE_TIMEOUT).await == Closed::Gone {
            return Closed::Gone;
        }
        error!(
            "the game didn't quit within {}s: killing it",
            CLOSE_TIMEOUT.as_secs()
        );
        self.kill();
        self.wait_until_gone(KILL_TIMEOUT).await
    }

    async fn wait_until_gone(&self, timeout: Duration) -> Closed {
        let deadline = Instant::now() + timeout;
        while self.running().is_some() {
            if Instant::now() > deadline {
                return Closed::Stuck;
            }
            tokio::time::sleep(GAME_POLL).await;
        }
        Closed::Gone
    }

    fn kill(&self) {
        for cgroup in self.cgroups() {
            // A missing scope: that part of the game ended.
            let _ = std::fs::write(cgroup.join("cgroup.kill"), "1");
        }
    }

    /// Which game runs in `running`'s scopes: a Steam game by the scope Steam runs it in, otherwise
    /// by the command that gamekid-game-run recorded.
    pub fn identify(&self, running: &Running) -> Game {
        if let Some(app_id) = running.scopes.iter().find_map(|scope| steam_app_id(scope)) {
            return self.steam_game(app_id, None);
        }
        if !running.is_launched_here() {
            return unknown_game();
        }
        let Ok(command) = std::fs::read(&self.command_file) else {
            return unknown_game();
        };
        let words: Vec<String> = command
            .split(|byte| *byte == 0)
            .filter(|word| !word.is_empty())
            .map(|word| String::from_utf8_lossy(word).into_owned())
            .collect();
        self.game_of_command(&words)
    }

    fn game_of_command(&self, words: &[String]) -> Game {
        let (Some(program), Some(last)) = (words.first(), words.last()) else {
            return unknown_game();
        };
        let program_name = file_name(program);
        if program_name == RETROARCH_PROCESS {
            return retroarch_game(Path::new(last));
        }
        if words.len() == 2
            && Path::new(last)
                .extension()
                .is_some_and(|extension| extension == "sh")
        {
            return self.script_game(Path::new(last));
        }
        Game {
            kind: GameKind::Other,
            id: file_name(last),
            name: display_name(&file_name(last)),
        }
    }

    /// A game that gamekid-link-roms wrote a launcher script for: "exec gamekid-steam-run APPID"
    /// or "exec gamekid-scummvm-run TARGET"; the script is named after the game's title.
    fn script_game(&self, script: &Path) -> Game {
        let title = script
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        let text = std::fs::read_to_string(script).unwrap_or_default();
        for line in text.lines() {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words.as_slice() {
                ["exec", STEAM_RUN, app_id] => {
                    return self.steam_game(app_id.to_string(), Some(title));
                }
                ["exec", SCUMMVM_RUN, target] => {
                    return Game {
                        kind: GameKind::Scummvm,
                        id: (*target).to_owned(),
                        name: title,
                    };
                }
                _ => {}
            }
        }
        Game {
            kind: GameKind::Other,
            id: file_name(&script.to_string_lossy()),
            name: title,
        }
    }

    /// A Steam game: its name from Steam's app manifest, else `fallback_name`, else its app id.
    fn steam_game(&self, app_id: String, fallback_name: Option<String>) -> Game {
        let name = steam::manifest_name(&self.steam, &app_id)
            .or(fallback_name)
            .unwrap_or_else(|| format!("Steam {app_id}"));
        Game {
            kind: GameKind::Steam,
            id: app_id,
            name,
        }
    }
}

fn unknown_game() -> Game {
    Game {
        kind: GameKind::Other,
        id: String::new(),
        name: String::new(),
    }
}

/// The Steam app id in a scope name, "app-steam-app<id>-<pid>.scope".
fn steam_app_id(scope: &str) -> Option<String> {
    let rest = scope
        .strip_prefix(STEAM_SCOPE_PREFIX)?
        .strip_suffix(SCOPE_SUFFIX)?;
    let id: String = rest.chars().take_while(char::is_ascii_digit).collect();
    (!id.is_empty()).then_some(id)
}

/// A RetroArch game by its ROM: the link in /games/roms points into the library, whose path is
/// the stable id ("Nintendo - SNES/Kirby's Dream Land 3 (USA).zip").
fn retroarch_game(rom: &Path) -> Game {
    let resolved = std::fs::canonicalize(rom).unwrap_or_else(|_| rom.to_owned());
    let id = resolved
        .strip_prefix(LIBRARY_DIR)
        .or_else(|_| rom.strip_prefix(ROMS_DIR))
        .map_or_else(
            |_| file_name(&rom.to_string_lossy()),
            |relative| relative.to_string_lossy().into_owned(),
        );
    Game {
        kind: GameKind::Retroarch,
        id,
        name: display_name(&file_name(&rom.to_string_lossy())),
    }
}

fn file_name(path: &str) -> String {
    Path::new(path).file_name().map_or_else(
        || path.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// A ROM's title as gamekid-link-roms shows it: without the " (…)" tags and the extension.
pub fn display_name(file: &str) -> String {
    let mut name = String::new();
    let mut rest = file;
    while let Some(start) = rest.find(" (") {
        let Some(length) = rest[start..].find(')') else {
            break;
        };
        name.push_str(&rest[..start]);
        rest = &rest[start + length + 1..];
    }
    name.push_str(rest);
    match name.rfind('.') {
        Some(dot) => name[..dot].to_owned(),
        None => name,
    }
}

fn process_name(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm"))
        .map(|name| name.trim().to_owned())
        .unwrap_or_default()
}

/// The newest file whose name ends with `suffix` under `directory`, modified after `since`, once
/// its size has settled; None if none appears within `SAVE_TIMEOUT`.
async fn wait_for_new_file(directory: &Path, suffix: &str, since: SystemTime) -> Option<PathBuf> {
    let deadline = Instant::now() + SAVE_TIMEOUT;
    while Instant::now() < deadline {
        let newest = files_under(directory)
            .into_iter()
            .filter(|path| path.to_string_lossy().ends_with(suffix))
            .filter_map(|path| Some((modified(&path)?, path)))
            .filter(|(time, _)| *time >= since)
            .max_by_key(|(time, _)| *time);
        if let Some((_, newest)) = newest {
            let size = std::fs::metadata(&newest)
                .map(|metadata| metadata.len())
                .ok();
            tokio::time::sleep(SAVE_SETTLE).await;
            if std::fs::metadata(&newest)
                .map(|metadata| metadata.len())
                .ok()
                == size
            {
                return Some(newest);
            }
            continue;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    error!(
        "no new *{suffix} under {} within {}s",
        directory.display(),
        SAVE_TIMEOUT.as_secs()
    );
    None
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

fn files_under(directory: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            files.extend(files_under(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// Makes a slot save state the one that RetroArch loads on the next launch (`savestate_auto_load`
/// loads NAME.state.auto; `SAVE_STATE` writes the current slot).
fn promote_retroarch_state(state: &Path) {
    let name = state
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if let Err(error) = std::fs::rename(state, state.with_file_name(format!("{name}.auto"))) {
        error!("promoting {}: {error}", state.display());
        return;
    }
    let thumbnail = state.with_file_name(format!("{name}.png"));
    if thumbnail.exists() {
        let _ = std::fs::rename(&thumbnail, state.with_file_name(format!("{name}.auto.png")));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_scope_names() {
        assert_eq!(
            steam_app_id("app-steam-app1055540-4321.scope").as_deref(),
            Some("1055540")
        );
        assert_eq!(
            steam_app_id("app-steam-app1055540.scope").as_deref(),
            Some("1055540")
        );
        assert_eq!(steam_app_id("app-steam-.scope"), None);
        assert_eq!(steam_app_id("gamekid-game.scope"), None);
    }

    #[test]
    fn rom_display_names() {
        assert_eq!(
            display_name("Kirby's Dream Land 3 (USA).zip"),
            "Kirby's Dream Land 3"
        );
        assert_eq!(
            display_name("Super Mario World 2 - Yoshi's Island (USA) (Rev 1).zip"),
            "Super Mario World 2 - Yoshi's Island"
        );
        assert_eq!(display_name("Spyro (Europe) (En,Fr).m3u"), "Spyro");
        assert_eq!(display_name("Plain"), "Plain");
    }

    fn scope_in(root: &Path) -> GameScope {
        GameScope {
            app_slice: root.join("app.slice"),
            retroarch_states: root.join("states"),
            command_file: root.join(GAME_COMMAND_FILE),
            steam: root.to_owned(),
        }
    }

    fn running_in(scopes: &[&str]) -> Running {
        Running {
            saver: Saver::Nothing,
            scopes: scopes.iter().map(|scope| (*scope).to_owned()).collect(),
        }
    }

    fn write_command(path: &Path, words: &[&str]) {
        let bytes: Vec<u8> = words
            .iter()
            .flat_map(|word| word.bytes().chain([0]))
            .collect();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn identifies_games() {
        let root = crate::test_dir("identify");
        let scope = scope_in(&root);
        let library = root.join("library/Nintendo - SNES");
        std::fs::create_dir_all(&library).unwrap();
        std::fs::create_dir_all(root.join("roms")).unwrap();
        std::fs::create_dir_all(root.join("steamapps")).unwrap();
        // RetroArch, a ROM that isn't under /games: its file name.
        let rom = root.join("roms/Some Game (USA).zip");
        std::fs::write(&rom, b"").unwrap();
        write_command(
            &scope.command_file,
            &[
                "/usr/bin/retroarch",
                "-L",
                "/core.so",
                rom.to_str().unwrap(),
            ],
        );
        let game = scope.identify(&running_in(&[GAME_SCOPE]));
        assert_eq!(
            game,
            Game {
                kind: GameKind::Retroarch,
                id: "Some Game (USA).zip".into(),
                name: "Some Game".into()
            }
        );
        // A Steam launcher script, before Steam's scope is up, and once it is (manifest name).
        let script = root.join("roms/A Hike.sh");
        std::fs::write(&script, "#!/bin/sh\nexec gamekid-steam-run 1055540\n").unwrap();
        write_command(
            &scope.command_file,
            &["/bin/bash", script.to_str().unwrap()],
        );
        let starting = scope.identify(&running_in(&[GAME_SCOPE]));
        assert_eq!(
            starting,
            Game {
                kind: GameKind::Steam,
                id: "1055540".into(),
                name: "A Hike".into()
            }
        );
        std::fs::write(
            root.join("steamapps/appmanifest_1055540.acf"),
            "\t\"name\"\t\t\"A Short Hike\"\n",
        )
        .unwrap();
        let started = scope.identify(&running_in(&[GAME_SCOPE, "app-steam-app1055540-77.scope"]));
        assert_eq!(
            started,
            Game {
                kind: GameKind::Steam,
                id: "1055540".into(),
                name: "A Short Hike".into()
            }
        );
        // A ScummVM launcher script.
        let script = root.join("roms/Fish.sh");
        std::fs::write(&script, "#!/bin/sh\nexec gamekid-scummvm-run fish-win\n").unwrap();
        write_command(
            &scope.command_file,
            &["/bin/bash", script.to_str().unwrap()],
        );
        let game = scope.identify(&running_in(&[GAME_SCOPE]));
        assert_eq!(
            game,
            Game {
                kind: GameKind::Scummvm,
                id: "fish-win".into(),
                name: "Fish".into()
            }
        );
        // A Steam game started from Steam itself.
        let game = scope.identify(&running_in(&["app-steam-app42-1.scope"]));
        assert_eq!(
            game,
            Game {
                kind: GameKind::Steam,
                id: "42".into(),
                name: "Steam 42".into()
            }
        );
    }
}
