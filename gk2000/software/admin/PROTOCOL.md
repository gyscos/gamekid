# GameKid admin: console <-> service protocol

The GameKid consoles (gk2000 today, a second one later) enforce play limits locally. One service,
`gamekid-admin` (a TrueNAS custom app), is the only place where players, cartridges, caps, resets
and each player's games are edited, and the archive of all play. A console reads the configuration from it
(read-only) and reports play to it as idempotent segments. Each side keeps working when the other
is unreachable: the console on its last configuration and its own play log, the service on what it
has received.

All times are epoch seconds (float, UTC). Durations are seconds unless the name says otherwise.
JSON over HTTPS: Traefik terminates TLS in front of the service, which itself speaks plain HTTP.
Names and NFC UIDs are private: they live only in the service's database and in
the console's /var, never in this repository.

## Auth

- Console: `Authorization: Bearer <token>`. One token per console, created on the service's admin
  page; the token identifies the console (`device_id`). On the console it lives in
  `/etc/gamekid/admin.toml` (not in the repo) with the service URL. A console token can only use
  the `/api/device/...` endpoints.
- Parent: the admin page, behind a password login (session cookie), or the parents' JSON API
  ([ADMIN_API.md](ADMIN_API.md)) with a bearer token from the same password. Never a console token.

## Configuration (service -> console)

```
GET /api/device/config?rev=<N>&wait=<S>
```

- Without `rev`, or with a `rev` different from the current one: `200` with the document at once.
- With the current `rev`: the service holds the request up to `wait` seconds (at most 60) and
  answers `200` as soon as the document changes (a configuration edit, or new or longer play from
  another console), else `204` when the time is up. The console
  then asks again at once; on a network error it backs off (2 s doubling to 60 s).
- Each request carries `X-Device-Time: <epoch>`; the service records it with the time of receipt
  (last seen, clock skew).

Document (whole state; a console replaces its cached copy with each valid one):

```json
{
  "rev": 12,
  "day_start": "04:00",
  "idle_lock_min": 10,
  "timezone": "America/New_York",
  "players": [
    {
      "id": "p_3f9c2a71",
      "name": "…",
      "colour": [150, 92, 200],
      "caps": {"session_min": 5, "daily_min": 15, "wait_min": 20},
      "cartridges": ["04a1b2c3"],
      "reset_at": 1797638400.0
    }
  ],
  "remote_play": [
    {"key": "gk3000/e_77aa/12", "device": "gk3000", "player_id": "p_3f9c2a71", "start": 1797640000.0,
     "end": 1797640300.0, "played_s": 300.0, "is_open": false,
     "game": {"kind": "steam", "id": "1055540", "name": "A Short Hike"}}
  ],
  "games": [
    {"kind": "retroarch", "id": "Nintendo - SNES/Kirby Super Star (USA).zip",
     "audience": "everyone", "handover": "continue"},
    {"kind": "steam", "id": "1055540", "audience": ["p_3f9c2a71"], "handover": "close"}
  ]
}
```

- `id`: opaque, stable, never reused. Everything (segments, HA entities) refers to players by id;
  names can change.
- `caps: null` means unlimited. Any player may be unlimited (a parents' "master key" is just
  such a player); zero, one or several are valid. Unlimited players' play is segments like
  anyone's and is reported the same way; their sessions end at a 20 min break (they have no wait).
- `cartridges`: NFC tag UIDs, lower-case hex. A UID belongs to at most one player.
- `reset_at`: only play after this moment counts, for the daily total, the session and the wait
  ("forgive everything played before"); `null` if never reset. Idempotent. A segment that spans
  `reset_at` counts only its part after it (its `played_s` spread evenly over `start..end`), and
  that part starts a new session.
- `rev` changes on every edit and whenever `remote_play` changes; it is only a change detector.
- `remote_play`: the play that the service holds from the OTHER consoles, so that the kids' limits
  are shared between consoles while they are online. It covers every segment (closed or open) of
  other consoles that ended after `now - 48 h`, in the segment format below plus `"device"` (the
  other console's name) and without `seq`/`epoch`; the key `"key"` is an opaque string, stable
  for a segment, so the console can replace a growing open segment. The console counts it exactly
  like its own play (same rules, same `reset_at`). An offline console only sees what it had
  received; the service's view is the union. Only segments of players in the document are listed.
  A segment ageing out of the 48 h window does not change `rev` (it no longer matters for any
  limit).
- `games`: the enabled games, by `kind` and `id` as in a segment's `game`; every other game is off. A
  console ignores the games that it does not have. An absent field means a service older than it.
  - `audience`: `"everyone"` (future players too), or the ids of the players who see the game. An empty
    list is nobody.
  - `handover`: what happens to the paused game when another player logs in. `continue`: they go on
    with it, if they see it. `close`: it closes first.
- Planned, not built yet: per-player bonus grants, "+N minutes" on a given play day (today or a
  scheduled date), as a list `"bonuses": [{"day": "2026-12-24", "minutes": 30}]` added to the
  daily cap of that day. Keep the usage code and the document structured so this is an addition,
  not a rewrite; consoles must ignore unknown fields.
- A player absent from the document no longer exists for the console (it locks at once if that
  player is playing).
- A console that knows no player (none in its document, or no document yet) stays unlocked and
  records nothing: unlimited, unaccounted play, as before play limits existed.

Validity (the service refuses to save a configuration that fails it; the console keeps its cached
copy and reports the error if a document fails it):
- ids non-empty and unique; cartridge UIDs unique and lower-case hex; caps all > 0 and <= 1440;
  `day_start` is `HH:MM`; `timezone` is a known IANA name; a game is there once, and its players
  are in the document.
- Nothing about unlimited players: any number of them is valid, and so is a document with no
  players at all.

## Play (console -> service)

```
POST /api/device/segments
```

```json
{
  "epoch": "e_5b1d…",
  "segments": [
    {
      "seq": 41,
      "player_id": "p_3f9c2a71",
      "start": 1797640000.0,
      "end": 1797640312.5,
      "played_s": 290.25,
      "is_open": false,
      "game": {"kind": "retroarch", "id": "snes/Kirby's Dream Land 3.sfc", "name": "Kirby's Dream Land 3"}
    }
  ],
  "unknown_cartridge": {"uid": "a1b2c3d4", "seen_at": 1797640400.0},
  "status": {"playing": "p_3f9c2a71", "clock": 1797640401.2, "config_rev": 12, "config_error": null}
}
```

- `status.playing`: the player whom the console is unlocked for; `null` while it is locked.
- `unknown_cartridge`: the latest cartridge read that belongs to no player; repeated in every
  request until a document assigns it. If a parent waits for a new cartridge for a player, the
  service gives it a cartridge that was read during the wait (`seen_at` corrected for the clock
  skew); the next document assigns it, and the console unlocks for that player at once.

- A segment is one stretch of play by one player in one game, from unlock (or game start) to lock
  (or game end). `played_s` is the counted play (time with a game running, stalls excluded), so it
  can be less than `end - start`.
- `epoch`: random id created with the console's database. A console whose /var was wiped starts a
  new epoch, so its new `seq` numbers never collide with old ones.
- `seq` counts from 1 within an epoch, without gaps.
- Key: `(device_id, epoch, seq)`. The service upserts on it: a segment sent twice, or out of
  order, is harmless. The open segment (`is_open: true`) is re-sent as it grows; the service keeps
  the latest `end`/`played_s` for a key.
- `game.kind`: `retroarch`, `scummvm`, `steam`, `other`. `game.id` is stable for the game
  (ROM path relative to the ROM root, Steam app id, ScummVM target); `game.name` is for display.
- Response: `{"acked_seq": 41, "catalog_hash": "69fe37dd723de8cd"}`. `acked_seq` is the highest `seq` of this `(device_id, epoch)` up to which the
  service holds every segment (0: it holds none). The console sends every segment above it on the
  next request (and the open one), so a service restored from an older backup is refilled
  automatically. A request with no segments is a valid heartbeat that returns the ack. A missing
  `seq` whose next held segment started more than 60 days ago can never come (the console has
  pruned it): the ack moves past it.
- The console POSTs every 30 s (with its status; a heartbeat when it has no segment to send),
  right after each segment closes, and at startup. It keeps its segments 60 days whether
  acknowledged or not.

## Catalog (console -> service)

```
PUT /api/device/catalog
```

```json
{
  "hash": "69fe37dd723de8cd",
  "games": [
    {"kind": "retroarch", "id": "Nintendo - SNES/Kirby Super Star (USA).zip", "name": "Kirby Super Star",
     "system": "SNES", "is_installed": true},
    {"kind": "steam", "id": "70", "name": "Half-Life", "system": "Steam", "is_installed": false}
  ]
}
```

- Every game that the console has or can install, for the parents to choose from. It replaces the
  console's former catalog. Answer: `204`.
- `hash` changes with the games, and is opaque to the service. `catalog_hash` in the answer to
  `/api/device/segments` is the hash that the service holds (empty: none). The console sends its
  catalog when the two differ, so a service restored from a backup gets it again. An answer without
  `catalog_hash` comes from a service older than catalogs: the console sends none.

## What each side computes

- The console enforces limits from its own segments plus `remote_play` plus the configuration: a
  player's day is the play of the current play day (starting at `day_start` in `timezone`) after
  their `reset_at`; sessions and waits likewise. It never needs the service to decide.
- The service computes the same from the segments it holds (all consoles), for display, Home
  Assistant and the weekly report.
- Both sides use the same Rust crate, `gamekid-core` (`../core`: protocol types, validity, usage
  rules). Its tests run the shared cases in `core/usage-cases.json` (inputs: config, segments, now;
  expected: per player played today, session played, availability, left_s, session_left_s,
  day_left_s, back_at; format in the file). The service can lag the console while the console is offline; it shows when it last heard
  from each console.
- A session's wait runs from the end of its last play (the moment the console locked for the cap);
  a day-over player is back at the next day start, or at the end of their session wait if that is
  later.

## Clocks

The console persists the latest wall-clock time it has seen and never uses an earlier one, so a
dead RTC battery can't reopen a day. The service shows the skew between `X-Device-Time` (and
`status.clock`) and its own clock, and warns above 30 s. `reset_at` is stamped by the service.
