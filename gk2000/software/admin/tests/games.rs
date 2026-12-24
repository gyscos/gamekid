//! Games: the consoles' catalogs, and which games are enabled for whom.

mod common;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::{ApiLogin, Harness, MONDAY_15H, body_json};
use gamekid_admin::import::{import_games, import_ratings};
use gamekid_admin_api::{ErrorBody, GameEdit, GameEdits, GameInstall, GameList, GameState, Likelihood, Rating};
use gamekid_core::{
    Access, Audience, Catalog, CatalogGame, Document, Game, GameKey, GameKind, Handover, PlayerId, SegmentsRequest,
    SegmentsResponse,
};

const KIRBY: &str = "Nintendo - SNES/Kirby Super Star (USA).zip";
const HIKE: &str = "1055540";

fn game(kind: GameKind, id: &str, name: &str, system: &str, is_installed: bool) -> CatalogGame {
    CatalogGame {
        game: Game { kind, id: id.to_owned(), name: name.to_owned() },
        system: system.to_owned(),
        is_installed,
    }
}

fn catalog() -> Catalog {
    Catalog {
        hash: "h1".to_owned(),
        games: vec![
            game(GameKind::Retroarch, KIRBY, "Kirby Super Star", "SNES", true),
            game(GameKind::Steam, HIKE, "A Short Hike", "Steam", false),
        ],
    }
}

fn key(kind: GameKind, id: &str) -> GameKey {
    GameKey { kind, id: id.to_owned() }
}

fn edit(key: GameKey, audience: Audience, handover: Handover) -> GameEdit {
    GameEdit { key, access: Some(Access { audience, handover }) }
}

fn console_request(method: Method, path: &str, token: &str, body: &impl serde::Serialize) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(serde_json::to_string(body).unwrap()))
        .unwrap()
}

async fn send_catalog(harness: &Harness, token: &str, catalog: &Catalog) -> StatusCode {
    harness.send(console_request(Method::PUT, "/api/device/catalog", token, catalog)).await.status()
}

/// What the service says that it holds from the console.
async fn catalog_hash(harness: &Harness, token: &str) -> Option<String> {
    let request = SegmentsRequest { epoch: "e_1".to_owned(), segments: vec![], unknown_cartridge: None, status: None };
    let response = harness.send(console_request(Method::POST, "/api/device/segments", token, &request)).await;
    body_json::<SegmentsResponse>(response).await.catalog_hash
}

async fn document(harness: &Harness, token: &str) -> Document {
    let request =
        Request::get("/api/device/config").header(header::AUTHORIZATION, format!("Bearer {token}")).body(Body::empty()).unwrap();
    body_json(harness.send(request).await).await
}

async fn games(harness: &Harness, api: &ApiLogin) -> Vec<GameState> {
    body_json::<GameList>(harness.send(api.call(Method::GET, "/api/admin/games")).await).await.games
}

async fn edit_games(harness: &Harness, api: &ApiLogin, games: Vec<GameEdit>) -> StatusCode {
    harness.send(api.send(Method::PUT, "/api/admin/games", &GameEdits { games })).await.status()
}

#[tokio::test]
async fn a_console_sends_its_catalog() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    let first = harness.add_console("gk2000").token;
    let second = harness.add_console("gk3000").token;
    assert_eq!(send_catalog(&harness, "wrong", &catalog()).await, StatusCode::UNAUTHORIZED);
    assert_eq!(catalog_hash(&harness, &first).await, Some(String::new()));
    assert_eq!(send_catalog(&harness, &first, &catalog()).await, StatusCode::NO_CONTENT);
    assert_eq!(catalog_hash(&harness, &first).await.as_deref(), Some("h1"));
    assert_eq!(catalog_hash(&harness, &second).await, Some(String::new()));

    let hike_only = Catalog {
        hash: "h2".to_owned(),
        games: vec![game(GameKind::Steam, HIKE, "A Short Hike", "Steam", true)],
    };
    send_catalog(&harness, &second, &hike_only).await;
    let listed = games(&harness, &api).await;
    assert_eq!(listed.iter().map(|state| state.game.name.as_str()).collect::<Vec<_>>(), ["A Short Hike", "Kirby Super Star"]);
    assert_eq!(
        listed[0].installs,
        [
            GameInstall { console: "gk2000".to_owned(), is_installed: false },
            GameInstall { console: "gk3000".to_owned(), is_installed: true },
        ]
    );
    assert!(listed.iter().all(|state| state.access.is_none()), "games are off until the parents enable them");

    // A new catalog replaces the console's old one.
    send_catalog(&harness, &first, &hike_only).await;
    assert_eq!(games(&harness, &api).await.len(), 1);
    assert_eq!(catalog_hash(&harness, &first).await.as_deref(), Some("h2"));
}

#[tokio::test]
async fn a_large_catalog_is_stored() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    let token = harness.add_console("gk2000").token;
    let games_sent: Vec<CatalogGame> = (0..5000)
        .map(|index| game(GameKind::Steam, &index.to_string(), &format!("A game with a rather long title {index}"), "Steam", false))
        .collect();
    assert_eq!(send_catalog(&harness, &token, &Catalog { hash: "big".to_owned(), games: games_sent }).await, StatusCode::NO_CONTENT);
    assert_eq!(games(&harness, &api).await.len(), 5000);
}

#[tokio::test]
async fn enabled_games_reach_the_consoles() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let api = harness.api_login().await;
    let token = harness.add_console("gk2000").token;
    send_catalog(&harness, &token, &catalog()).await;
    let before = document(&harness, &token).await;
    assert_eq!(before.games, Some(vec![]));

    let kirby = edit(key(GameKind::Retroarch, KIRBY), Audience::Everyone, Handover::Continue);
    let hike = edit(key(GameKind::Steam, HIKE), Audience::Only(vec![family.parent.clone()]), Handover::Close);
    assert_eq!(edit_games(&harness, &api, vec![kirby, hike]).await, StatusCode::NO_CONTENT);
    let after = document(&harness, &token).await;
    assert!(after.rev > before.rev, "the long-poll sees the change");
    let enabled = after.games.unwrap();
    assert_eq!(enabled.len(), 2);
    assert_eq!(enabled[0].access, Access { audience: Audience::Everyone, handover: Handover::Continue });
    assert_eq!(enabled[1].access.handover, Handover::Close);
    assert!(enabled[1].access.audience.includes(&family.parent));
    assert!(!enabled[1].access.audience.includes(&family.kid));

    // A new access replaces the old one; none switches the game off.
    let hike = edit(key(GameKind::Steam, HIKE), Audience::Only(vec![family.kid.clone()]), Handover::Continue);
    let kirby_off = GameEdit { key: key(GameKind::Retroarch, KIRBY), access: None };
    edit_games(&harness, &api, vec![hike, kirby_off]).await;
    let enabled = document(&harness, &token).await.games.unwrap();
    assert_eq!(enabled.len(), 1);
    assert_eq!(enabled[0].access.audience, Audience::Only(vec![family.kid]));
}

#[tokio::test]
async fn a_removed_player_leaves_the_games() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let api = harness.api_login().await;
    let token = harness.add_console("gk2000").token;
    let hike = edit(key(GameKind::Steam, HIKE), Audience::Only(vec![family.kid.clone()]), Handover::Close);
    edit_games(&harness, &api, vec![hike]).await;
    harness.app.remove_player(&family.kid).unwrap();
    let after = document(&harness, &token).await;
    assert_eq!(after.games.as_ref().unwrap()[0].access.audience, Audience::Only(vec![]), "nobody, not everyone");
    assert_eq!(after.problems(), vec![]);
}

#[tokio::test]
async fn a_refused_edit_changes_nothing() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    let token = harness.add_console("gk2000").token;
    let kirby = edit(key(GameKind::Retroarch, KIRBY), Audience::Everyone, Handover::Continue);
    let stranger = edit(key(GameKind::Steam, HIKE), Audience::Only(vec![PlayerId("p_nobody".to_owned())]), Handover::Close);
    let request = api.send(Method::PUT, "/api/admin/games", &GameEdits { games: vec![kirby.clone(), stranger] });
    let response = harness.send(request).await;
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    assert!(body_json::<ErrorBody>(response).await.error.contains("unknown player p_nobody"));
    assert_eq!(edit_games(&harness, &api, vec![kirby.clone(), kirby.clone()]).await, StatusCode::BAD_REQUEST);
    let nameless = edit(key(GameKind::Steam, ""), Audience::Everyone, Handover::Continue);
    assert_eq!(edit_games(&harness, &api, vec![kirby, nameless]).await, StatusCode::BAD_REQUEST);
    assert_eq!(document(&harness, &token).await.games, Some(vec![]));
}

#[tokio::test]
async fn an_enabled_game_without_a_catalog_is_listed() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    edit_games(&harness, &api, vec![edit(key(GameKind::Steam, HIKE), Audience::Everyone, Handover::Continue)]).await;
    let listed = games(&harness, &api).await;
    assert_eq!(listed.len(), 1);
    assert_eq!((listed[0].game.name.as_str(), listed[0].installs.len()), (HIKE, 0));
    assert!(listed[0].access.is_some());
}

#[tokio::test]
async fn import_of_games_conf() {
    let harness = Harness::new(MONDAY_15H);
    let family = harness.family();
    let api = harness.api_login().await;
    let private = edit(key(GameKind::Steam, HIKE), Audience::Only(vec![family.parent]), Handover::Close);
    edit_games(&harness, &api, vec![private.clone()]).await;
    let text = "# Games\nsnes  Nintendo - SNES/Kirby Super Star (USA).zip\n\n# gba  Off.zip\nsteam 1055540 A Short Hike\n\
                scummvm freddi-win-fr 283940 Marine Malice\n";
    let enabled = import_games(&mut harness.app.store(), text).unwrap();
    assert_eq!(enabled, [key(GameKind::Retroarch, KIRBY), key(GameKind::Scummvm, "freddi-win-fr")]);
    let games = harness.app.store().configuration().unwrap().games.unwrap();
    assert_eq!(games.len(), 3);
    let hike = games.iter().find(|game| game.key.id == HIKE).unwrap();
    assert_eq!(Some(&hike.access), private.access.as_ref(), "an enabled game stays as it is");
    assert!(import_games(&mut harness.app.store(), "snes\n").is_err());
}

#[tokio::test]
async fn import_of_ratings() {
    let harness = Harness::new(MONDAY_15H);
    let api = harness.api_login().await;
    for name in ["gk2000", "gk3000"] {
        let token = harness.add_console(name).token;
        send_catalog(&harness, &token, &catalog()).await;
    }
    assert!(games(&harness, &api).await.iter().all(|state| state.rating.is_none()));
    let header = "kind\tid\tname\tcontrols\txbox\tn100\tnote\n";
    let text = format!(
        "{header}steam\t{HIKE}\tA Short Hike\tmaybe\tyes\tno\tslow\nretroarch\t{KIRBY}\tKirby\tyes\tyes\tyes\t\nsteam\t1\tUnknown\tno\tno\tno\t\n"
    );
    assert_eq!(import_ratings(&mut harness.app.store(), &text).unwrap(), 3);
    let listed = games(&harness, &api).await;
    let slow = Rating { controls: Likelihood::Maybe, xbox: Likelihood::Yes, n100: Likelihood::No, note: "slow".to_owned() };
    assert_eq!(listed.len(), 2, "a rating alone doesn't list a game");
    assert_eq!(listed[0].rating, Some(slow));

    // A later table replaces the ratings of its games only.
    let text = format!("{header}steam\t{HIKE}\tA Short Hike\tyes\tyes\tyes\t\n");
    import_ratings(&mut harness.app.store(), &text).unwrap();
    let listed = games(&harness, &api).await;
    assert_eq!(listed[0].rating.as_ref().unwrap().n100, Likelihood::Yes);
    assert!(listed[1].rating.is_some());

    // A wrong line changes nothing.
    let text = format!("{header}steam\t{HIKE}\tA Short Hike\tno\tno\tno\t\nsteam\t2\tB\tyes\tperhaps\tyes\t\n");
    let error = import_ratings(&mut harness.app.store(), &text).unwrap_err().to_string();
    assert!(error.contains("line 3") && error.contains("perhaps"), "{error}");
    assert_eq!(games(&harness, &api).await[0].rating.as_ref().unwrap().n100, Likelihood::Yes);
    assert!(import_ratings(&mut harness.app.store(), "kind\tid\n").is_err());
}
