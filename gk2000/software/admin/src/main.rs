//! `gamekid-admin` command line: the service, and its one-off tools.

use std::io::IsTerminal;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, bail};
use clap::{ArgAction, Parser, Subcommand};
use gamekid_admin::app::{App, Change, Options, system_clock};
use gamekid_admin::delivery::{Delivery, MqttDelivery};
use gamekid_admin::ha::Publish;
use gamekid_admin::report::{self, Schedule};
use gamekid_admin::store::Store;
use gamekid_admin::{auth, import, mqtt};

const DATABASE_FILE: &str = "gamekid-admin.sqlite3";
/// Period of the background work: reports due, deliveries, Home Assistant states.
const TICK: Duration = Duration::from_secs(60);

#[derive(Parser)]
#[command(version, about = "The GameKid consoles' parent service")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run the service.
    Serve(Box<ServeArgs>),
    /// Print the hash of a password (asked on the terminal, or one line of stdin), for
    /// `GAMEKID_ADMIN_PASSWORD_HASH_FILE`.
    HashPassword,
    /// Create players from a console players.toml (players without caps are unlimited).
    ImportPlayers {
        path: PathBuf,
        #[arg(long, env = "GAMEKID_DATA_DIR", default_value = "/data")]
        data_dir: PathBuf,
    },
    /// Enable the games of a console games.conf for everyone (games enabled already stay as they are).
    ImportGames {
        path: PathBuf,
        #[arg(long, env = "GAMEKID_DATA_DIR", default_value = "/data")]
        data_dir: PathBuf,
    },
    /// Rate games from a tab-separated table with the columns kind, id, controls, xbox, n100 (yes, maybe
    /// or no) and note. Safe while the service runs.
    ImportRatings {
        path: PathBuf,
        #[arg(long, env = "GAMEKID_DATA_DIR", default_value = "/data")]
        data_dir: PathBuf,
    },
    /// Exit 0 if the service on this host answers its health check (for the container).
    Healthcheck {
        #[arg(long, env = "GAMEKID_LISTEN", default_value = "0.0.0.0:8000")]
        listen: SocketAddr,
    },
    /// Write a consistent copy of the database to DESTINATION (safe while the service runs).
    Backup {
        destination: PathBuf,
        #[arg(long, env = "GAMEKID_DATA_DIR", default_value = "/data")]
        data_dir: PathBuf,
    },
}

#[derive(clap::Args)]
struct ServeArgs {
    /// Directory of the SQLite database.
    #[arg(long, env = "GAMEKID_DATA_DIR", default_value = "/data")]
    data_dir: PathBuf,
    #[arg(long, env = "GAMEKID_LISTEN", default_value = "0.0.0.0:8000")]
    listen: SocketAddr,
    /// Base URL of the admin page as the parents reach it (report links; HTTPS makes cookies Secure).
    #[arg(long, env = "GAMEKID_PUBLIC_URL")]
    public_url: String,
    /// File holding the parents' password hash (from `hash-password`).
    #[arg(long, env = "GAMEKID_ADMIN_PASSWORD_HASH_FILE")]
    password_hash_file: Option<PathBuf>,
    /// The parents' password hash itself (prefer the file).
    #[arg(long, env = "GAMEKID_ADMIN_PASSWORD_HASH", hide_env_values = true)]
    password_hash: Option<String>,
    /// When weekly reports are made: weekday and local time.
    #[arg(long, env = "GAMEKID_REPORT_AT", default_value = "sun 20:00")]
    report_at: Schedule,
    /// MQTT broker host; without it, no Home Assistant entities and no report notifications.
    #[arg(long, env = "GAMEKID_MQTT_HOST")]
    mqtt_host: Option<String>,
    #[arg(long, env = "GAMEKID_MQTT_PORT", default_value_t = 1883)]
    mqtt_port: u16,
    #[arg(long, env = "GAMEKID_MQTT_USERNAME")]
    mqtt_username: Option<String>,
    #[arg(long, env = "GAMEKID_MQTT_PASSWORD_FILE")]
    mqtt_password_file: Option<PathBuf>,
    #[arg(long, env = "GAMEKID_MQTT_PASSWORD", hide_env_values = true)]
    mqtt_password: Option<String>,
    /// Whether to publish the Home Assistant entities (MQTT discovery) when MQTT is configured.
    #[arg(long, env = "GAMEKID_HA_DISCOVERY", default_value_t = true, action = ArgAction::Set)]
    ha_discovery: bool,
}

/// A secret from its file if given, else from its value.
fn secret(file: Option<&Path>, value: Option<&String>, name: &str) -> anyhow::Result<Option<String>> {
    if let Some(file) = file {
        let text = std::fs::read_to_string(file).with_context(|| format!("reading {name} from {}", file.display()))?;
        return Ok(Some(text.trim().to_owned()));
    }
    Ok(value.map(|value| value.trim().to_owned()))
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    match Cli::parse().command {
        Command::Serve(args) => serve(&args),
        Command::HashPassword => hash_password(),
        Command::ImportPlayers { path, data_dir } => import_players(&path, &data_dir),
        Command::ImportGames { path, data_dir } => import_games(&path, &data_dir),
        Command::ImportRatings { path, data_dir } => import_ratings(&path, &data_dir),
        Command::Healthcheck { listen } => healthcheck(listen.port()),
        Command::Backup { destination, data_dir } => {
            let store = Store::open(&data_dir.join(DATABASE_FILE), system_clock()())?;
            store.backup(&destination)?;
            println!("database copied to {}", destination.display());
            Ok(())
        }
    }
}

fn healthcheck(port: u16) -> anyhow::Result<()> {
    use std::io::{Read, Write};
    let timeout = Some(Duration::from_secs(5));
    let mut stream = std::net::TcpStream::connect(("127.0.0.1", port))?;
    stream.set_read_timeout(timeout)?;
    stream.set_write_timeout(timeout)?;
    stream.write_all(b"GET /healthz HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
    let mut reply = String::new();
    stream.read_to_string(&mut reply)?;
    if !reply.starts_with("HTTP/1.0 200") && !reply.starts_with("HTTP/1.1 200") {
        bail!("unhealthy: {}", reply.lines().next().unwrap_or_default());
    }
    Ok(())
}

fn hash_password() -> anyhow::Result<()> {
    let password = if std::io::stdin().is_terminal() {
        rpassword::prompt_password("Password: ")?
    } else {
        let mut line = String::new();
        std::io::stdin().read_line(&mut line)?;
        line.trim_end_matches(['\r', '\n']).to_owned()
    };
    if password.is_empty() {
        bail!("empty password");
    }
    println!("{}", auth::hash_password(&password).map_err(|error| anyhow::anyhow!("{error}"))?);
    Ok(())
}

fn import_players(path: &Path, data_dir: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let now = system_clock()();
    let mut store = Store::open(&data_dir.join(DATABASE_FILE), now)?;
    let summary = import::import(&mut store, &text, now)?;
    println!("imported: {}", summary.imported.join(", "));
    if !summary.skipped_existing.is_empty() {
        println!("already there: {}", summary.skipped_existing.join(", "));
    }
    for problem in &summary.problems {
        println!("warning: the configuration is not valid yet: {problem}");
    }
    println!("restart the service if it is running, so that consoles and Home Assistant see the new players");
    Ok(())
}

fn import_games(path: &Path, data_dir: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut store = Store::open(&data_dir.join(DATABASE_FILE), system_clock()())?;
    let enabled = import::import_games(&mut store, &text)?;
    for game in &enabled {
        println!("enabled for everyone: {game}");
    }
    println!("{} games enabled; restart the service if it is running, so that consoles see them", enabled.len());
    Ok(())
}

fn import_ratings(path: &Path, data_dir: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut store = Store::open(&data_dir.join(DATABASE_FILE), system_clock()())?;
    println!("{} games rated", import::import_ratings(&mut store, &text)?);
    Ok(())
}

#[tokio::main]
async fn serve(args: &ServeArgs) -> anyhow::Result<()> {
    let password_hash = secret(args.password_hash_file.as_deref(), args.password_hash.as_ref(), "the password hash")?
        .context("set GAMEKID_ADMIN_PASSWORD_HASH_FILE (see `gamekid-admin hash-password`)")?;
    if !auth::is_valid_hash(&password_hash) {
        bail!("the password hash is not a PHC string (see `gamekid-admin hash-password`)");
    }
    let clock = system_clock();
    std::fs::create_dir_all(&args.data_dir)?;
    let store = Store::open(&args.data_dir.join(DATABASE_FILE), clock())?;
    let options = Options {
        public_url: args.public_url.trim_end_matches('/').to_owned(),
        password_hash,
        report_schedule: args.report_at,
    };
    let mqtt = match &args.mqtt_host {
        Some(host) => Some(mqtt::connect(&mqtt::Broker {
            host: host.clone(),
            port: args.mqtt_port,
            username: args.mqtt_username.clone(),
            password: secret(args.mqtt_password_file.as_deref(), args.mqtt_password.as_ref(), "the MQTT password")?,
        })),
        None => None,
    };
    let publisher: Option<Arc<dyn Publish>> = mqtt.as_ref().map(|(client, _)| client.clone() as Arc<dyn Publish>);
    let home_assistant = publisher.clone().filter(|_| args.ha_discovery);
    let delivery = publisher.map(|publisher| Arc::new(MqttDelivery::new(publisher)) as Arc<dyn Delivery>);
    let app = Arc::new(App::new(store, clock, options, home_assistant, delivery));
    if let Some((client, event_loop)) = mqtt {
        tokio::spawn(mqtt::run(event_loop, client, app.clone(), args.ha_discovery));
    }
    tokio::spawn(background(app.clone()));
    let listener = tokio::net::TcpListener::bind(args.listen).await?;
    tracing::info!("listening on {}", args.listen);
    axum::serve(listener, gamekid_admin::router(app))
        .with_graceful_shutdown(async {
            shutdown_signal().await;
        })
        .await?;
    Ok(())
}

/// Ctrl-C or SIGTERM (docker stop).
async fn shutdown_signal() {
    let mut terminate =
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("SIGTERM handler installs");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}

/// Periodic work: reports due and their delivery, Home Assistant states (standings change with
/// time alone), expired logins.
async fn background(app: Arc<App>) {
    let mut interval = tokio::time::interval(TICK);
    loop {
        interval.tick().await;
        match report::generate_due(&app) {
            Ok(Some(_)) => app.changed(Change::Play),
            Ok(None) => {}
            Err(error) => tracing::error!("weekly report: {error}"),
        }
        if let Err(error) = report::deliver_pending(&app) {
            tracing::error!("report delivery: {error}");
        }
        app.publish_states();
        if let Err(error) = app.store().delete_expired_web_sessions(app.now()) {
            tracing::error!("{error}");
        }
    }
}
