//! `gamekid-admin-tui`: a terminal UI for `gamekid-admin`, the GameKid consoles' parent service,
//! through its JSON API; and the consoles' logs from VictoriaLogs.

mod logs;
mod ui;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

#[derive(Parser)]
#[command(version, about = "Terminal UI for the GameKid parents' service")]
struct Cli {
    /// Base URL of the service, e.g. `http://nas.example:30470`.
    #[arg(long, env = "GAMEKID_ADMIN_URL")]
    url: Option<String>,
    /// Read the parents' password from this file (its first line) instead of asking for it.
    #[arg(
        long,
        env = "GAMEKID_ADMIN_PASSWORD_FILE",
        value_name = "PATH",
        conflicts_with = "password_env"
    )]
    password_file: Option<PathBuf>,
    /// Read the parents' password from this environment variable instead of asking for it.
    #[arg(long, value_name = "VARIABLE")]
    password_env: Option<String>,
    /// Base URL of VictoriaLogs (where consoles send their journal), for the Logs tab, e.g.
    /// `http://nas.example:9428`.
    #[arg(long, env = "GAMEKID_LOGS_URL")]
    logs_url: Option<String>,
    /// Hostname whose logs the Logs tab shows first (default: the first console's name).
    #[arg(long, env = "GAMEKID_LOGS_HOST")]
    logs_host: Option<String>,
}

/// The password from the file or variable that the command line names, if it names one.
fn password(cli: &Cli) -> Result<Option<String>, String> {
    if let Some(path) = &cli.password_file {
        let text = std::fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        return Ok(Some(text.lines().next().unwrap_or_default().to_owned()));
    }
    let Some(variable) = &cli.password_env else {
        return Ok(None);
    };
    std::env::var(variable)
        .map(Some)
        .map_err(|error| format!("cannot read ${variable}: {error}"))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let password = match password(&cli) {
        Ok(password) => password,
        Err(error) => {
            eprintln!("gamekid-admin-tui: {error}");
            return ExitCode::FAILURE;
        }
    };
    ui::run(ui::Config {
        url: cli.url.unwrap_or_default(),
        password,
        logs: cli.logs_url.as_deref().map(logs::LogsClient::new),
        logs_host: cli.logs_host,
    });
    ExitCode::SUCCESS
}
