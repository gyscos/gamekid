# gamekid-admin

The parents' service for the GameKid consoles: players, their cartridges and caps, resets, the
archive of all play, weekly reports, and Home Assistant entities. Consoles read their
configuration from it and report play to it; the contract is [PROTOCOL.md](PROTOCOL.md). The
play-time rules and protocol types are the shared crate [`gamekid-core`](../core), which the
console's timekeeper uses as well.

One binary (`gamekid-admin`), one SQLite file. It runs as a TrueNAS custom app behind Traefik,
which terminates HTTPS.

## What it does

- **Console API** (`/api/device/...`, console token): the configuration document (long-poll), and
  play segments (idempotent upserts, `acked_seq`). Records each console's last contact, clock
  skew, status and the last unknown cartridge it read.
- **Admin page** (`/`, parents' password): players with today's play and standing (free, waiting
  until, done for the day) and which console they are playing on; consoles and when they were
  last heard from; add, edit (any player can be unlimited, or capped again) and remove players;
  give a player the unknown cartridge that a console just read, or type a UID, or make them wait
  for the next new cartridge that a console reads (15 min; a new player waits by default); reset a player's
  day; console tokens (shown once; a new token replaces the old one, revoke locks a console out);
  play history; weekly reports; settings (day start, idle lock, timezone).
- **Parents' JSON API** (`/api/admin/...`, a bearer token from the parents' password): everything
  that the admin page does, for other front ends. The contract is [ADMIN_API.md](ADMIN_API.md).
  The request and answer types are in the crate [`gamekid-admin-api`](../admin-api), and
  [`gamekid-admin-client`](../admin-client) is a blocking Rust client for it.
- **Terminal UI** ([`gamekid-admin-tui`](../admin-tui), below): the admin page in a terminal,
  through the JSON API. It also shows the consoles' logs from VictoriaLogs.
- **Weekly report**, by default every Sunday at 20:00 local time (`GAMEKID_REPORT_AT`): per player,
  total play, per-game totals, and each day's sessions (start, end, games). Unlimited players are
  reported like anyone. A console not heard from since before the end of the week is named, with
  the time it was last heard from: its play since then is missing. When that play arrives, the
  report is rebuilt and marked amended. A notification (summary and link) goes out over MQTT; a
  Home Assistant automation forwards it to the phones (below).
- **Home Assistant** (MQTT discovery, optional): one device "GameKid" with, per player, "played
  today", "standing", "back at" and "playing" sensors, session/daily/wait numbers (for capped
  players) and a "reset day" button; per console a "last seen" sensor. Entity ids use the opaque
  player and console ids; a removed player's entities are removed. The service publishes them, so
  they work while consoles are off. Topics are listed in [src/ha.rs](src/ha.rs).

## Crates

axum + tokio (HTTP and the config long-poll), rusqlite with the bundled SQLite and sea-query for
typed queries (the same as the timekeeper), askama (HTML templates checked at compile time),
argon2 (password hash), rumqttc (MQTT), clap, jiff (time zones, bundled tz database), tracing. All
mainstream; no JavaScript on the page.

## Configuration

Environment variables (or the same as `--options`, see `gamekid-admin serve --help`):

| Variable | Default | Meaning |
|---|---|---|
| `GAMEKID_PUBLIC_URL` | (required) | Base URL of the page as the parents reach it, e.g. `https://gamekid.example.org`: report links; `https://` makes the login cookie `Secure`. Consoles use the same URL. |
| `GAMEKID_ADMIN_PASSWORD_HASH_FILE` | | File with the parents' password hash (`hash-password`). `GAMEKID_ADMIN_PASSWORD_HASH` holds the hash itself instead. |
| `GAMEKID_DATA_DIR` | `/data` | Directory of `gamekid-admin.sqlite3`. |
| `GAMEKID_LISTEN` | `0.0.0.0:8000` | HTTP address. |
| `GAMEKID_REPORT_AT` | `sun 20:00` | Weekday (`mon`..`sun`) and local time of the weekly report. |
| `GAMEKID_MQTT_HOST`, `_PORT` (1883), `_USERNAME` | | MQTT broker. Without a host: no Home Assistant entities, no report notifications. |
| `GAMEKID_MQTT_PASSWORD_FILE` | | File with the MQTT password (`GAMEKID_MQTT_PASSWORD` holds it instead). |
| `GAMEKID_HA_DISCOVERY` | `true` | Publish the Home Assistant entities (with `false`, MQTT only carries report notifications). |
| `RUST_LOG` | `info` | Log filter. |

The day start, idle lock and timezone are edited on the Settings page (default 04:00, 10 min,
`America/New_York`).

## Setup on TrueNAS

Nothing here is deployed yet; these are the steps.

1. **Directories** (dataset `air/vm` here; adjust): `mkdir -p /mnt/air/vm/gamekid-admin/{data,secrets}`,
   `chown -R 568:568 /mnt/air/vm/gamekid-admin`, `chmod 700 /mnt/air/vm/gamekid-admin/secrets`.
2. **Build** the image on TrueNAS from a checkout of this repository:
   `sudo docker build -f admin/Dockerfile -t gamekid-admin:0.4.0 gk2000/software` (from the repo
   root; the context is the Rust workspace because the service uses `../core`).
3. **Parents' password**: `sudo docker run --rm -it gamekid-admin:0.4.0 hash-password` (asks for
   it), and save the output to `secrets/admin_password_hash` (owner 568, mode 0400). To change the
   password later, replace the file and restart the app.
4. **MQTT** (optional): in Home Assistant, create a local user `gamekid-admin` (the Mosquitto
   add-on accepts HA users) and put its password in `secrets/mqtt_password` (owner 568, mode 0400).
5. **App**: create the custom app from [compose.yaml](compose.yaml) with the real public URL and
   broker host.
6. **HTTPS**: route the public host name to the app in Traefik's file provider, e.g.:

   ```yaml
   http:
     routers:
       gamekid-admin:
         rule: Host(`gamekid.example.org`)
         entryPoints: [websecure]
         service: gamekid-admin
         tls: {}
     services:
       gamekid-admin:
         loadBalancer:
           servers:
             - url: http://truenas:30470
   ```

   The config long-poll holds requests up to 60 s: keep Traefik's response timeouts above that.
7. **Players**: add them on the page, or import the console's former `players.toml` once (every
   player, unlimited ones included, with their cartridges; day start and idle lock too):
   `sudo docker exec -i <container> gamekid-admin import-players /dev/stdin < players.toml`, then
   restart the app. Running it again skips players whose name exists.
8. **Games**: they are off until the parents enable them, in the terminal UI's Games tab. To start from
   a console's `games.conf`, enable its games for everyone once:
   `sudo docker exec -i <container> gamekid-admin import-games /dev/stdin < games.conf`, then restart the
   app. Running it again leaves the enabled games as they are.
   To rate games (what works with which controls, and how fast), import a tab-separated table with the
   columns `kind`, `id`, `controls`, `xbox`, `n100` (yes, maybe or no) and `note`:
   `sudo docker exec -i <container> gamekid-admin import-ratings /dev/stdin < ratings.tsv`. No restart is
   needed. The table can list a family's Steam games: keep it out of this repository.
9. **Consoles**: on the Consoles page, add one per console; the page shows its token once, as the
   lines to put in the console's `/etc/gamekid/admin.toml`. "New token" replaces a lost one (same
   console and history); "Revoke" locks the console out.

### Weekly report notification (Home Assistant automation)

```yaml
alias: GameKid weekly report
triggers:
  - trigger: mqtt
    topic: gamekid-admin/report
actions:
  - action: notify.mobile_app_YOUR_PHONE  # one action per parent's phone
    data:
      title: "{{ trigger.payload_json.title }}"
      message: "{{ trigger.payload_json.message }}"
      data:
        clickAction: "{{ trigger.payload_json.url }}"  # Android
        url: "{{ trigger.payload_json.url }}"  # iOS
```

The message is not retained: a notification published while Home Assistant is down is lost
(the report stays on the page). Delivery goes through `delivery::Delivery`; another channel
(email) would be another implementation of it.

## Backup

Everything is in `data/gamekid-admin.sqlite3` (with its `-wal` file while running). SQLite is
crash-safe, so a ZFS snapshot of the dataset (which captures both files at one instant) is a
consistent backup: the periodic snapshot tasks are enough. For a copy elsewhere:
`sudo docker exec <container> gamekid-admin backup /data/gamekid-admin-backup.sqlite3` writes a
consistent single-file copy while the service runs.

To restore: stop the app, put the copy in place as `gamekid-admin.sqlite3` (and delete any
`-wal`/`-shm` files next to it), start the app. Consoles resend the play that the restored copy
misses (everything above its ack, up to 60 days).

## Running locally

From `gk2000/software` (build output off the root disk):

```sh
export CARGO_TARGET_DIR=/mnt/cargo-target/gamekid-admin/target
cargo build -p gamekid-admin
mkdir -p /mnt/cargo-target/gamekid-admin/run
echo 'a test password' | $CARGO_TARGET_DIR/debug/gamekid-admin hash-password > /mnt/cargo-target/gamekid-admin/run/hash
GAMEKID_DATA_DIR=/mnt/cargo-target/gamekid-admin/run GAMEKID_LISTEN=127.0.0.1:8470 \
  GAMEKID_PUBLIC_URL=http://127.0.0.1:8470 \
  GAMEKID_ADMIN_PASSWORD_HASH_FILE=/mnt/cargo-target/gamekid-admin/run/hash \
  $CARGO_TARGET_DIR/debug/gamekid-admin serve
```

## Terminal UI

`gamekid-admin-tui` is a client of the JSON API. It runs on any computer that can reach the
service. It does not need the service's files.

```sh
cd gk2000/software
export CARGO_TARGET_DIR=/mnt/cargo-target/gamekid-admin/target
cargo build -p gamekid-admin-tui
# The local service of "Running locally" (above). The TUI asks for the password.
$CARGO_TARGET_DIR/debug/gamekid-admin-tui --url http://127.0.0.1:8470
# The deployed service, with the consoles' logs (placeholders: use your own hosts).
$CARGO_TARGET_DIR/debug/gamekid-admin-tui --url http://nas.example:30470 \
  --logs-url http://nas.example:9428 --logs-host gk2000
```

| Option | Variable | Meaning |
|---|---|---|
| `--url` | `GAMEKID_ADMIN_URL` | The service's base URL (the login dialog shows it, and you can change it there). |
| `--password-file PATH` | `GAMEKID_ADMIN_PASSWORD_FILE` | Read the password from the first line of this file (keep it mode 0600, out of the repository). |
| `--password-env NAME` | | Read the password from the environment variable `NAME`. |
| `--logs-url` | `GAMEKID_LOGS_URL` | The base URL of VictoriaLogs. Without it, the Logs tab only says how to set it. |
| `--logs-host` | `GAMEKID_LOGS_HOST` | The console hostname that the Logs tab shows first (else the first console's name). |

Without `--password-file` or `--password-env`, the login dialog asks for the password. The TUI
keeps the password only in memory, until it has a session token.

The tabs are Dashboard, Consoles, History, Reports, Settings and Logs. Keys `1` to `6` (or
Alt+`1` to Alt+`6` in a text field) or a click on a tab's name change the tab, and `?` shows every key and sign. The footer
shows the keys of the tab. The header shows the service's clock and a dot: green while the data
is fresh, amber when it is older than 10 s or while a request runs, and red after an error.

The dashboard refreshes every 5 s. It shows the wait for a cartridge and the configuration
problems, one row per player (today's play against the daily limit as a bar, then the player's
state), the consoles (online, offline or never connected) and the unknown cartridges. From 100
columns on, it uses two columns and adds a line about the selected player and a timeline of
today's play. A console that is offline gets a note: its latest play is not counted yet.

Enter on a player opens their details and actions: Edit, Cartridge… (give an unknown cartridge,
wait for the next new cartridge, or type a UID), Reset day, Remove and Close. Enter on one of
their cartridges takes it away. Enter on an unknown cartridge gives it to a player or to a new
one. In the player form, a colour is a preset or a hex value, and "Unlimited" disables the
limits. A form shows its error under its fields. While the service waits for a cartridge, a
dialog counts down and tells when a console reads it. A new console token shows once, with the
lines for the console's `admin.toml` and a way to save them to a file (mode 0600).

The Logs tab reads the journal that `systemd-journal-upload` sends to VictoriaLogs. It only
queries (`/select/logsql/query` and `/select/logsql/tail`). The filters are the host, a time
window (15 min to 30 days), a boot, a source (unit or syslog identifier), a minimum severity and
a text search (any case). It shows the latest 1000 entries that match, with a tag for the
severity (`ERR`, `WRN`, `NOT`, `inf`, `dbg`), without terminal escape sequences. Ctrl+T starts
or stops a live tail of the same filter.

## Tests

```sh
cd gk2000/software
CARGO_TARGET_DIR=/mnt/cargo-target/gamekid-admin/target cargo test
```

- `core/tests/usage_cases.rs` runs the shared cases of [core/usage-cases.json](../core/usage-cases.json)
  (format in its `format` field); the timekeeper's tests run them too.
- `admin/tests/`: the console API (auth, long-poll, upserts and acks), the admin page (login,
  CSRF, edits, validation, import), reports (schedule, offline consoles, amendment, delivery)
  and Home Assistant (message shapes and commands, with a fake broker).
- `admin/tests/admin_api.rs`: the JSON API (login, bearer token, every endpoint, the statuses of
  refused requests, the wait for a cartridge).
- `admin-client/tests/service.rs`: every client method against the real service, in the same
  process, with a console that reads cartridges.
- `admin-tui`: the LogsQL queries and the parsing of VictoriaLogs answers, with a fake server and
  made-up entries. The tests never query a real VictoriaLogs.
