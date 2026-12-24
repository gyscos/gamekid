//! ES-DE's list of games, as the timekeeper changes it for a player.
//!
//! ES-DE reads its list only when it starts. So the timekeeper writes the list that it wants
//! ([`EsDe::wanted_file`]), and ES-DE restarts: gamekid-frontend then has gamekid-link-roms make
//! the folder match the list while ES-DE is stopped, and says which list that was ("shown"), then
//! that ES-DE has drawn it ("ready"). gamekid-game-run restarts ES-DE in the same way after a game,
//! if the list changed while the game ran.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use gamekid_core::GameKey;
use log::{error, warn};
use tokio::time::Instant;

use crate::lockscreen::KioskUser;
use crate::shelf::{Enabled, PLACEHOLDER_FILE, Shelf, ShelfGame, replace_file};

/// How long a login waits for ES-DE.
const RESTART_TIMEOUT: Duration = Duration::from_secs(10);
const RESTART_POLL: Duration = Duration::from_millis(50);
/// Between two runs of `RESTART_COMMAND`: ES-DE can start with the former list just before the
/// new one is written.
const RESTART_RETRY: Duration = Duration::from_secs(1);
const RESTART_COMMAND: &str = "/usr/local/bin/gamekid-menu-restart";
const FETCH_MEDIA_UNIT: &str = "gamekid-fetch-media.service";
/// In the kiosk user's runtime dir.
const READY_FILE: &str = "gamekid-menu/ready";

/// Files of `/games/roms/all`: what ES-DE shows. Never empty (ES-DE doesn't start without a game).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuList(BTreeSet<String>);

impl MenuList {
    pub fn new<'a>(games: impl IntoIterator<Item = &'a ShelfGame>) -> Self {
        let files: BTreeSet<String> = games
            .into_iter()
            .flat_map(|game| &game.files)
            // The lists are files with one name per line.
            .filter(|file| !file.contains('\n'))
            .cloned()
            .collect();
        if files.is_empty() {
            return Self([PLACEHOLDER_FILE.to_owned()].into());
        }
        Self(files)
    }

    fn text(&self) -> String {
        self.0
            .iter()
            .fold(String::new(), |text, file| text + file + "\n")
    }

    /// `None` for an empty text: no list.
    fn from_text(text: &str) -> Option<Self> {
        let files: BTreeSet<String> = text.lines().map(ToOwned::to_owned).collect();
        (!files.is_empty()).then_some(Self(files))
    }

    #[cfg(test)]
    pub fn files(&self) -> Vec<&str> {
        self.0.iter().map(String::as_str).collect()
    }
}

/// What came of a restart of ES-DE.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restarted {
    /// It shows the wanted list.
    Ready,
    /// It isn't ready yet after `RESTART_TIMEOUT`.
    Late,
    /// Another list is wanted meanwhile.
    Superseded,
}

/// ES-DE, as the timekeeper drives it (`EsDe`; a fake in tests).
pub trait Menu {
    /// Prepares the enabled games (`None`: those of `games.conf`), and returns those that this
    /// console has.
    fn restock(&self, enabled: Option<&[GameKey]>) -> Vec<ShelfGame>;
    /// The list that ES-DE shows from its next start on.
    fn wanted(&self) -> Option<MenuList>;
    fn want(&self, list: &MenuList);
    /// Whether ES-DE shows `list`: not before it has drawn it.
    fn is_ready(&self, list: &MenuList) -> bool;
    /// Whether the lock screen covers ES-DE: the splash, which would come over the lock screen,
    /// then doesn't cover its restarts.
    fn set_covered(&self, is_covered: bool);
    /// Has ES-DE show `list`, the wanted one, and waits until it does: restarts ES-DE, unless it
    /// starts with that list already.
    async fn restart(&self, list: &MenuList) -> Restarted;
}

pub struct EsDe {
    shelf: Shelf,
    user: KioskUser,
    wanted_file: PathBuf,
    /// Exists while the lock screen covers ES-DE.
    cover_file: PathBuf,
}

impl EsDe {
    pub fn new(shelf: Shelf, user: KioskUser, wanted_file: PathBuf, cover_file: PathBuf) -> Self {
        let menu = Self {
            shelf,
            user,
            wanted_file,
            cover_file,
        };
        menu.set_covered(false); // left by a crash
        menu
    }

    /// The list that ES-DE shows, written by gamekid-frontend. Missing while ES-DE starts.
    fn ready_file(&self) -> PathBuf {
        self.user.runtime_dir.join(READY_FILE)
    }

    fn start_restart(&self) -> Option<Child> {
        Command::new("runuser")
            .args(["-u", &self.user.name, "--", "env", "DISPLAY=:0"])
            .arg(format!(
                "XDG_RUNTIME_DIR={}",
                self.user.runtime_dir.display()
            ))
            .arg(RESTART_COMMAND)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|error| error!("{RESTART_COMMAND}: {error}"))
            .ok()
    }
}

fn read_list(path: &Path) -> Option<MenuList> {
    MenuList::from_text(&std::fs::read_to_string(path).ok()?)
}

fn fetch_media() {
    // Again from the start if it runs: the list of games changed.
    let status = Command::new("systemctl")
        .args(["restart", "--no-block", FETCH_MEDIA_UNIT])
        .status();
    match status {
        Ok(status) if status.success() => {}
        Ok(status) => warn!("{FETCH_MEDIA_UNIT}: systemctl: {status}"),
        Err(error) => warn!("systemctl: {error}"),
    }
}

impl Menu for EsDe {
    fn restock(&self, enabled: Option<&[GameKey]>) -> Vec<ShelfGame> {
        let stock = self.shelf.restock(enabled);
        if stock.enabled == Enabled::Changed {
            fetch_media();
        }
        stock.games
    }

    fn wanted(&self) -> Option<MenuList> {
        read_list(&self.wanted_file)
    }

    fn want(&self, list: &MenuList) {
        if self.wanted().as_ref() == Some(list) {
            return;
        }
        if let Err(error) = replace_file(&self.wanted_file, &list.text()) {
            error!("{}: {error}", self.wanted_file.display());
        }
    }

    fn is_ready(&self, list: &MenuList) -> bool {
        read_list(&self.ready_file()).as_ref() == Some(list)
    }

    fn set_covered(&self, is_covered: bool) {
        let result = if is_covered {
            std::fs::write(&self.cover_file, "")
        } else {
            match std::fs::remove_file(&self.cover_file) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
                result => result,
            }
        };
        if let Err(error) = result {
            error!("{}: {error}", self.cover_file.display());
        }
    }

    async fn restart(&self, list: &MenuList) -> Restarted {
        let deadline = Instant::now() + RESTART_TIMEOUT;
        let mut command: Option<Child> = None;
        let mut retry_at = Instant::now();
        while Instant::now() < deadline {
            if self.is_ready(list) {
                return Restarted::Ready;
            }
            // Going on could stop ES-DE under a game that the next player started.
            if self.wanted().as_ref() != Some(list) {
                return Restarted::Superseded;
            }
            let is_running = command
                .as_mut()
                .is_some_and(|child| matches!(child.try_wait(), Ok(None)));
            if !is_running && Instant::now() >= retry_at {
                command = self.start_restart();
                retry_at = Instant::now() + RESTART_RETRY;
            }
            tokio::time::sleep(RESTART_POLL).await;
        }
        Restarted::Late
    }
}

#[cfg(test)]
mod tests {
    use gamekid_core::GameKind;

    use super::*;
    use crate::catalog::Sources;
    use crate::test_dir;

    #[test]
    fn a_list_is_a_file_of_names() {
        let game = |files: &[&str]| ShelfGame {
            key: GameKey {
                kind: GameKind::Retroarch,
                id: files[0].into(),
            },
            files: files.iter().map(|file| (*file).to_owned()).collect(),
        };
        let list = MenuList::new(&[game(&["Two.m3u", "Two (Disc 1).chd"]), game(&["A.zip"])]);
        assert_eq!(list.text(), "A.zip\nTwo (Disc 1).chd\nTwo.m3u\n");
        assert_eq!(MenuList::from_text(&list.text()), Some(list));
        assert_eq!(MenuList::from_text(""), None);
        assert_eq!(MenuList::new(&[]).files(), [PLACEHOLDER_FILE]);
    }

    #[tokio::test]
    async fn a_restart_gives_up_for_a_newer_list() {
        let root = test_dir("menu-superseded");
        let folder = |name: &str| root.join(name);
        let shelf = Shelf {
            sources: Sources {
                library: folder("library"),
                systems: folder("systems.toml"),
                scummvm_ini: folder("scummvm.ini"),
                steam: folder("Steam"),
            },
            games_conf: folder("games.conf"),
            all: folder("all"),
            shown: folder("games"),
            shown_owner: 0,
            enabled_file: folder("enabled.json"),
        };
        let user = KioskUser {
            name: "nobody".into(),
            runtime_dir: root.clone(),
        };
        let menu = EsDe::new(shelf, user, folder("wanted"), folder("cover"));
        let list = |file: &str| MenuList::from_text(file).unwrap();
        menu.want(&list("B.zip"));
        // At once, and before it asks ES-DE to stop.
        assert_eq!(menu.restart(&list("A.zip")).await, Restarted::Superseded);
    }
}
