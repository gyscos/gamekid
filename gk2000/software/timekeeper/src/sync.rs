//! The link to the service (admin/PROTOCOL.md): the configuration long-poll and the segment
//! upload (with the catalog of games), over HTTPS, each in a thread of its own so that a slow network
//! never holds the console.

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use gamekid_core::{Catalog, SegmentsRequest, SegmentsResponse};
use log::{info, warn};
use serde::Serialize;

use crate::clock::Clock;
use crate::config::AdminConfig;
use crate::store::SentVersion;

/// How long the service may hold a config request (it holds at most 60 s).
pub const CONFIG_WAIT_S: u32 = 60;
/// Beyond the wait, for the request itself.
const REQUEST_MARGIN: Duration = Duration::from_secs(20);
/// Between uploads (re-sends of the open segment, heartbeats) when nothing hurries one.
pub const UPLOAD_INTERVAL: Duration = Duration::from_secs(30);
const BACKOFF_FIRST: Duration = Duration::from_secs(2);
const BACKOFF_MAX: Duration = Duration::from_secs(60);
/// Most segments in one upload; the rest follow in the next ones.
pub const OUTBOX_LIMIT: u64 = 500;
const CONFIG_PATH: &str = "/api/device/config";
const SEGMENTS_PATH: &str = "/api/device/segments";
const CATALOG_PATH: &str = "/api/device/catalog";
/// How old the catalog may be before it is made again.
const CATALOG_MAX_AGE: Duration = Duration::from_secs(10 * 60);

#[derive(Debug, Clone, thiserror::Error)]
pub enum SyncError {
    #[error("{0}")]
    Network(String),
    #[error("HTTP {status}: {body}")]
    Status { status: u16, body: String },
    #[error("bad answer: {0}")]
    BadAnswer(String),
}

impl From<ureq::Error> for SyncError {
    fn from(error: ureq::Error) -> Self {
        Self::Network(error.to_string())
    }
}

/// The requests of the protocol.
pub trait Transport: Send + Sync {
    /// The document if it differs from `rev` (or `rev` is None); None if it didn't change within
    /// `wait_s`.
    fn config(
        &self,
        rev: Option<u64>,
        wait_s: u32,
        device_time: f64,
    ) -> Result<Option<String>, SyncError>;
    fn segments(
        &self,
        request: &SegmentsRequest,
        device_time: f64,
    ) -> Result<SegmentsResponse, SyncError>;
    fn catalog(&self, catalog: &Catalog, device_time: f64) -> Result<(), SyncError>;
}

/// The protocol over HTTP(S), with the system's trusted certificates.
pub struct HttpTransport {
    agent: ureq::Agent,
    base_url: String,
    authorization: String,
}

impl HttpTransport {
    pub fn new(admin: &AdminConfig) -> Self {
        let tls = ureq::tls::TlsConfig::builder()
            .root_certs(ureq::tls::RootCerts::PlatformVerifier)
            .build();
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(
                Duration::from_secs(u64::from(CONFIG_WAIT_S)) + REQUEST_MARGIN,
            ))
            .http_status_as_error(false)
            .tls_config(tls)
            .build()
            .new_agent();
        Self {
            agent,
            base_url: admin.url.trim_end_matches('/').to_owned(),
            authorization: format!("Bearer {}", admin.token),
        }
    }
}

fn device_time_header(at: f64) -> String {
    format!("{at:.3}")
}

fn error_status(mut response: ureq::http::Response<ureq::Body>) -> SyncError {
    let status = response.status().as_u16();
    let body = response.body_mut().read_to_string().unwrap_or_default();
    SyncError::Status {
        status,
        body: body.chars().take(200).collect(),
    }
}

impl Transport for HttpTransport {
    fn config(
        &self,
        rev: Option<u64>,
        wait_s: u32,
        device_time: f64,
    ) -> Result<Option<String>, SyncError> {
        let mut request = self
            .agent
            .get(format!("{}{CONFIG_PATH}", self.base_url))
            .header("Authorization", &self.authorization)
            .header("X-Device-Time", device_time_header(device_time));
        if let Some(rev) = rev {
            request = request
                .query("rev", rev.to_string())
                .query("wait", wait_s.to_string());
        }
        let mut response = request.call()?;
        match response.status().as_u16() {
            200 => Ok(Some(response.body_mut().read_to_string()?)),
            204 => Ok(None),
            _ => Err(error_status(response)),
        }
    }

    fn segments(
        &self,
        request: &SegmentsRequest,
        device_time: f64,
    ) -> Result<SegmentsResponse, SyncError> {
        let mut response = self
            .agent
            .post(format!("{}{SEGMENTS_PATH}", self.base_url))
            .header("Authorization", &self.authorization)
            .header("X-Device-Time", device_time_header(device_time))
            .send_json(request)?;
        if response.status().as_u16() != 200 {
            return Err(error_status(response));
        }
        response
            .body_mut()
            .read_json()
            .map_err(|error| SyncError::BadAnswer(error.to_string()))
    }

    fn catalog(&self, catalog: &Catalog, device_time: f64) -> Result<(), SyncError> {
        let response = self
            .agent
            .put(format!("{}{CATALOG_PATH}", self.base_url))
            .header("Authorization", &self.authorization)
            .header("X-Device-Time", device_time_header(device_time))
            .send_json(catalog)?;
        if !response.status().is_success() {
            return Err(error_status(response));
        }
        Ok(())
    }
}

/// Delays between attempts after errors: 2 s doubling to 60 s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    next: Option<Duration>,
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

impl Backoff {
    pub fn new() -> Self {
        Self { next: None }
    }

    /// The delay before the next attempt after one more failure.
    pub fn failed(&mut self) -> Duration {
        let delay = self.next.unwrap_or(BACKOFF_FIRST);
        self.next = Some((delay * 2).min(BACKOFF_MAX));
        delay
    }

    pub fn succeeded(&mut self) {
        self.next = None;
    }

    pub fn is_backing_off(&self) -> bool {
        self.next.is_some()
    }
}

/// What the sync threads tell the timekeeper.
#[derive(Debug)]
pub enum Event {
    /// A new configuration document, as received (JSON).
    Document(String),
    /// The configuration didn't change within the long-poll's wait.
    ConfigCurrent,
    ConfigFailed(SyncError),
    Uploaded {
        response: SegmentsResponse,
        sent: Vec<SentVersion>,
    },
    UploadFailed(SyncError),
}

/// One answer of the config long-poll.
#[derive(Debug)]
pub enum Polled {
    Document(String),
    Unchanged,
    /// Retry after the delay.
    Failed {
        error: SyncError,
        retry_in: Duration,
    },
}

/// The config long-poll's state: the rev of the last document received (valid or not, so that an
/// invalid one isn't fetched again in a loop).
#[derive(Debug)]
pub struct ConfigPoll {
    rev: Option<u64>,
    backoff: Backoff,
}

#[derive(serde::Deserialize)]
struct RevOnly {
    rev: u64,
}

impl ConfigPoll {
    /// `rev`: the cached document's.
    pub fn new(rev: Option<u64>) -> Self {
        Self {
            rev,
            backoff: Backoff::new(),
        }
    }

    pub fn poll(&mut self, transport: &dyn Transport, device_time: f64) -> Polled {
        match transport.config(self.rev, CONFIG_WAIT_S, device_time) {
            Ok(Some(json)) => match serde_json::from_str::<RevOnly>(&json) {
                Ok(RevOnly { rev }) => {
                    self.backoff.succeeded();
                    self.rev = Some(rev);
                    Polled::Document(json)
                }
                // Without a rev, asking again would get the same answer at once.
                Err(error) => Polled::Failed {
                    error: SyncError::BadAnswer(format!("document without rev: {error}")),
                    retry_in: self.backoff.failed(),
                },
            },
            Ok(None) => {
                self.backoff.succeeded();
                Polled::Unchanged
            }
            Err(error) => Polled::Failed {
                error,
                retry_in: self.backoff.failed(),
            },
        }
    }
}

/// Runs the config long-poll until the timekeeper is gone (`events` closed).
pub fn run_config_poll(
    transport: &dyn Transport,
    mut poll: ConfigPoll,
    clock: &dyn Clock,
    events: &tokio::sync::mpsc::UnboundedSender<Event>,
) {
    loop {
        let event = match poll.poll(transport, clock.now()) {
            Polled::Document(json) => Event::Document(json),
            Polled::Unchanged => Event::ConfigCurrent,
            Polled::Failed { error, retry_in } => {
                if events.send(Event::ConfigFailed(error)).is_err() {
                    return;
                }
                std::thread::sleep(retry_in);
                continue;
            }
        };
        if events.send(event).is_err() {
            return;
        }
    }
}

/// An upload for the uploader thread.
#[derive(Debug)]
pub struct Upload {
    pub request: SegmentsRequest,
    pub sent: Vec<SentVersion>,
}

/// Makes the console's current catalog.
pub type CatalogSource = Box<dyn Fn() -> Catalog + Send>;

/// Keeps the service's copy of the catalog up to date.
pub struct CatalogSync {
    source: CatalogSource,
    latest: Option<Catalog>,
    /// When `latest` was made.
    made_at: Instant,
    errors: ErrorLog,
}

impl CatalogSync {
    pub fn new(source: CatalogSource) -> Self {
        Self {
            source,
            latest: None,
            made_at: Instant::now(),
            errors: ErrorLog::default(),
        }
    }

    /// Sends the catalog if the service holds another one (`held_hash`). After a failure, the next
    /// upload's answer brings it back here.
    fn update(&mut self, transport: &dyn Transport, held_hash: &str, device_time: f64) {
        if self.made_at.elapsed() >= CATALOG_MAX_AGE {
            self.latest = None;
        }
        let catalog = self.latest.get_or_insert_with(|| {
            self.made_at = Instant::now();
            (self.source)()
        });
        if catalog.hash == held_hash {
            return;
        }
        match transport.catalog(catalog, device_time) {
            Ok(()) => {
                self.errors.succeeded("catalog");
                info!("catalog: {} games sent", catalog.games.len());
            }
            Err(error) => self.errors.failed("catalog", &error),
        }
    }
}

/// Runs uploads one at a time until the timekeeper is gone.
pub fn run_uploader(
    transport: &dyn Transport,
    uploads: &mpsc::Receiver<Upload>,
    mut catalog: CatalogSync,
    clock: &dyn Clock,
    events: &tokio::sync::mpsc::UnboundedSender<Event>,
) {
    while let Ok(Upload { request, sent }) = uploads.recv() {
        let (event, held_catalog) = match transport.segments(&request, clock.now()) {
            Ok(response) => {
                let held_catalog = response.catalog_hash.clone();
                (Event::Uploaded { response, sent }, held_catalog)
            }
            Err(error) => (Event::UploadFailed(error), None),
        };
        if events.send(event).is_err() {
            return;
        }
        if let Some(hash) = held_catalog {
            catalog.update(transport, &hash, clock.now());
        }
    }
}

/// When to upload: at startup, `UPLOAD_INTERVAL` after the last answer, at once when something
/// changed (a segment closed; unless backing off after errors), one request at a time.
#[derive(Debug)]
pub struct Uplink {
    next_due: Instant,
    backoff: Backoff,
    is_in_flight: bool,
    /// Hurried while a request was out: the next one goes right after its answer.
    is_hurried: bool,
}

impl Uplink {
    pub fn new(now: Instant) -> Self {
        Self {
            next_due: now,
            backoff: Backoff::new(),
            is_in_flight: false,
            is_hurried: false,
        }
    }

    pub fn is_due(&self, now: Instant) -> bool {
        !self.is_in_flight && now >= self.next_due
    }

    /// Something to tell the service now.
    pub fn hurry(&mut self, now: Instant) {
        if self.is_in_flight {
            self.is_hurried = true;
        } else if !self.backoff.is_backing_off() {
            self.next_due = self.next_due.min(now);
        }
    }

    pub fn sending(&mut self) {
        self.is_in_flight = true;
    }

    pub fn succeeded(&mut self, now: Instant) {
        self.is_in_flight = false;
        self.backoff.succeeded();
        self.next_due = if self.is_hurried {
            now
        } else {
            now + UPLOAD_INTERVAL
        };
        self.is_hurried = false;
    }

    /// Returns the delay before the next attempt.
    pub fn failed(&mut self, now: Instant) -> Duration {
        self.is_in_flight = false;
        self.is_hurried = false;
        let delay = self.backoff.failed();
        self.next_due = now + delay;
        delay
    }
}

/// What `status` shows of the link.
#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncState {
    pub is_configured: bool,
    /// Console clock.
    /// The last answer to the config long-poll (a document or "unchanged").
    pub last_config_at: Option<f64>,
    pub last_upload_at: Option<f64>,
    /// Why the config long-poll fails, until it works again.
    pub config_link_error: Option<String>,
    /// Why uploads fail, until one works again.
    pub upload_error: Option<String>,
    pub acked_seq: u64,
    pub unsent_segments: u64,
    pub epoch: String,
}

/// Starts the two sync threads; returns the sender of uploads.
pub fn start(
    transport: Arc<dyn Transport>,
    poll: ConfigPoll,
    catalog: CatalogSync,
    clock: Arc<dyn Clock>,
    events: tokio::sync::mpsc::UnboundedSender<Event>,
) -> mpsc::Sender<Upload> {
    let (upload_sender, upload_receiver) = mpsc::channel();
    {
        let (transport, clock, events) = (transport.clone(), clock.clone(), events.clone());
        std::thread::Builder::new()
            .name("config".into())
            .spawn(move || run_config_poll(&*transport, poll, &*clock, &events))
            .expect("thread starts");
    }
    std::thread::Builder::new()
        .name("upload".into())
        .spawn(move || run_uploader(&*transport, &upload_receiver, catalog, &*clock, &events))
        .expect("thread starts");
    info!("syncing with the service");
    upload_sender
}

/// Logs a sync error once per kind of error, not at every retry.
#[derive(Debug, Default)]
pub struct ErrorLog {
    last: Option<String>,
}

impl ErrorLog {
    pub fn failed(&mut self, what: &str, error: &SyncError) {
        let text = format!("{what}: {error}");
        if self.last.as_ref() != Some(&text) {
            warn!("{text}");
            self.last = Some(text);
        }
    }

    pub fn succeeded(&mut self, what: &str) {
        if self.last.take().is_some() {
            info!("{what}: working again");
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// A service that keeps the catalogs it gets, or refuses them.
    #[derive(Default)]
    struct FakeService {
        catalogs: Mutex<Vec<String>>,
        is_refusing: Mutex<bool>,
    }

    impl Transport for FakeService {
        fn config(
            &self,
            _rev: Option<u64>,
            _wait_s: u32,
            _device_time: f64,
        ) -> Result<Option<String>, SyncError> {
            unreachable!("only catalogs here")
        }

        fn segments(
            &self,
            _request: &SegmentsRequest,
            _device_time: f64,
        ) -> Result<SegmentsResponse, SyncError> {
            unreachable!("only catalogs here")
        }

        fn catalog(&self, catalog: &Catalog, _device_time: f64) -> Result<(), SyncError> {
            if *self.is_refusing.lock().unwrap() {
                return Err(SyncError::Network("down".to_owned()));
            }
            self.catalogs.lock().unwrap().push(catalog.hash.clone());
            Ok(())
        }
    }

    #[test]
    fn the_catalog_goes_out_when_the_service_holds_another() {
        let service = FakeService::default();
        let hash = Arc::new(Mutex::new("h1".to_owned()));
        let source_hash = hash.clone();
        let mut sync = CatalogSync::new(Box::new(move || Catalog {
            hash: source_hash.lock().unwrap().clone(),
            games: vec![],
        }));
        let sent = || service.catalogs.lock().unwrap().clone();
        *service.is_refusing.lock().unwrap() = true;
        sync.update(&service, "", 0.0);
        assert_eq!(sent(), [] as [&str; 0]);
        *service.is_refusing.lock().unwrap() = false;
        sync.update(&service, "", 0.0);
        assert_eq!(sent(), ["h1"], "sent again after a failure");
        sync.update(&service, "h1", 0.0);
        assert_eq!(sent(), ["h1"], "the service has it");

        // The library changed: seen once the catalog is old.
        "h2".clone_into(&mut hash.lock().unwrap());
        sync.update(&service, "h1", 0.0);
        assert_eq!(sent(), ["h1"]);
        sync.made_at = Instant::now().checked_sub(CATALOG_MAX_AGE).unwrap();
        sync.update(&service, "h1", 0.0);
        assert_eq!(sent(), ["h1", "h2"]);
    }

    /// The request's head and body once it is whole.
    fn whole_request(received: &str) -> Option<(String, String)> {
        let (head, body) = received.split_once("\r\n\r\n")?;
        let head = head.to_lowercase();
        let length = head
            .lines()
            .find_map(|line| line.strip_prefix("content-length: "))?;
        (body.len() == length.parse::<usize>().unwrap()).then(|| (head.clone(), body.to_owned()))
    }

    /// Answers one HTTP request with `status`; returns the request's head and body.
    fn answer_once(
        listener: std::net::TcpListener,
        status: &'static str,
    ) -> std::thread::JoinHandle<(String, String)> {
        use std::io::{Read, Write};
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut received = String::new();
            let mut buffer = [0; 4096];
            let request = loop {
                let read = stream.read(&mut buffer).unwrap();
                assert_ne!(read, 0, "the request is cut: {received}");
                received.push_str(std::str::from_utf8(&buffer[..read]).unwrap());
                if let Some(request) = whole_request(&received) {
                    break request;
                }
            };
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: 0\r\n\r\n").unwrap();
            request
        })
    }

    #[test]
    fn the_catalog_request() {
        let send = |status| {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let transport = HttpTransport::new(&AdminConfig {
                url: format!("http://{}/", listener.local_addr().unwrap()),
                token: "secret".to_owned(),
            });
            let server = answer_once(listener, status);
            let catalog = Catalog {
                hash: "h1".to_owned(),
                games: vec![],
            };
            let result = transport.catalog(&catalog, 12.0);
            let (head, body) = server.join().unwrap();
            assert_eq!(serde_json::from_str::<Catalog>(&body).unwrap(), catalog);
            (result, head)
        };
        let (result, head) = send("204 No Content");
        result.unwrap();
        assert!(head.starts_with("put /api/device/catalog http/1.1"));
        assert!(head.contains("authorization: bearer secret"));
        let (refused, _) = send("404 Not Found");
        assert!(matches!(
            refused,
            Err(SyncError::Status { status: 404, .. })
        ));
    }
}
