//! Test harness: the app on an in-memory database, with a settable clock and a fake MQTT broker.

#![allow(dead_code, reason = "each test file uses a part of the harness")]

use std::sync::{Arc, Mutex};

use argon2::password_hash::{PasswordHasher, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use axum::body::Body;
use axum::http::{Method, Request, Response, StatusCode, header};
use gamekid_admin::app::{App, Clock, Options};
use gamekid_admin::delivery::{Delivery, MqttDelivery};
use gamekid_admin::ha::{Message, Publish, PublishError};
use gamekid_admin::report::Schedule;
use gamekid_admin::store::{NewToken, PlayerFields, Store};
use gamekid_admin_api::Session;
use gamekid_core::{Caps, CartridgeUid, Game, GameKind, Play, PlayerId, Segment, SegmentsRequest};
use http_body_util::BodyExt;
use tower::ServiceExt;

pub const PASSWORD: &str = "test password";
/// 2027-01-11 15:00 EST, a Monday.
pub const MONDAY_15H: f64 = 1_799_697_600.0;
pub const MINUTE: f64 = 60.0;
pub const HOUR: f64 = 3600.0;
pub const DAY: f64 = 86400.0;

/// Records what is published.
#[derive(Default)]
pub struct FakeBroker {
    pub messages: Mutex<Vec<Message>>,
}

impl FakeBroker {
    pub fn take(&self) -> Vec<Message> {
        std::mem::take(&mut self.messages.lock().unwrap())
    }
}

impl Publish for FakeBroker {
    fn publish(&self, message: Message) -> Result<(), PublishError> {
        self.messages.lock().unwrap().push(message);
        Ok(())
    }
}

pub struct Harness {
    pub app: Arc<App>,
    pub broker: Arc<FakeBroker>,
    now: Arc<Mutex<f64>>,
}

/// A cheap argon2 hash (tests only).
fn quick_hash(password: &str) -> String {
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, Params::new(64, 1, 1, None).unwrap());
    let salt = SaltString::encode_b64(b"fixed test salt!").unwrap();
    argon2.hash_password(password.as_bytes(), &salt).unwrap().to_string()
}

impl Harness {
    /// The service created at `now`, publishing to a fake broker.
    pub fn new(now: f64) -> Self {
        let now = Arc::new(Mutex::new(now));
        let clock_now = now.clone();
        let clock: Clock = Arc::new(move || *clock_now.lock().unwrap());
        let broker = Arc::new(FakeBroker::default());
        let options = Options {
            public_url: "https://gamekid.example".to_owned(),
            password_hash: quick_hash(PASSWORD),
            report_schedule: "sun 20:00".parse::<Schedule>().unwrap(),
        };
        let store = Store::open_in_memory(clock()).unwrap();
        let delivery: Arc<dyn Delivery> = Arc::new(MqttDelivery::new(broker.clone()));
        let app = Arc::new(App::new(store, clock, options, Some(broker.clone()), Some(delivery)));
        Self { app, broker, now }
    }

    pub fn now(&self) -> f64 {
        *self.now.lock().unwrap()
    }

    pub fn set_now(&self, now: f64) {
        *self.now.lock().unwrap() = now;
    }

    pub fn add_player(&self, name: &str, caps: Option<Caps>, cartridge: &str) -> PlayerId {
        let mut store = self.app.store();
        let fields = PlayerFields { name: name.to_owned(), colour: [10, 20, 30], caps };
        let id = store.create_player(&fields, self.now()).unwrap();
        store.assign_cartridge(&CartridgeUid(cartridge.to_owned()), &id).unwrap();
        id
    }

    /// A parent (unlimited, cartridge `c0c0`) and a kid (30/60/20, cartridge `a1a1`).
    pub fn family(&self) -> Family {
        let parent = self.add_player("Parent", None, "c0c0");
        let kid = self.add_player("Kid", Some(Caps { session_min: 30, daily_min: 60, wait_min: 20 }), "a1a1");
        Family { parent, kid }
    }

    pub fn add_console(&self, name: &str) -> NewToken {
        self.app.store().create_device(name, self.now()).unwrap()
    }

    pub async fn send(&self, request: Request<Body>) -> Response<Body> {
        gamekid_admin::router(self.app.clone()).oneshot(request).await.unwrap()
    }

    /// Logs in; returns the cookie header value and the CSRF token.
    pub async fn login(&self) -> Login {
        let response = self
            .send(
                Request::post("/login")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!("password={}", PASSWORD.replace(' ', "+"))))
                    .unwrap(),
            )
            .await;
        assert_eq!(response.status(), 303, "login");
        let set_cookie = response.headers()[header::SET_COOKIE].to_str().unwrap();
        let cookie = set_cookie.split(';').next().unwrap().to_owned();
        let page = body_text(self.send(Request::get("/").header(header::COOKIE, &cookie).body(Body::empty()).unwrap()).await).await;
        let csrf = page.split("name=\"csrf\" value=\"").nth(1).unwrap().split('"').next().unwrap().to_owned();
        Login { cookie, csrf }
    }
}

impl Harness {
    /// Logs in through the JSON API.
    pub async fn api_login(&self) -> ApiLogin {
        let response = self.send(anonymous_json(Method::POST, "/api/admin/login", &serde_json::json!({"password": PASSWORD}))).await;
        assert_eq!(response.status(), 200, "API login");
        let session: Session = body_json(response).await;
        ApiLogin { token: session.token }
    }

    /// Sends `request` to the console API as the console with `token`; returns the status.
    pub async fn console_sends(&self, token: &str, request: &SegmentsRequest) -> StatusCode {
        let request = Request::post("/api/device/segments")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_string(request).unwrap()))
            .unwrap();
        self.send(request).await.status()
    }
}

/// A request with `body` as JSON, without credentials.
pub fn anonymous_json(method: Method, path: &str, body: &impl serde::Serialize) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_string(body).unwrap()))
        .unwrap()
}

/// A parent logged in through the JSON API, with their session token.
pub struct ApiLogin {
    pub token: String,
}

impl ApiLogin {
    fn builder(&self, method: Method, path: &str) -> axum::http::request::Builder {
        Request::builder().method(method).uri(path).header(header::AUTHORIZATION, format!("Bearer {}", self.token))
    }

    /// A request without a body.
    pub fn call(&self, method: Method, path: &str) -> Request<Body> {
        self.builder(method, path).body(Body::empty()).unwrap()
    }

    /// A request with `body` as JSON.
    pub fn send(&self, method: Method, path: &str, body: &impl serde::Serialize) -> Request<Body> {
        self.builder(method, path)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_string(body).unwrap()))
            .unwrap()
    }
}

pub struct Family {
    pub parent: PlayerId,
    pub kid: PlayerId,
}

pub struct Login {
    pub cookie: String,
    pub csrf: String,
}

impl Login {
    pub fn get(&self, path: &str) -> Request<Body> {
        Request::get(path).header(header::COOKIE, &self.cookie).body(Body::empty()).unwrap()
    }

    /// A form post with the CSRF token; `form` is already url-encoded.
    pub fn post(&self, path: &str, form: &str) -> Request<Body> {
        let body = if form.is_empty() { format!("csrf={}", self.csrf) } else { format!("csrf={}&{form}", self.csrf) };
        Request::post(path)
            .header(header::COOKIE, &self.cookie)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap()
    }
}

pub async fn body_text(response: Response<Body>) -> String {
    String::from_utf8(response.into_body().collect().await.unwrap().to_bytes().to_vec()).unwrap()
}

pub async fn body_json<T: serde::de::DeserializeOwned>(response: Response<Body>) -> T {
    serde_json::from_str(&body_text(response).await).unwrap()
}

pub fn play(player: &PlayerId, start: f64, minutes: f64) -> Play {
    Play {
        player_id: player.clone(),
        start,
        end: start + minutes * MINUTE,
        played_s: minutes * MINUTE,
        is_open: false,
        game: Game { kind: GameKind::Retroarch, id: "snes/test.sfc".to_owned(), name: "Test Game".to_owned() },
    }
}

pub fn segment(seq: u64, play: Play) -> Segment {
    Segment { seq, play }
}
