//! A read-only client of VictoriaLogs (`/select/logsql/...`), where consoles ship their journal
//! with `systemd-journal-upload`: queries, the boots and sources of a host, and a live tail.
//!
//! Journal fields keep their names (`_HOSTNAME`, `SYSLOG_IDENTIFIER`, `_SYSTEMD_UNIT`, `PRIORITY`,
//! `_BOOT_ID`); `_msg` is the message and `_time` the journal's realtime timestamp.

use std::io::BufRead;
use std::time::Duration;

use jiff::Timestamp;
use serde::Deserialize;

/// Longest wait for a query's answer.
const QUERY_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest wait to connect for a live tail (the stream itself has no time limit).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// The fields that an [`Entry`] reads.
const ENTRY_FIELDS: &str = "_time, _msg, SYSLOG_IDENTIFIER, _SYSTEMD_UNIT, PRIORITY";
/// How far back boots and sources are listed.
const LISTING_WINDOW: Window = Window::Days30;
/// Most boots listed.
const MAX_BOOTS: usize = 30;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("cannot reach VictoriaLogs: {0}")]
    Network(#[from] ureq::Error),
    #[error("VictoriaLogs answered HTTP {status}: {message}")]
    Status { status: u16, message: String },
    #[error("unexpected answer from VictoriaLogs: {0}")]
    BadAnswer(String),
}

/// How far back a query looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Window {
    Minutes15,
    Hour1,
    Hours6,
    Day1,
    Days7,
    Days30,
}

impl Window {
    pub const ALL: [Self; 6] = [
        Self::Minutes15,
        Self::Hour1,
        Self::Hours6,
        Self::Day1,
        Self::Days7,
        Self::Days30,
    ];

    /// The LogsQL duration.
    fn logsql(self) -> &'static str {
        match self {
            Self::Minutes15 => "15m",
            Self::Hour1 => "1h",
            Self::Hours6 => "6h",
            Self::Day1 => "1d",
            Self::Days7 => "7d",
            Self::Days30 => "30d",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Minutes15 => "last 15 min",
            Self::Hour1 => "last hour",
            Self::Hours6 => "last 6 hours",
            Self::Day1 => "last day",
            Self::Days7 => "last 7 days",
            Self::Days30 => "last 30 days",
        }
    }
}

/// The least important entries shown, by syslog priority.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Everything, debug included.
    All,
    Info,
    Notice,
    Warning,
    Error,
}

impl Level {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Info,
        Self::Notice,
        Self::Warning,
        Self::Error,
    ];

    /// The highest syslog priority number shown (0 is the most important).
    fn max_priority(self) -> Option<u8> {
        match self {
            Self::All => None,
            Self::Info => Some(6),
            Self::Notice => Some(5),
            Self::Warning => Some(4),
            Self::Error => Some(3),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "everything",
            Self::Info => "info and above",
            Self::Notice => "notices and above",
            Self::Warning => "warnings and errors",
            Self::Error => "errors only",
        }
    }
}

/// Which entries a query or a tail returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// The console's hostname.
    pub host: String,
    pub window: Window,
    /// Only this boot (`_BOOT_ID`).
    pub boot: Option<String>,
    /// Only this syslog identifier or systemd unit.
    pub source: Option<String>,
    pub level: Level,
    /// Only messages that contain this text (any case); empty for all.
    pub text: String,
}

/// `text` as a LogsQL quoted string.
fn quoted(text: &str) -> String {
    serde_json::to_string(text).expect("a string serializes")
}

impl Filter {
    /// The LogsQL filters; `window` is left out for a live tail.
    fn logsql(&self, window: Option<Window>) -> String {
        let mut filters = vec![format!("_HOSTNAME:={}", quoted(&self.host))];
        if let Some(window) = window {
            filters.push(format!("_time:{}", window.logsql()));
        }
        if let Some(boot) = &self.boot {
            filters.push(format!("_BOOT_ID:={}", quoted(boot)));
        }
        if let Some(source) = &self.source {
            let source = quoted(source);
            filters.push(format!(
                "(SYSLOG_IDENTIFIER:={source} or _SYSTEMD_UNIT:={source})"
            ));
        }
        if let Some(max) = self.level.max_priority() {
            let priorities: Vec<String> = (0..=max)
                .map(|priority| format!("\"{priority}\""))
                .collect();
            filters.push(format!("PRIORITY:in({})", priorities.join(",")));
        }
        if !self.text.trim().is_empty() {
            filters.push(format!("i({})", quoted(self.text.trim())));
        }
        filters.join(" ")
    }

    /// The query of the latest `limit` entries.
    fn query(&self, limit: usize) -> String {
        format!(
            "{} | sort by (_time desc) | limit {limit} | fields {ENTRY_FIELDS}",
            self.logsql(Some(self.window))
        )
    }

    /// The query of a live tail.
    fn tail(&self) -> String {
        format!("{} | fields {ENTRY_FIELDS}", self.logsql(None))
    }
}

/// One journal entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub time: Timestamp,
    pub message: String,
    /// The syslog identifier, else the systemd unit, else empty.
    pub source: String,
    /// Syslog priority (0 emergency .. 7 debug).
    pub priority: Option<u8>,
}

/// An entry as VictoriaLogs sends it.
#[derive(Deserialize)]
struct RawEntry {
    #[serde(rename = "_time")]
    time: Timestamp,
    #[serde(rename = "_msg", default)]
    message: String,
    #[serde(rename = "SYSLOG_IDENTIFIER", default)]
    identifier: Option<String>,
    #[serde(rename = "_SYSTEMD_UNIT", default)]
    unit: Option<String>,
    #[serde(rename = "PRIORITY", default)]
    priority: Option<String>,
}

impl From<RawEntry> for Entry {
    fn from(raw: RawEntry) -> Self {
        Self {
            time: raw.time,
            message: raw.message,
            source: raw.identifier.or(raw.unit).unwrap_or_default(),
            priority: raw.priority.and_then(|priority| priority.parse().ok()),
        }
    }
}

/// One boot of a host, with its first and last entries.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Boot {
    #[serde(rename = "_BOOT_ID")]
    pub id: String,
    pub first: Timestamp,
    pub last: Timestamp,
}

#[derive(Deserialize)]
struct Source {
    #[serde(rename = "SYSLOG_IDENTIFIER", default)]
    identifier: String,
}

/// Parses JSON lines (one object per line).
fn json_lines<T: serde::de::DeserializeOwned>(text: &str) -> Result<Vec<T>, Error> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| serde_json::from_str(line).map_err(|error| Error::BadAnswer(error.to_string())))
        .collect()
}

/// A connection to VictoriaLogs.
#[derive(Clone)]
pub struct LogsClient {
    agent: ureq::Agent,
    /// Without timeouts on the body, for live tails.
    stream_agent: ureq::Agent,
    /// Without a trailing slash.
    base_url: String,
}

impl LogsClient {
    /// `base_url`: VictoriaLogs' HTTP address (`http://logs.example:9428`).
    pub fn new(base_url: &str) -> Self {
        let agent = |timeout: Option<Duration>| {
            ureq::Agent::config_builder()
                .timeout_global(timeout)
                .timeout_connect(Some(CONNECT_TIMEOUT))
                .http_status_as_error(false)
                .build()
                .new_agent()
        };
        Self {
            agent: agent(Some(QUERY_TIMEOUT)),
            stream_agent: agent(None),
            base_url: base_url.trim_end_matches('/').to_owned(),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// The answer's text to the LogsQL `query`.
    fn select(&self, query: &str) -> Result<String, Error> {
        let mut response = self
            .agent
            .get(format!("{}/select/logsql/query", self.base_url))
            .query("query", query)
            .call()?;
        let text = response.body_mut().read_to_string()?;
        if !response.status().is_success() {
            return Err(Error::Status {
                status: response.status().as_u16(),
                message: text.chars().take(300).collect(),
            });
        }
        Ok(text)
    }

    /// The latest `limit` entries that match `filter`, oldest first.
    pub fn entries(&self, filter: &Filter, limit: usize) -> Result<Vec<Entry>, Error> {
        let raw: Vec<RawEntry> = json_lines(&self.select(&filter.query(limit))?)?;
        let mut entries: Vec<Entry> = raw.into_iter().map(Entry::from).collect();
        entries.sort_by_key(|entry| entry.time);
        Ok(entries)
    }

    /// The host's boots in the last 30 days, latest first.
    pub fn boots(&self, host: &str) -> Result<Vec<Boot>, Error> {
        let query = format!(
            "_HOSTNAME:={} _time:{} | stats by (_BOOT_ID) min(_time) first, max(_time) last \
             | sort by (first desc) | limit {MAX_BOOTS}",
            quoted(host),
            LISTING_WINDOW.logsql(),
        );
        json_lines(&self.select(&query)?)
    }

    /// The host's syslog identifiers in the last 30 days, sorted.
    pub fn sources(&self, host: &str) -> Result<Vec<String>, Error> {
        let query = format!(
            "_HOSTNAME:={} _time:{} | uniq by (SYSLOG_IDENTIFIER)",
            quoted(host),
            LISTING_WINDOW.logsql(),
        );
        let mut sources: Vec<String> = json_lines::<Source>(&self.select(&query)?)?
            .into_iter()
            .map(|source| source.identifier)
            .filter(|identifier| !identifier.is_empty())
            .collect();
        sources.sort();
        Ok(sources)
    }

    /// Streams the new entries that match `filter` (its window is ignored), from `start_offset`
    /// back, to `each` until it returns false or the stream ends. Blocks: run it on its own thread.
    pub fn tail(
        &self,
        filter: &Filter,
        start_offset: Window,
        mut each: impl FnMut(Entry) -> bool,
    ) -> Result<(), Error> {
        let response = self
            .stream_agent
            .get(format!("{}/select/logsql/tail", self.base_url))
            .query("query", filter.tail())
            .query("start_offset", start_offset.logsql())
            .call()?;
        if !response.status().is_success() {
            let status = response.status().as_u16();
            let message = response.into_body().read_to_string().unwrap_or_default();
            return Err(Error::Status { status, message });
        }
        let reader = std::io::BufReader::new(
            response
                .into_body()
                .into_with_config()
                .limit(u64::MAX)
                .reader(),
        );
        for line in reader.lines() {
            let line = line.map_err(|error| Error::BadAnswer(error.to_string()))?;
            if line.trim().is_empty() {
                continue;
            }
            let raw: RawEntry =
                serde_json::from_str(&line).map_err(|error| Error::BadAnswer(error.to_string()))?;
            if !each(Entry::from(raw)) {
                break;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    use super::*;

    fn filter() -> Filter {
        Filter {
            host: "console-a".to_owned(),
            window: Window::Hour1,
            boot: Some("b00t".to_owned()),
            source: Some("example-daemon".to_owned()),
            level: Level::Warning,
            text: " Disk \"full\" ".to_owned(),
        }
    }

    #[test]
    fn queries() {
        assert_eq!(
            filter().query(50),
            "_HOSTNAME:=\"console-a\" _time:1h _BOOT_ID:=\"b00t\" \
             (SYSLOG_IDENTIFIER:=\"example-daemon\" or _SYSTEMD_UNIT:=\"example-daemon\") \
             PRIORITY:in(\"0\",\"1\",\"2\",\"3\",\"4\") i(\"Disk \\\"full\\\"\") \
             | sort by (_time desc) | limit 50 | fields _time, _msg, SYSLOG_IDENTIFIER, _SYSTEMD_UNIT, PRIORITY"
        );
        let everything = Filter {
            boot: None,
            source: None,
            level: Level::All,
            text: String::new(),
            ..filter()
        };
        assert_eq!(
            everything.tail(),
            "_HOSTNAME:=\"console-a\" | fields _time, _msg, SYSLOG_IDENTIFIER, _SYSTEMD_UNIT, PRIORITY"
        );
    }

    /// Answers one HTTP request with `body`; returns the base URL and the request line it got.
    fn fake_server(body: &'static str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base_url = format!("http://{}", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0; 4096];
            let size = stream.read(&mut request).unwrap();
            let request = String::from_utf8_lossy(&request[..size]).to_string();
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/stream+json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
            request.lines().next().unwrap_or_default().to_owned()
        });
        (base_url, handle)
    }

    #[test]
    fn entries_come_oldest_first() {
        let (base_url, server) = fake_server(concat!(
            r#"{"_time":"2027-01-11T20:00:02Z","_msg":"second line","SYSLOG_IDENTIFIER":"example-daemon","PRIORITY":"4"}"#,
            "\n",
            r#"{"_time":"2027-01-11T20:00:01.5Z","_msg":"first line","_SYSTEMD_UNIT":"example.service"}"#,
            "\n",
        ));
        let entries = LogsClient::new(&base_url).entries(&filter(), 50).unwrap();
        let request_line = server.join().unwrap();
        assert!(
            request_line.starts_with("GET /select/logsql/query?query=_HOSTNAME"),
            "{request_line}"
        );
        assert_eq!(
            entries,
            vec![
                Entry {
                    time: "2027-01-11T20:00:01.5Z".parse().unwrap(),
                    message: "first line".to_owned(),
                    source: "example.service".to_owned(),
                    priority: None,
                },
                Entry {
                    time: "2027-01-11T20:00:02Z".parse().unwrap(),
                    message: "second line".to_owned(),
                    source: "example-daemon".to_owned(),
                    priority: Some(4),
                },
            ]
        );
    }

    #[test]
    fn tail_streams_until_told_to_stop() {
        let (base_url, server) = fake_server(concat!(
            r#"{"_time":"2027-01-11T20:00:01Z","_msg":"one"}"#,
            "\n",
            r#"{"_time":"2027-01-11T20:00:02Z","_msg":"two"}"#,
            "\n",
            r#"{"_time":"2027-01-11T20:00:03Z","_msg":"three"}"#,
            "\n",
        ));
        let mut messages = Vec::new();
        LogsClient::new(&base_url)
            .tail(&filter(), Window::Minutes15, |entry| {
                messages.push(entry.message);
                messages.len() < 2
            })
            .unwrap();
        assert!(
            server
                .join()
                .unwrap()
                .starts_with("GET /select/logsql/tail?")
        );
        assert_eq!(messages, vec!["one", "two"]);
    }

    #[test]
    fn boots_parse() {
        let boots: Vec<Boot> = json_lines(
            r#"{"first":"2027-01-11T20:00:00Z","_BOOT_ID":"b00t","last":"2027-01-11T21:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(boots[0].id, "b00t");
    }
}
