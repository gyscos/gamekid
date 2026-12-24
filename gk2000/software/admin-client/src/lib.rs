//! A blocking client of `gamekid-admin`'s parents' API (`/api/admin/...`, see
//! `admin/ADMIN_API.md`): one method per operation, with the types of [`gamekid_admin_api`].
//!
//! [`Client::log_in`] trades the parents' password for a session token, which the client keeps in
//! memory only. The client is cheap to clone and can be used from several threads.

use std::fmt::Write;
use std::time::Duration;

use gamekid_admin_api::{
    Assignment, ConsoleList, ConsoleToken, CreatedPlayer, Credentials, Dashboard, DeviceId,
    ErrorBody, FullReport, GameEdit, GameEdits, GameList, History, NewConsole, NewPlayer,
    PlaySettings, PlayerFields, ReportList, Session, Settings, WaitState,
};
use gamekid_core::{CartridgeUid, PlayerId};
use serde::de::DeserializeOwned;
use ureq::Body;
use ureq::http::{Response, StatusCode};

/// Longest wait for an answer.
const TIMEOUT: Duration = Duration::from_secs(15);

/// Why a request failed.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("wrong password")]
    WrongPassword,
    /// The session is over (expired, logged out, or the service lost it): log in again.
    #[error("the session is over: log in again")]
    LoggedOut,
    /// The service refused the request; the message is for the parents.
    #[error("{message}")]
    Refused { refusal: Refusal, message: String },
    /// The service failed, or answered with an unexpected status.
    #[error("the service failed (HTTP {status}): {message}")]
    Service { status: u16, message: String },
    #[error("cannot reach the service: {0}")]
    Network(#[from] ureq::Error),
    /// The answer does not have the expected shape.
    #[error("unexpected answer from the service: {0}")]
    BadAnswer(String),
}

/// Why the service refused a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The input is not valid (or would make the configuration invalid).
    Invalid,
    /// No such player, console or report.
    NotFound,
    /// Someone has the cartridge already, or a console has the name already.
    Conflict,
}

/// Which play [`Client::history`] returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryQuery {
    /// How many days back, from 1 to [`gamekid_admin_api::MAX_HISTORY_DAYS`].
    pub days: u32,
    /// Only this player's play; everyone's when `None`.
    pub player: Option<PlayerId>,
}

/// A logged-in connection to the service.
#[derive(Clone)]
pub struct Client {
    agent: ureq::Agent,
    /// Without a trailing slash.
    base_url: String,
    /// `Bearer <token>`.
    authorization: String,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

/// HTTP(S) with the system's trusted certificates.
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .timeout_global(Some(TIMEOUT))
        .http_status_as_error(false)
        .tls_config(tls)
        .build()
        .new_agent()
}

/// `text` as one URL path segment.
fn segment(text: &str) -> String {
    text.bytes()
        .fold(String::with_capacity(text.len()), |mut encoded, byte| {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
                encoded.push(char::from(byte));
            } else {
                write!(encoded, "%{byte:02X}").expect("writing to a String works");
            }
            encoded
        })
}

/// The response if its status is a success, else the error that it reports.
fn check(mut response: Response<Body>) -> Result<Response<Body>, Error> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }
    let text = response.body_mut().read_to_string().unwrap_or_default();
    let message = serde_json::from_str::<ErrorBody>(&text).map_or(text, |body| body.error);
    let refused = |refusal| Error::Refused {
        refusal,
        message: message.clone(),
    };
    Err(match status {
        StatusCode::UNAUTHORIZED => Error::LoggedOut,
        StatusCode::NOT_FOUND => refused(Refusal::NotFound),
        StatusCode::CONFLICT => refused(Refusal::Conflict),
        status if status.is_client_error() => refused(Refusal::Invalid),
        status => Error::Service {
            status: status.as_u16(),
            message,
        },
    })
}

fn json<T: DeserializeOwned>(response: Response<Body>) -> Result<T, Error> {
    check(response)?
        .body_mut()
        .read_json()
        .map_err(|error| Error::BadAnswer(error.to_string()))
}

fn empty(response: Response<Body>) -> Result<(), Error> {
    check(response).map(drop)
}

impl Client {
    /// Logs in to the service at `base_url` (`https://gamekid.example.org`) with the parents'
    /// password.
    pub fn log_in(base_url: &str, password: &str) -> Result<Self, Error> {
        let agent = agent();
        let base_url = base_url.trim_end_matches('/').to_owned();
        let credentials = Credentials {
            password: password.to_owned(),
        };
        let response = agent
            .post(format!("{base_url}/api/admin/login"))
            .send_json(&credentials)?;
        let session: Session = json(response).map_err(|error| match error {
            Error::LoggedOut => Error::WrongPassword,
            error => error,
        })?;
        Ok(Self {
            agent,
            base_url,
            authorization: format!("Bearer {}", session.token),
        })
    }

    /// The service's base URL, without a trailing slash.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    fn url(&self, path: &str) -> String {
        format!("{}/api/admin/{path}", self.base_url)
    }

    fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, Error> {
        json(
            self.agent
                .get(self.url(path))
                .header("Authorization", &self.authorization)
                .call()?,
        )
    }

    fn post_empty(&self, path: &str) -> Result<Response<Body>, Error> {
        Ok(self
            .agent
            .post(self.url(path))
            .header("Authorization", &self.authorization)
            .send_empty()?)
    }

    fn post_json(&self, path: &str, body: &impl serde::Serialize) -> Result<Response<Body>, Error> {
        Ok(self
            .agent
            .post(self.url(path))
            .header("Authorization", &self.authorization)
            .send_json(body)?)
    }

    fn put(&self, path: &str, body: &impl serde::Serialize) -> Result<(), Error> {
        empty(
            self.agent
                .put(self.url(path))
                .header("Authorization", &self.authorization)
                .send_json(body)?,
        )
    }

    fn delete(&self, path: &str) -> Result<(), Error> {
        empty(
            self.agent
                .delete(self.url(path))
                .header("Authorization", &self.authorization)
                .call()?,
        )
    }

    /// Ends the session on the service; clones of this client can no longer be used either.
    pub fn log_out(self) -> Result<(), Error> {
        empty(self.post_empty("logout")?)
    }

    pub fn dashboard(&self) -> Result<Dashboard, Error> {
        self.get("dashboard")
    }

    /// Creates a player; returns their id.
    pub fn create_player(&self, new: &NewPlayer) -> Result<PlayerId, Error> {
        let created: CreatedPlayer = json(self.post_json("players", new)?)?;
        Ok(created.id)
    }

    pub fn update_player(&self, id: &PlayerId, fields: &PlayerFields) -> Result<(), Error> {
        self.put(&format!("players/{}", segment(id.as_str())), fields)
    }

    /// Removes the player (their play stays in the history) and frees their cartridges.
    pub fn remove_player(&self, id: &PlayerId) -> Result<(), Error> {
        self.delete(&format!("players/{}", segment(id.as_str())))
    }

    /// Forgives the player's play until now.
    pub fn reset_day(&self, id: &PlayerId) -> Result<(), Error> {
        empty(self.post_empty(&format!("players/{}/reset", segment(id.as_str())))?)
    }

    /// Makes the player wait for the next unknown cartridge that a console reads (replacing any
    /// other wait).
    pub fn start_wait(&self, id: &PlayerId) -> Result<WaitState, Error> {
        json(self.post_empty(&format!("players/{}/wait", segment(id.as_str())))?)
    }

    /// The latest wait, over or not.
    pub fn wait(&self) -> Result<Option<WaitState>, Error> {
        self.get("wait")
    }

    pub fn stop_wait(&self) -> Result<(), Error> {
        self.delete("wait")
    }

    /// Gives the cartridge `uid` (normalized, see [`gamekid_admin_api::normalize_uid`]) to
    /// `player`.
    pub fn assign_cartridge(&self, uid: &CartridgeUid, player: &PlayerId) -> Result<(), Error> {
        let assignment = Assignment {
            uid: uid.clone(),
            player_id: player.clone(),
        };
        empty(self.post_json("cartridges", &assignment)?)
    }

    /// Takes the cartridge away from its player.
    pub fn unassign_cartridge(&self, uid: &CartridgeUid) -> Result<(), Error> {
        self.delete(&format!("cartridges/{}", segment(uid.as_str())))
    }

    /// Every console's games, and which are enabled.
    pub fn games(&self) -> Result<GameList, Error> {
        self.get("games")
    }

    /// Makes all the edits, or none if the service refuses one.
    pub fn edit_games(&self, edits: Vec<GameEdit>) -> Result<(), Error> {
        self.put("games", &GameEdits { games: edits })
    }

    pub fn consoles(&self) -> Result<ConsoleList, Error> {
        self.get("consoles")
    }

    /// Adds a console; returns its token, which the service shows only this once.
    pub fn create_console(&self, name: &str) -> Result<ConsoleToken, Error> {
        let new = NewConsole {
            name: name.to_owned(),
        };
        json(self.post_json("consoles", &new)?)
    }

    /// Replaces the console's token; returns the new one, which the service shows only this
    /// once.
    pub fn renew_token(&self, id: &DeviceId) -> Result<ConsoleToken, Error> {
        json(self.post_empty(&format!("consoles/{}/token", segment(&id.0)))?)
    }

    /// Revokes the console's token: it can no longer connect.
    pub fn revoke_console(&self, id: &DeviceId) -> Result<(), Error> {
        self.delete(&format!("consoles/{}/token", segment(&id.0)))
    }

    pub fn history(&self, query: &HistoryQuery) -> Result<History, Error> {
        let mut request = self
            .agent
            .get(self.url("history"))
            .header("Authorization", &self.authorization)
            .query("days", query.days.to_string());
        if let Some(player) = &query.player {
            request = request.query("player", player.as_str());
        }
        json(request.call()?)
    }

    pub fn reports(&self) -> Result<ReportList, Error> {
        self.get("reports")
    }

    pub fn report(&self, id: i64) -> Result<FullReport, Error> {
        self.get(&format!("reports/{id}"))
    }

    pub fn settings(&self) -> Result<Settings, Error> {
        self.get("settings")
    }

    pub fn update_settings(&self, settings: &PlaySettings) -> Result<(), Error> {
        self.put("settings", settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segments_are_encoded() {
        assert_eq!(segment("p_3f9c2a71"), "p_3f9c2a71");
        assert_eq!(segment("../a b"), "..%2Fa%20b");
    }
}
