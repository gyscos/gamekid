# GameKid admin: the parents' JSON API

The parents' service has two front ends: the admin page (HTML) and this JSON API under
`/api/admin/...`. The terminal UI [`gamekid-admin-tui`](../admin-tui) uses the API through the
client library [`gamekid-admin-client`](../admin-client). Both front ends call the same service
logic, so the rules and the error messages are the same.

The Rust types of every request and answer are in the crate
[`gamekid-admin-api`](../admin-api/src/lib.rs). The service and the client both use them. Times
are epoch seconds (float, UTC), and durations are seconds unless the name says otherwise, as in
[PROTOCOL.md](PROTOCOL.md). Players (`Player`, `Caps`, `Standing`, `Play`) have the shapes of
the console protocol in [`gamekid-core`](../core/src/protocol.rs).

## Auth

```
POST /api/admin/login      {"password": "..."}
-> 200 {"token": "<hex>", "expires_at": 1767225600.0}
-> 401 {"error": "wrong password"}
```

- The password is the parents' password of the admin page (the argon2 hash in
  `GAMEKID_ADMIN_PASSWORD_HASH_FILE`).
- Every other endpoint needs `Authorization: Bearer <token>`. The token is a session of the admin
  page: it also works as the page's session cookie, and it expires after 30 days.
- A wrong password costs 1 s, and the service checks one login at a time.
- `POST /api/admin/logout` ends the session (`204`).
- Without a valid session, every endpoint answers `401 {"error": "log in first (the session is
  over or unknown)"}`. A console token never opens a parent session.

## Errors

An error answer has a status and a JSON body `{"error": "<message for the parents>"}`.

| Status | Meaning |
|---|---|
| `400` | The request is not valid: an empty name, a cap out of range, a UID that is not normalized, an unknown timezone, a malformed path or query. |
| `401` | No session, or a wrong password at login. |
| `404` | No such player, console or report. |
| `409` | A conflict: the cartridge belongs to another player, or a console has this name. |
| `415`, `422` | The body is not JSON, or it does not have the expected shape (axum's message). |
| `500` | A database error. The service logs it. |

A refused request changes nothing. For example, a new player with a cartridge that another
player has is not created.

## Endpoints

| Request | Body | Answer |
|---|---|---|
| `GET /api/admin/dashboard` | | `200` `Dashboard` |
| `POST /api/admin/players` | `NewPlayer` | `201 {"id": "p_..."}` |
| `PUT /api/admin/players/{id}` | `PlayerFields` | `204` |
| `DELETE /api/admin/players/{id}` | | `204` |
| `POST /api/admin/players/{id}/reset` | | `204`: play before now no longer counts |
| `POST /api/admin/players/{id}/wait` | | `200` `WaitState` (`waiting`) |
| `GET /api/admin/wait` | | `200` `WaitState`, or `null` |
| `DELETE /api/admin/wait` | | `204` |
| `POST /api/admin/cartridges` | `{"uid": "04a1b2", "player_id": "p_..."}` | `204` |
| `DELETE /api/admin/cartridges/{uid}` | | `204` |
| `GET /api/admin/consoles` | | `200` `ConsoleList` |
| `POST /api/admin/consoles` | `{"name": "gk3000"}` | `201` `ConsoleToken` |
| `POST /api/admin/consoles/{id}/token` | | `200` `ConsoleToken`: a new token replaces the old one |
| `DELETE /api/admin/consoles/{id}/token` | | `204`: the console can no longer connect |
| `GET /api/admin/games` | | `200` `GameList` |
| `PUT /api/admin/games` | `GameEdits` | `204`: all the edits, or none |
| `GET /api/admin/history?days=7&player=p_...` | | `200` `History` |
| `GET /api/admin/reports` | | `200` `ReportList` |
| `GET /api/admin/reports/{id}` | | `200` `FullReport` |
| `GET /api/admin/settings` | | `200` `Settings` |
| `PUT /api/admin/settings` | `PlaySettings` | `204` |

Every edit tells the consoles at once (the configuration long-poll of PROTOCOL.md), as an edit
on the admin page does.

### Dashboard

```json
{
  "now": 1767200000.0,
  "day_start": "04:00",
  "timezone": "America/New_York",
  "players": [
    {
      "id": "p_1", "name": "Robin", "colour": [154, 92, 200],
      "caps": {"session_min": 30, "daily_min": 60, "wait_min": 30},
      "cartridges": ["04a1b2c3d4e5f6"], "reset_at": null,
      "standing": {"today_s": 600.0, "session_s": 600.0, "availability": "free",
                   "left_s": 1200.0, "session_left_s": 1200.0, "day_left_s": 3000.0, "back_at": null},
      "playing_on": "gk2000"
    }
  ],
  "consoles": [
    {"id": "d_1", "name": "gk2000", "created_at": 1767000000.0, "last_seen": 1767199990.0,
     "skew_s": 0.4, "status": {"playing": "p_1", "clock": 1767199990.4, "config_rev": 12, "config_error": null},
     "status_at": 1767199990.0, "has_token": true}
  ],
  "unknown_cartridges": [
    {"uid": "0a1b2c3d", "device_id": "d_1", "console": "gk2000", "seen_at": 1767199900.0}
  ],
  "wait": null,
  "problems": []
}
```

- `players[]` is a `Player` with its `standing` now (`availability`: `free`, `waiting` or
  `day_over`), and the console that it plays on, if any. `caps: null` is an unlimited player.
- `unknown_cartridges` holds the last unknown cartridge that each console read. `seen_at` is on
  the service's clock (the service corrects the console's skew).
- `problems` holds texts for the parents, such as a console with a clock that is wrong.

### Players and cartridges

`PlayerFields` is `{"name", "colour": [r, g, b], "caps": {...} or null}`. Caps are from 1 to
1440 minutes. `NewPlayer` is `PlayerFields` and a first cartridge:

- `"cartridge": {"kind": "uid", "uid": "04a1b2c3d4e5f6"}`: this cartridge.
- `"cartridge": {"kind": "next"}`: the next new cartridge that a console reads (the player waits
  for it, as with `POST /players/{id}/wait`).
- `"cartridge": {"kind": "later"}`: none for now.

A UID in a request must be normalized: lowercase hex digits, without separators. The client
normalizes typed text with `gamekid_admin_api::normalize_uid`.

### Waiting for the next cartridge

`POST /players/{id}/wait` makes the player wait for 15 min. Then the first unknown cartridge that
a console reads becomes the player's. A new wait replaces the wait of another player.
`GET /wait` gives the state of the latest wait, with a `state` tag:

```json
{"state": "waiting", "player_id": "p_1", "since": 1767200000.0, "until": 1767200900.0}
{"state": "done", "player_id": "p_1", "uid": "0e0f1011"}
{"state": "expired", "player_id": "p_1", "until": 1767200900.0}
```

`DELETE /wait` stops the wait. Then `GET /wait` gives `null`. Poll `GET /wait` (every 2 s, for
example) to see when a console reads the cartridge.

### Consoles

`ConsoleList` is `{"consoles": [Console], "epochs": [{"device_id", "epoch", "acked_seq",
"highest_seq"}]}`. An epoch is a console's play log (PROTOCOL.md): `highest_seq` above
`acked_seq` means that segments are missing.

`ConsoleToken` is `{"device_id", "token", "service_url"}`. This is the only time that the token
is visible: the service keeps only its hash. Put the token and the URL in the console's
`/etc/gamekid/admin.toml` (`gamekid_admin_api::format::admin_toml` writes the lines).

### Games

`GameList` has every game of the consoles' catalogs (PROTOCOL.md), and the enabled games that no
console has any more, by name:

```json
{"games": [
  {"kind": "steam", "id": "1055540", "name": "A Short Hike", "system": "Steam",
   "installs": [{"console": "gk2000", "is_installed": true}],
   "access": {"audience": ["p_1"], "handover": "close"},
   "rating": {"controls": "yes", "xbox": "yes", "n100": "maybe", "note": "slow in towns"}}]}
```

`rating` holds rough guesses, not test results (`yes`, `maybe` or `no`): playable with the GameKid's
own controls, playable with an Xbox controller, fast enough on an Intel N100. It is `null` for a game
that nobody rated. `gamekid-admin import-ratings` sets it.

`access: null` is a game that is off. `audience` and `handover` are those of PROTOCOL.md. A
`GameEdits` sets the access of some games: `{"games": [{"kind", "id", "access"}]}`, where `access: null`
switches the game off. The service refuses a game that is there twice, and an unknown player.

### History

`days` is from 1 to 92 (default 7). `player` filters on one player. The answer has the play days
that had play, latest first:

```json
{"days": [{"day": "2026-12-20", "played_s": 3600.0, "plays": [
  {"player_id": "p_1", "start": 1767200000.0, "end": 1767203600.0, "played_s": 3600.0, "is_open": false,
   "game": {"kind": "retroarch", "id": "snes/game.sfc", "name": "A game"},
   "player": "Robin", "device_id": "d_1", "console": "gk2000"}]}]}
```

### Reports

`ReportList` is `{"reports": [ReportSummary]}`, latest first. A summary is `{"id",
"window_start", "window_end", "generated_at", "amended_at", "delivered_at"}`. `FullReport` is the
summary and a `body`: per player, the total, the per-game totals and each day's sessions. It also
has a note per console (`"coverage": "complete"`, `"missing_since"` with `last_seen`, or
`"never_seen"`). The weekly report on the admin page shows the same data.

### Settings

`Settings` is `PlaySettings` (`{"day_start": "04:00", "idle_lock_min": 10, "timezone":
"America/New_York"}`) and two values that come from the service's environment, which the API
cannot change: `report_at` (`"sun 20:00"`) and `is_mqtt_enabled`. `PUT /settings` takes a
`PlaySettings`. The idle lock is from 1 to 1440 minutes, and the timezone is an IANA name.
