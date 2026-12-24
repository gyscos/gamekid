//! The client against the real service, in-process on a local port.

use std::sync::Arc;

use argon2::password_hash::{PasswordHasher, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use gamekid_admin::app::{App, Options, system_clock};
use gamekid_admin::store::Store;
use gamekid_admin_api::{FirstCartridge, GameEdit, NewPlayer, PlayerFields, WaitState};
use gamekid_admin_client::{Client, Error, HistoryQuery, Refusal};
use gamekid_core::{
    Access, Audience, Caps, CartridgeUid, Catalog, CatalogGame, Game, GameKind, Handover, PlayerId,
    SegmentsRequest, UnknownCartridge,
};

const PASSWORD: &str = "test password";
const KID_CAPS: Caps = Caps {
    session_min: 30,
    daily_min: 60,
    wait_min: 20,
};

/// A cheap argon2 hash (tests only).
fn quick_hash(password: &str) -> String {
    let params = Params::new(64, 1, 1, None).unwrap();
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let salt = SaltString::encode_b64(b"fixed test salt!").unwrap();
    argon2
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string()
}

/// Starts the service on a free local port, in a background thread; returns its base URL.
fn start_service() -> String {
    let clock = system_clock();
    let store = Store::open_in_memory(clock()).unwrap();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base_url = format!("http://{}", listener.local_addr().unwrap());
    let options = Options {
        public_url: base_url.clone(),
        password_hash: quick_hash(PASSWORD),
        report_schedule: "sun 20:00".parse().unwrap(),
    };
    let app = Arc::new(App::new(store, clock, options, None, None));
    listener.set_nonblocking(true).unwrap();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            axum::serve(listener, gamekid_admin::router(app))
                .await
                .unwrap();
        });
    });
    base_url
}

/// A console with `token` reports that it just read the unknown cartridge `uid`.
fn console_reads(base_url: &str, token: &str, uid: &str) {
    let request = SegmentsRequest {
        epoch: "e_1".to_owned(),
        segments: vec![],
        unknown_cartridge: Some(UnknownCartridge {
            uid: CartridgeUid(uid.to_owned()),
            seen_at: system_clock()(),
        }),
        status: None,
    };
    let response = ureq::post(format!("{base_url}/api/device/segments"))
        .header("Authorization", format!("Bearer {token}"))
        .send_json(&request)
        .unwrap();
    assert_eq!(response.status(), 200);
}

fn kid_fields() -> PlayerFields {
    PlayerFields {
        name: "Kid".to_owned(),
        colour: [154, 92, 200],
        caps: Some(KID_CAPS),
    }
}

fn refusal(result: Result<impl std::fmt::Debug, Error>) -> Refusal {
    match result {
        Err(Error::Refused { refusal, .. }) => refusal,
        other => panic!("not refused: {other:?}"),
    }
}

/// Logs in to a new service; returns its base URL and the client.
fn logged_in() -> (String, Client) {
    let base_url = start_service();
    let client = Client::log_in(&format!("{base_url}/"), PASSWORD).unwrap();
    (base_url, client)
}

#[test]
fn login_and_logout() {
    let base_url = start_service();
    assert!(matches!(
        Client::log_in(&base_url, "wrong"),
        Err(Error::WrongPassword)
    ));
    assert!(matches!(
        Client::log_in("http://127.0.0.1:1", PASSWORD),
        Err(Error::Network(_))
    ));
    let client = Client::log_in(&format!("{base_url}/"), PASSWORD).unwrap();
    assert_eq!(client.base_url(), base_url);
    client.dashboard().unwrap();
    let clone = client.clone();
    client.log_out().unwrap();
    assert!(matches!(clone.dashboard(), Err(Error::LoggedOut)));
}

#[test]
fn players_cartridges_and_waits() {
    let (base_url, client) = logged_in();
    // A console reads a cartridge; a new player gets it.
    let console = client.create_console("gk2000").unwrap();
    assert_eq!(console.service_url, base_url);
    console_reads(&base_url, &console.token, "a1a1");
    let board = client.dashboard().unwrap();
    assert_eq!(board.unknown_cartridges[0].uid.as_str(), "a1a1");
    assert_eq!(board.unknown_cartridges[0].console, "gk2000");
    let kid = client
        .create_player(&NewPlayer {
            fields: kid_fields(),
            cartridge: FirstCartridge::Uid(board.unknown_cartridges[0].uid.clone()),
        })
        .unwrap();
    let taken = NewPlayer {
        fields: kid_fields(),
        cartridge: FirstCartridge::Uid(CartridgeUid("a1a1".to_owned())),
    };
    assert_eq!(refusal(client.create_player(&taken)), Refusal::Conflict);

    // Another one waits for the next cartridge.
    let parent_fields = PlayerFields {
        name: "Parent".to_owned(),
        colour: [200, 160, 60],
        caps: None,
    };
    let parent = client
        .create_player(&NewPlayer {
            fields: parent_fields.clone(),
            cartridge: FirstCartridge::Next,
        })
        .unwrap();
    assert!(matches!(
        client.wait().unwrap(),
        Some(WaitState::Waiting { .. })
    ));
    console_reads(&base_url, &console.token, "c0c0");
    let done = WaitState::Done {
        player_id: parent.clone(),
        uid: CartridgeUid("c0c0".to_owned()),
    };
    assert_eq!(client.wait().unwrap(), Some(done));
    client.start_wait(&parent).unwrap();
    client.stop_wait().unwrap();
    assert_eq!(client.wait().unwrap(), None);

    // Edits.
    let renamed = PlayerFields {
        name: "Grown-up".to_owned(),
        ..parent_fields
    };
    client.update_player(&parent, &renamed).unwrap();
    let no_name = PlayerFields {
        name: String::new(),
        ..renamed
    };
    assert_eq!(
        refusal(client.update_player(&parent, &no_name)),
        Refusal::Invalid
    );
    let spare = CartridgeUid("d0d0".to_owned());
    client.assign_cartridge(&spare, &kid).unwrap();
    assert_eq!(
        refusal(client.assign_cartridge(&spare, &parent)),
        Refusal::Conflict
    );
    client.unassign_cartridge(&spare).unwrap();
    client.reset_day(&kid).unwrap();
    let board = client.dashboard().unwrap();
    assert_eq!(board.player(&parent).unwrap().player.name, "Grown-up");
    assert_eq!(
        board.player(&kid).unwrap().player.cartridges,
        vec![CartridgeUid("a1a1".to_owned())]
    );
    assert!(board.player(&kid).unwrap().player.reset_at.is_some());
    client.remove_player(&kid).unwrap();
    assert_eq!(refusal(client.remove_player(&kid)), Refusal::NotFound);
}

#[test]
fn consoles_history_reports_and_settings() {
    let (_, client) = logged_in();
    let console = client.create_console("gk2000").unwrap();
    assert_eq!(refusal(client.create_console("gk2000")), Refusal::Conflict);
    let renewed = client.renew_token(&console.device_id).unwrap();
    assert_ne!(renewed.token, console.token);
    client.revoke_console(&console.device_id).unwrap();
    let consoles = client.consoles().unwrap();
    assert!(!consoles.consoles[0].has_token);

    let query = HistoryQuery {
        days: 7,
        player: None,
    };
    assert_eq!(client.history(&query).unwrap().days, vec![]);
    let too_long = HistoryQuery {
        days: 1000,
        player: None,
    };
    assert_eq!(refusal(client.history(&too_long)), Refusal::Invalid);
    assert_eq!(client.reports().unwrap().reports, vec![]);
    assert_eq!(refusal(client.report(1)), Refusal::NotFound);

    let mut settings = client.settings().unwrap();
    assert!(!settings.is_mqtt_enabled);
    settings.play.idle_lock_min = 5;
    client.update_settings(&settings.play).unwrap();
    assert_eq!(client.settings().unwrap().play.idle_lock_min, 5);
    settings.play.timezone = "Mars/Olympus".to_owned();
    assert_eq!(
        refusal(client.update_settings(&settings.play)),
        Refusal::Invalid
    );
}

#[test]
fn games() {
    let (base_url, client) = logged_in();
    let console = client.create_console("gk2000").unwrap();
    let game = Game {
        kind: GameKind::Retroarch,
        id: "SNES/A & B (USA).zip".to_owned(),
        name: "A & B".to_owned(),
    };
    let catalog = Catalog {
        hash: "h1".to_owned(),
        games: vec![CatalogGame {
            game: game.clone(),
            system: "SNES".to_owned(),
            is_installed: true,
        }],
    };
    ureq::put(format!("{base_url}/api/device/catalog"))
        .header("Authorization", format!("Bearer {}", console.token))
        .send_json(&catalog)
        .unwrap();
    let edit = |audience| GameEdit {
        key: game.key(),
        access: Some(Access {
            audience,
            handover: Handover::Close,
        }),
    };
    client.edit_games(vec![edit(Audience::Everyone)]).unwrap();
    let listed = client.games().unwrap().games;
    assert_eq!(listed[0].game, game);
    assert_eq!(listed[0].access, edit(Audience::Everyone).access);
    let stranger = Audience::Only(vec![PlayerId("p_nobody".to_owned())]);
    assert_eq!(
        refusal(client.edit_games(vec![edit(stranger)])),
        Refusal::Invalid
    );
}
