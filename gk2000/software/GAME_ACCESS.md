# Game access: design

Status: approved on 2026-12-22. Parts 1 and 2 (see "Order of work") are deployed. Part 3 is not built. The parents choose in `gamekid-admin-tui` which games each player sees,
out of every game that a console has. Player names here are examples.

## Goals

- A catalog of all available games: every ROM in the console's library and every Steam game of the
  account (1,087 and 1,109 games on gk2000).
- A game is off until the parents enable it, for everyone or for some players.
- After a login, ES-DE shows only the games of that player.
- A private game never continues for the next player.

Not in this step: separate saves per player, and the same settings on the admin web page.

## The model

The setting belongs to the game. One record per enabled game:

| Field | Values |
|---|---|
| `audience` | `everyone`, or a list of player ids |
| `handover` | `continue`: the next player goes on with the paused game. `close`: it closes first |

Why the game and not the player:

- Most games are shared by all. "Everyone" says that once, and a new player gets these games at once.
- `handover` is a property of the game, so the game needs a record anyway.
- Both screens (a game's players, a player's games) can edit the same records.

Rules:

- A game without a record is off: nobody sees it. A new ROM is therefore never visible by surprise.
- A removed player leaves every list. A list that becomes empty means nobody, not everyone.
- Records hold for all consoles. A console ignores records of games that it does not have.
- The TUI proposes `close` when the parents pick `some players`, and `continue` for `everyone`.
  The parents can change it.
- A console that knows no player (open mode) shows every enabled game.

## What happens at a login

The console compares the new player with the last player of the paused game:

| Paused game | Same player | Other player |
|---|---|---|
| Visible to them, `continue` | goes on | goes on |
| Visible to them, `close` | goes on | closes, then the menu |
| Not visible to them | closes, then the menu | closes, then the menu |

- It closes only at an actual login. The cartridge of a player who has no time left closes nothing.
- A close is the normal quit (RetroArch writes its resume state). After 15 s without an exit, the
  console kills the game: the lock already saved it. The lock screen stays up until the game is gone.
  If even that fails, the console stays locked, and holding Start tries again.
- If the cartridge comes out before the console unlocks, the console stays locked.
- Steam and ScummVM games lose what they did not save themselves.
- After a reboot, the last player comes from the console's play log. If it is unknown, the game
  counts as another player's.
- A game that the console cannot identify has no record. It goes on for the same player only.
- Steam can start a game after its player was locked out. If the current player does not see it, it closes.
- An edit never interrupts a player. It applies at the next login, or when the running game ends.

The lock screen shows a screenshot of what was on, private or not.

## Console

- **Catalog.** The timekeeper lists the games with the same ids as the play log (library path, Steam
  app id, ScummVM target), at boot and then every 10 minutes at most (it takes 0.03 s).
  `/etc/gamekid/systems.toml` maps each library folder to its system. Folders without an emulator are left out. The discs that a `.m3u` lists are not
  separate games.
- **Links.** `/games/roms/all` holds a link or launcher for each enabled game. `/games/roms/games`,
  which ES-DE reads, holds links to the current player's part of it. `gamekid-link-roms` changes only the
  links that differ. It runs between two runs of ES-DE, so the files of a running game stay. A disabled
  game stays in `all` while ES-DE's folder has a link to it.
- **Names.** RetroArch names the saves after the ROM's file name. Some ROMs of two systems have the same
  name (12 on gk2000, SNES and Mega Drive). The first system in `systems.toml` keeps the name, and the
  other game gets ` (Mega Drive)` added.
- **ES-DE.** It reads its list only at start. The timekeeper writes the wanted list and stops ES-DE
  behind the lock screen, and only if ES-DE shows another list. `gamekid-frontend` then changes the links
  and starts it again. This starts with the greeting (1.6 s), and ES-DE's own start took 1.4 s. If ES-DE
  is not ready after 10 s, the console unlocks anyway: the former ES-DE is stopped, and the next
  one gets the right links.
- **Splash.** `gamekid-frontend` shows no splash while the lock screen is up, because the splash would
  come over it. Without the lock screen, the splash covers ES-DE's restart as before.
- **No games.** ES-DE shows an error with an empty folder. A player who sees no game gets one entry that
  does nothing, `Aucun jeu pour le moment`.
- **`gamelist.xml`** keeps the entries of all enabled games. ES-DE skips entries without a file and
  keeps them when it saves (checked in its 3.5.0 source), so play counts and favourites survive.
- **A shared game goes on for a player with another list.** ES-DE cannot restart under a running
  game. `gamekid-game-run` restarts it when the game ends: it shows the splash before ES-DE draws again.
- **Artwork** is fetched when a game is enabled, not for the whole catalog (`gamekid-fetch-media.service`).
- **`games.conf`** has no effect after the first document with a `games` field. Until then, every player
  sees its games. The titles of the ScummVM games, and where their artwork is, moved to `systems.toml`.

## Protocol

Additions only: an old console ignores the new field, so the service is updated first.

Document (service -> console), only enabled games:

```json
"games": [
  {"kind": "retroarch", "id": "Nintendo - SNES/Kirby Super Star (USA).zip", "audience": "everyone", "handover": "continue"},
  {"kind": "steam", "id": "1055540", "audience": ["p_3f9c2a71"], "handover": "close"}
]
```

Catalog (console -> service), about 200 KB, so not in the 30 s heartbeat:

```
PUT /api/device/catalog   {"hash": "...", "games": [{"kind", "id", "name", "system", "is_installed"}]}
```

`SegmentsResponse` gets `catalog_hash`: what the service holds. The console sends its catalog when
the two differ, so a restored service is filled again.

## Service

- Tables: `catalog(device_id, kind, id, name, system, is_installed)`, `games(kind, id, audience,
  handover)`, `game_players(kind, id, player_id)`.
- A list with an unknown player id, or a game twice, is refused.
- `GET /api/admin/games`: the catalog of all consoles, each with its record and its consoles.
- `PUT /api/admin/games`: a list of `{kind, id, access}`, all or nothing. `access: null` disables.
  The ids are in the body because they hold slashes.
- First start: `gamekid-admin import-games` enables the games of `games.conf` for everyone. It must run
  before the console gets part 2, or its game list becomes empty.

## TUI

A new tab, `2 Games` (the later tabs move by one). It opens on the enabled games, with one column per player.

```
┌ Games ────────────────────────────────────────────────────────────────┐
│ Show [Enabled v]  System [All v]  Search [____________]   15 enabled  │
│                                                                       │
│ Game                        System        Next player  Alex Robin Sam │
│ Kirby Super Star            SNES          continues     ●    ●     ●  │
│ Mario Kart Super Circuit    GBA           continues     ●    ●     ●  │
│ Sonic CD                    Sega CD       closes        ●    ·     ·  │
│ A Short Hike                Steam         closes        ·    ●     ·  │
└───────────────────────────────────────────────────────────────────────┘
 Enter edit   e everyone   d disable   / search   v enabled/all
```

- `v` switches to the whole catalog. Search filters while you type. It is the way to find one game in 2,000.
- In the narrow layout, the player columns become one: `everyone`, or the names.

`Enter` opens the game:

```
┌ Sonic CD ──────────────────────────┐
│ Sega CD, on gk2000                 │
│ Who sees it   ( ) Nobody (off)     │
│               ( ) Everyone         │
│               (•) Only:            │
│                   [x] Alex         │
│                   [ ] Robin        │
│                   [ ] Sam          │
│ Next player   ( ) Continues it     │
│               (•) It closes        │
│              <Cancel>  <Save>      │
└────────────────────────────────────┘
```

A player's screen gets a `Games` button: the same table for that player. There, Space adds or removes a
game. Games for everyone are shown, but not editable there. The new player form offers "copy the games of".

## Steam games

The console can read the owned games and their names from Steam's local files (tried on gk2000:
names and types are readable). An enabled Steam game must also be installed:

- The TUI shows `not installed`, and `installing` after it is enabled. ES-DE shows the game when it is ready.
- The running client installs it with `steam -silent steam://nop +app_install <app id>`, and
  `+app_uninstall` removes it. Tried on gk2000 with a 152 MB game: 19 s, no question asked. The address
  `steam://nop` matters: without one, Steam opens its main window (the store) over ES-DE.
- `steamapps/appmanifest_<app id>.acf` tells the state: `StateFlags` 4 is installed.
- Steam shows a small "Download Complete" message in a corner for some seconds. It must be turned off or hidden.
- Steam's library stays on the system disk (69 GB free on gk2000). A second library on `/games` (300 GB
  free) can come later.
- The TUI shows the free space, and the size of the game if Steam gives it. The console refuses an
  install that leaves less than 20 GB free.
- Disabling a game does not remove its files. `Remove files` is a separate action in the TUI.
- Not every game works with the pad or on Linux. The catalog cannot tell.

## Order of work

1. Core types, service, catalog and TUI. The console only sends its catalog.
2. Console: per-player lists, handover, lock screen. ROMs, ScummVM and installed Steam games.
3. Steam games that are not installed: installing and removing.

Each part has tests (unit tests, the service's API tests, the timekeeper's fake screen and games), then a
test on gk2000 with simulated cartridges. The service and the console are updated only after approval.

## Checked on gk2000

On 2026-12-22, with simulated cartridges: a login with another list took 2.6 s, 3.6 s when it closed a Steam
game, and 1.0 s for the same player. A private Steam game closed for another player and went on for its
own. A shared RetroArch game went on for a player with another list, and that list was there 1.9 s after
the game ended. No black screen or wrong menu showed during the switches.
