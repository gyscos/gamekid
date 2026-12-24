//! The control socket (/run/gamekid/timekeeper.sock): gamekid-pad subscribes to the lock state
//! and reports buttons, activity and the screen's state; `gamekid-timekeeper send LINE` sends one
//! command (tests, status).
//!
//! Commands, one per line: `subscribe` (replies `locked`/`unlocked`, then sends `locked`,
//! `unlocked` and `wake` as they happen), `insert NAME`, `cartridge UID`, `remove`,
//! `key NAME down|up`, `activity`, `screen awake|asleep`, `status` (JSON), `dump PATH.bmp`.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::rc::Rc;

use gamekid_core::CartridgeUid;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::net::{UnixListener, UnixStream as AsyncUnixStream};
use tokio::sync::mpsc;

use crate::keeper::{Games, Keeper, Screen};
use crate::menu::Menu;

/// What a command answers.
enum Reply {
    Line(String),
    /// Nothing (gamekid-pad's notifications).
    Nothing,
}

pub fn listen(path: &Path) -> std::io::Result<UnixListener> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

/// Serves clients until the task is dropped.
pub async fn serve<S: Screen + 'static, G: Games + 'static, M: Menu + 'static>(
    listener: UnixListener,
    keeper: Rc<Keeper<S, G, M>>,
) {
    loop {
        match listener.accept().await {
            Ok((stream, _)) => {
                tokio::task::spawn_local(handle_client(stream, keeper.clone()));
            }
            Err(error) => log::error!("control socket: {error}"),
        }
    }
}

async fn handle_client<S: Screen + 'static, G: Games + 'static, M: Menu + 'static>(
    stream: AsyncUnixStream,
    keeper: Rc<Keeper<S, G, M>>,
) {
    let (reader, mut writer) = stream.into_split();
    let (sender, mut outgoing) = mpsc::unbounded_channel::<String>();
    let writing = tokio::task::spawn_local(async move {
        while let Some(text) = outgoing.recv().await {
            if writer.write_all(text.as_bytes()).await.is_err() {
                break;
            }
        }
    });
    let mut lines = tokio::io::BufReader::new(reader).lines();
    let mut is_subscriber = false;
    while let Ok(Some(line)) = lines.next_line().await {
        let words: Vec<&str> = line.split_whitespace().collect();
        let reply = if words == ["subscribe"] {
            is_subscriber = true;
            Reply::Line(keeper.subscribe(sender.clone()).to_owned())
        } else {
            handle_command(&words, &keeper).await
        };
        if let Reply::Line(text) = reply
            && sender.send(format!("{text}\n")).is_err()
        {
            break;
        }
    }
    if is_subscriber {
        keeper.subscriber_left(); // gamekid-pad: without it, the screen counts as awake
    }
    drop(sender);
    if is_subscriber {
        writing.abort(); // the keeper holds a sender for broadcasts: the client is gone anyway
    } else {
        let _ = writing.await; // the reply
    }
}

async fn handle_command<S: Screen + 'static, G: Games + 'static, M: Menu + 'static>(
    words: &[&str],
    keeper: &Rc<Keeper<S, G, M>>,
) -> Reply {
    match words {
        ["insert", name] => {
            let Some(player) = keeper.player_named(name) else {
                return Reply::Line(format!("error: no player {name}"));
            };
            keeper.insert(Some(player)).await;
            Reply::Line("ok".into())
        }
        ["cartridge", uid] => {
            keeper
                .read_cartridge(Some(CartridgeUid(uid.to_lowercase())))
                .await;
            Reply::Line("ok".into())
        }
        ["remove"] => {
            keeper.insert(None).await;
            Reply::Line("ok".into())
        }
        ["key", name, action @ ("down" | "up")] => {
            keeper.key(name, *action == "down");
            Reply::Nothing
        }
        ["activity"] => {
            keeper.activity();
            Reply::Nothing
        }
        ["screen", state @ ("awake" | "asleep")] => {
            keeper.set_screen_awake(*state == "awake");
            Reply::Nothing
        }
        ["status"] => Reply::Line(keeper.status().to_string()),
        // Saves the lock screen's next frame, to check its look remotely.
        ["dump", path] => {
            keeper.dump(path);
            Reply::Line("ok".into())
        }
        _ => Reply::Line(format!("error: unknown command {}", words.join(" "))),
    }
}

/// Sends one command to the running timekeeper and prints its reply; returns the exit code.
pub fn send(path: &Path, line: &str) -> std::io::Result<i32> {
    let mut stream = UnixStream::connect(path)?;
    stream.write_all(format!("{line}\n").as_bytes())?;
    stream.shutdown(std::net::Shutdown::Write)?;
    let mut reply = String::new();
    BufReader::new(stream).read_line(&mut reply)?;
    let reply = reply.trim();
    println!("{reply}");
    Ok(i32::from(reply.starts_with("error")))
}
