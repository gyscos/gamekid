//! The service's shared state and what happens after a change: long-polls wake up, Home Assistant
//! gets the new state, reports are amended.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use gamekid_admin_api::{FirstCartridge, HistoryDay, HistoryPlay, PlayerFields, PlayerState, Session};
use gamekid_core::{CartridgeUid, Play, PlayDays, PlayerId, Problem, standing};
use tokio::sync::watch;

use crate::auth;
use crate::delivery::Delivery;
use crate::ha::{self, Command, Publish};
use crate::report::Schedule;
use crate::store::{DeviceId, DeviceRow, EditError, Sighting, Store, WaitState};

pub use gamekid_admin_api::SKEW_WARNING_S;

/// Seconds since the epoch, now. Injected so tests can move time.
pub type Clock = Arc<dyn Fn() -> f64 + Send + Sync>;

/// A console counts as playing for a player while its last status (sent every 30 s during play)
/// is at most this old.
pub const PLAYING_FRESH_S: f64 = 90.0;
/// How far back play is read to compute standings: a day plus the longest wait, with margin.
const STANDING_LOOKBACK_S: f64 = 3.0 * 86400.0;
/// Delay after a wrong password.
const LOGIN_FAILURE_DELAY: Duration = Duration::from_secs(1);

pub fn system_clock() -> Clock {
    Arc::new(|| {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("clock after 1970").as_secs_f64()
    })
}

/// Settings from the environment.
#[derive(Debug, Clone)]
pub struct Options {
    /// Base URL of the admin page as the parents reach it, without a trailing slash.
    pub public_url: String,
    /// PHC string (argon2).
    pub password_hash: String,
    pub report_schedule: Schedule,
}

impl Options {
    /// Cookies are `Secure` when the page is served over HTTPS.
    pub fn is_https(&self) -> bool {
        self.public_url.starts_with("https://")
    }
}

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error(transparent)]
    Db(#[from] rusqlite::Error),
    #[error(transparent)]
    Core(#[from] gamekid_core::Error),
}

/// What the service knows now, for the admin page and Home Assistant.
#[derive(Debug, Clone)]
pub struct Overview {
    pub now: f64,
    pub days: PlayDays,
    pub players: Vec<PlayerState>,
    pub devices: Vec<DeviceRow>,
    pub problems: Vec<Problem>,
}

impl Overview {
    /// Unknown cartridges that consoles reported and that still belong to nobody, latest first.
    pub fn unknown_cartridges(&self) -> Vec<UnknownSighting<'_>> {
        let assigned: HashSet<&CartridgeUid> = self.players.iter().flat_map(|view| &view.player.cartridges).collect();
        let mut sightings: Vec<UnknownSighting<'_>> = self
            .devices
            .iter()
            .filter_map(|device| device.unknown.as_ref().map(|sighting| UnknownSighting { device, sighting }))
            .filter(|unknown| !assigned.contains(&unknown.sighting.uid))
            .collect();
        sightings.sort_by(|a, b| b.sighting.received_at.total_cmp(&a.sighting.received_at));
        sightings
    }
}

/// A cartridge that a console read and that belongs to nobody.
#[derive(Debug, Clone, Copy)]
pub struct UnknownSighting<'a> {
    pub device: &'a DeviceRow,
    pub sighting: &'a Sighting,
}

impl UnknownSighting<'_> {
    /// When the console read the cartridge, on the service's clock.
    pub fn seen_at(&self) -> f64 {
        self.sighting.seen_at - self.device.skew_s.unwrap_or(0.0)
    }
}

/// What a login attempt did.
#[derive(Debug, Clone, PartialEq)]
pub enum Login {
    /// The password is right: a new session, whose token is the cookie value or bearer token.
    Opened(Session),
    Refused,
}

/// What changed, for the listeners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// Players, cartridges, caps or settings.
    Configuration,
    /// Play or a console's status.
    Play,
}

pub struct App {
    store: Mutex<Store>,
    clock: Clock,
    pub options: Options,
    /// Bumped after every change; long-polls wait on it.
    changes: watch::Sender<u64>,
    home_assistant: Option<Arc<dyn Publish>>,
    pub delivery: Option<Arc<dyn Delivery>>,
    /// Serializes login attempts (with a delay after a failure).
    login_lock: tokio::sync::Mutex<()>,
}

impl App {
    /// `home_assistant`: where to publish the Home Assistant entities, if enabled.
    pub fn new(
        store: Store,
        clock: Clock,
        options: Options,
        home_assistant: Option<Arc<dyn Publish>>,
        delivery: Option<Arc<dyn Delivery>>,
    ) -> Self {
        Self {
            store: Mutex::new(store),
            clock,
            options,
            changes: watch::Sender::new(0),
            home_assistant,
            delivery,
            login_lock: tokio::sync::Mutex::new(()),
        }
    }

    pub fn now(&self) -> f64 {
        (self.clock)()
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().expect("no panic while holding the store")
    }

    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.changes.subscribe()
    }

    /// Tells the listeners: wakes long-polls and updates Home Assistant.
    pub fn changed(&self, change: Change) {
        self.changes.send_modify(|count| *count += 1);
        if change == Change::Configuration {
            self.announce();
        } else {
            self.publish_states();
        }
    }

    pub fn overview(&self) -> Result<Overview, AppError> {
        let now = self.now();
        let store = self.store();
        let configuration = store.configuration()?;
        let days = PlayDays::new(configuration.day_start, &configuration.timezone)?;
        let plays: Vec<Play> = store.plays_ending_after(now - STANDING_LOOKBACK_S)?.into_iter().map(|stored| stored.play).collect();
        let play_refs: Vec<&Play> = plays.iter().collect();
        let devices = store.devices()?;
        drop(store);
        let problems = configuration.problems();
        let players = configuration
            .players
            .into_iter()
            .map(|player| {
                let standing = standing(&player, &play_refs, &days, now);
                let playing_on = devices
                    .iter()
                    .find(|device| {
                        device.status_at.is_some_and(|at| now - at <= PLAYING_FRESH_S)
                            && device.status.as_ref().and_then(|status| status.playing.as_ref()) == Some(&player.id)
                    })
                    .map(|device| device.name.clone());
                PlayerState { player, standing, playing_on }
            })
            .collect();
        Ok(Overview { now, days, players, devices, problems })
    }

    /// Checks the parents' password (one attempt at a time, slowed down after a failure) and opens a
    /// session.
    pub async fn log_in(&self, password: String) -> Result<Login, AppError> {
        let _serialized = self.login_lock.lock().await;
        let hash = self.options.password_hash.clone();
        let is_password = tokio::task::spawn_blocking(move || auth::is_password(&password, &hash))
            .await
            .expect("the password check does not panic");
        if !is_password {
            tokio::time::sleep(LOGIN_FAILURE_DELAY).await;
            return Ok(Login::Refused);
        }
        let now = self.now();
        let expires_at = now + auth::SESSION_S as f64;
        let store = self.store();
        store.delete_expired_web_sessions(now)?;
        let token = store.create_web_session(expires_at)?;
        Ok(Login::Opened(Session { token, expires_at }))
    }

    /// The latest wait for a new cartridge, as it stands now.
    pub fn wait_state(&self) -> rusqlite::Result<Option<WaitState>> {
        let now = self.now();
        Ok(self.store().wait()?.map(|wait| wait.state(now)))
    }

    /// Play that started in `from..until`, by play day (latest first), of `player` or everyone.
    pub fn history(&self, from: f64, until: f64, player: Option<&PlayerId>) -> Result<Vec<HistoryDay>, AppError> {
        let (plays, names, devices, settings) = {
            let store = self.store();
            (store.plays_starting_in(from, until)?, store.player_names()?, store.devices()?, store.settings()?)
        };
        let days = PlayDays::new(settings.day_start, &settings.timezone)?;
        let consoles: HashMap<&DeviceId, &str> = devices.iter().map(|device| (&device.id, device.name.as_str())).collect();
        let mut history: Vec<HistoryDay> = Vec::new();
        for stored in plays.into_iter().rev().filter(|stored| player.is_none_or(|player| &stored.play.player_id == player)) {
            let day = days.day_of(stored.play.start);
            if history.last().is_none_or(|group| group.day != day) {
                history.push(HistoryDay { day, played_s: 0.0, plays: Vec::new() });
            }
            let group = history.last_mut().expect("just pushed");
            group.played_s += stored.play.played_s;
            group.plays.push(HistoryPlay {
                player: names.get(&stored.play.player_id).cloned().unwrap_or_else(|| stored.play.player_id.0.clone()),
                console: consoles.get(&stored.device_id).map_or_else(|| stored.device_id.0.clone(), |name| (*name).to_owned()),
                device_id: stored.device_id,
                play: stored.play,
            });
        }
        Ok(history)
    }

    /// Creates a player with their first cartridge, or waiting for it; returns their id.
    pub fn create_player(&self, fields: &PlayerFields, cartridge: &FirstCartridge) -> Result<PlayerId, EditError> {
        let now = self.now();
        let id = {
            let mut store = self.store();
            match cartridge {
                FirstCartridge::Later => store.create_player(fields, now)?,
                FirstCartridge::Uid(uid) => store.create_player_with_cartridge(fields, uid, now)?,
                FirstCartridge::Next => {
                    let id = store.create_player(fields, now)?;
                    store.start_wait(&id, now)?;
                    id
                }
            }
        };
        self.changed(Change::Configuration);
        Ok(id)
    }

    /// Publishes every entity's discovery and state to Home Assistant, and clears removed players'.
    pub fn announce(&self) {
        let Some(publisher) = &self.home_assistant else { return };
        let removed = match self.store().removed_players() {
            Ok(removed) => removed,
            Err(error) => return tracing::error!("reading removed players: {error}"),
        };
        let messages = removed.iter().flat_map(ha::player_removal);
        let Some(overview) = self.ha_overview() else { return };
        let discovery = overview
            .players
            .iter()
            .flat_map(|view| ha::player_discovery(&view.player))
            .chain(overview.devices.iter().map(ha::device_discovery));
        send(publisher.as_ref(), messages.chain(discovery).chain(state_messages(&overview)));
    }

    /// Publishes every player's and console's state to Home Assistant.
    pub fn publish_states(&self) {
        let Some(publisher) = &self.home_assistant else { return };
        let Some(overview) = self.ha_overview() else { return };
        send(publisher.as_ref(), state_messages(&overview));
    }

    fn ha_overview(&self) -> Option<Overview> {
        self.overview().inspect_err(|error| tracing::error!("computing standings: {error}")).ok()
    }

    /// Carries out a Home Assistant command.
    pub fn handle_command(&self, command: &Command) {
        let now = self.now();
        let result = match command {
            Command::SetCap { player, cap, minutes } => self.store().set_cap(player, *cap, *minutes),
            Command::ResetDay { player } => self.store().reset_day(player, now),
            Command::HomeAssistantOnline => {
                self.announce();
                return;
            }
        };
        match result {
            Ok(()) => self.changed(Change::Configuration),
            Err(error) => {
                tracing::warn!("Home Assistant command {command:?} refused: {error}");
                // Puts Home Assistant's number back to the stored value.
                self.publish_states();
            }
        }
    }

    /// Removes a player and their Home Assistant entities.
    pub fn remove_player(&self, player: &PlayerId) -> Result<(), EditError> {
        self.store().remove_player(player, self.now())?;
        if let Some(publisher) = &self.home_assistant {
            send(publisher.as_ref(), ha::player_removal(player).into_iter());
        }
        self.changed(Change::Configuration);
        Ok(())
    }

    /// The device a console token belongs to, recording the contact.
    pub fn authenticate_device(&self, token: &str, device_time: Option<f64>) -> Result<Option<DeviceId>, AppError> {
        let now = self.now();
        let store = self.store();
        let Some(device) = store.device_for_token(token)? else { return Ok(None) };
        store.record_contact(&device, now, device_time)?;
        Ok(Some(device))
    }
}

fn state_messages(overview: &Overview) -> impl Iterator<Item = ha::Message> + '_ {
    overview
        .players
        .iter()
        .flat_map(|view| ha::player_state(&view.player, &view.standing, view.playing_on.is_some()))
        .chain(overview.devices.iter().map(ha::device_state))
}

fn send(publisher: &dyn Publish, messages: impl Iterator<Item = ha::Message>) {
    for message in messages {
        if let Err(error) = publisher.publish(message) {
            tracing::warn!("{error}");
        }
    }
}
