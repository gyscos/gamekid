#!/usr/bin/env python3
"""Tests of the console's game lists: the real scripts and gamekid-timekeeper, on a throwaway tree.

Usage: test_game_menu.py [TEST...]   (needs bwrap, xmllint and a Rust toolchain)

Each test runs in a bubblewrap sandbox of its own, where /games, /home/gamekid, /var/lib/gamekid,
/run/gamekid, /etc/gamekid and /usr/local are folders under $GAMEKID_TEST_DIR (default: the system's
temporary folder). Stand-ins replace ES-DE, RetroArch, the overlays, gamescope and systemd. Like the
real one, the ES-DE stand-in reads its folder only when it starts, can miss a request to quit while
a game runs, and waits until nobody holds the game's output. A local HTTP server stands in for the
parents' service.

$GAMEKID_TIMEKEEPER: the binary to test (default: built here with cargo).
"""

import contextlib
import http.server
import json
import os
import pathlib
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import textwrap
import threading
import time
import unittest
import xml.etree.ElementTree as ET
from collections.abc import Callable, Iterator

SOFTWARE = pathlib.Path(__file__).resolve().parent.parent
IN_SANDBOX = "GAMEKID_TEST_SANDBOX"
UID = 1000
CONSOLE_ID = "gk-test"

LIBRARY = pathlib.Path("/games/library")
SHOWN_DIR = pathlib.Path("/games/roms/games")
ALL_DIR = pathlib.Path("/games/roms/all")
MENU_DIR = pathlib.Path("/var/lib/gamekid/menu")
WANTED = MENU_DIR / "wanted"
HOME = pathlib.Path("/home/gamekid")
RUNTIME_DIR = pathlib.Path(f"/run/user/{UID}")
MENU_STATE = RUNTIME_DIR / "gamekid-menu"
GAMELIST = HOME / "ES-DE/gamelists/games/gamelist.xml"
COVER_FILE = pathlib.Path("/run/gamekid/lock-screen-up")
APP_SLICE = pathlib.Path(f"/sys/fs/cgroup/user.slice/user-{UID}.slice/user@{UID}.service/app.slice")
STATES_DIR = HOME / "saves/savestates"
EVENTS = pathlib.Path("/log/events")  # what the stand-ins did, one per line
JOURNAL = pathlib.Path("/log/journal")  # what the programs said
LAUNCH = pathlib.Path("/log/launch")  # a file name: the ES-DE stand-in launches it
STUBBORN = pathlib.Path("/log/stubborn")  # exists: RetroArch ignores SIGTERM

RETROARCH_PORT = 55355
WAIT_S = 10.0
ES_DE_START_S = 0.5

KIRBY = "Kirby Super Star (USA).zip"
KIRBY_ID = f"Nintendo - SNES/{KIRBY}"
MARIO_KART = "Mario Kart - Super Circuit (USA).zip"
MARIO_KART_ID = f"Nintendo - Game Boy Advance/{MARIO_KART}"
SONIC_CD = "Sonic CD (USA) (RE125).chd"
SONIC_CD_ID = f"Sega - Sega CD/{SONIC_CD}"
SPYRO = "Spyro the Dragon (Europe).m3u"
SPYRO_DISC = "Spyro the Dragon (Europe).chd"
SPYRO_ID = f"Sony - PS1 (L-Z)/{SPYRO}"
HIKE = "A Short Hike.sh"
PLACEHOLDER = "Aucun jeu pour le moment.sh"

ALEX, ROBIN = "p_alex", "p_robin"
CARTRIDGES = {ALEX: "0a0a0a0a", ROBIN: "0b0b0b0b"}

STAND_INS = {
    # Holds its folder's list from its start on. Misses SIGTERM while a game runs.
    "bin/es-de": f"""\
        #!/bin/bash
        quit=0
        trap 'quit=1' TERM
        log=$HOME/ES-DE/logs/es_log.txt
        mkdir -p "$(dirname "$log")"
        [[ -e $log ]] && mv "$log" "$log.bak"
        : >"$log"
        list=$(cd {SHOWN_DIR} && for file in *; do [[ -e $file ]] && printf '%s|' "$file"; done)
        [[ -n $list ]] || {{ echo "es-de no-games" >>{EVENTS}; exit 1; }}
        sleep {ES_DE_START_S}
        echo "es-de shows $list" >>{EVENTS}
        echo "Info: Application startup time: 1 ms" >>"$log"
        while ((!quit)); do
            sleep 0.02
            [[ -e {LAUNCH} ]] || continue
            file=$(<{LAUNCH})
            rm {LAUNCH}
            /bin/sh -c 'gamekid-game-run "$@" 2>&1 &' sh retroarch -L core.so "{SHOWN_DIR}/$file" | cat >/dev/null
            sleep 0.05
            quit=0
            echo "es-de back" >>{EVENTS}
        done
        echo "es-de quits" >>{EVENTS}
        """,
    "bin/retroarch": f"""\
        #!/bin/bash
        trap '[[ -e {STUBBORN} ]] || {{ echo "game quits" >>{EVENTS}; exit 0; }}' TERM
        echo "game starts ${{!#}}" >>{EVENTS}
        [[ -r ${{!#}} ]] || {{ echo "game missing" >>{EVENTS}; exit 1; }}
        while true; do sleep 0.02; done
        """,
    # A scope as gamekid-timekeeper sees it: a cgroup with processes, that can be frozen and killed.
    "bin/systemd-run": f"""\
        #!/usr/bin/env python3
        import os, pathlib, signal, subprocess, sys, time
        unit = next(word for word in sys.argv if word.startswith("--unit=")).removeprefix("--unit=")
        scope = pathlib.Path("{APP_SLICE}") / unit
        scope.mkdir()
        game = subprocess.Popen(sys.argv[sys.argv.index("--") + 1 :], start_new_session=True)
        (scope / "cgroup.procs").write_text(f"{{game.pid}}\\n")
        (scope / "cgroup.freeze").write_text("0")
        frozen = "0"
        while game.poll() is None:
            wanted = (scope / "cgroup.freeze").read_text() or frozen
            if wanted != frozen:
                frozen = wanted
                os.killpg(game.pid, signal.SIGSTOP if frozen == "1" else signal.SIGCONT)
            if (scope / "cgroup.kill").exists():
                os.killpg(game.pid, signal.SIGKILL)
            time.sleep(0.02)
        for file in scope.iterdir():
            file.unlink()
        scope.rmdir()
        sys.exit(game.returncode)
        """,
    "bin/systemctl": f"""\
        #!/bin/bash
        if [[ $* == *is-active* ]]; then [[ -d {APP_SLICE}/${{!#}} ]]; exit; fi
        echo "systemctl $*" >>{EVENTS}
        """,
    "bin/systemd-cat": """\
        #!/bin/bash
        shift 2
        exec "$@" >>/log/journal 2>&1
        """,
    "bin/runuser": """\
        #!/bin/bash
        shift 3
        exec "$@"
        """,
    "bin/ionice": "#!/bin/sh\n",
    # With --sync, waits for the splash overlay.
    "bin/xdotool": f"""\
        #!/bin/bash
        [[ $* == *--sync* ]] || exit 0
        until (($(grep -c "^splash up" {EVENTS}) > $(grep -c "^splash down" {EVENTS}))); do sleep 0.02; done
        """,
    "bin/gamescopectl": f"""\
        #!/bin/bash
        echo "screenshot" >>{EVENTS}
        echo >"$2"
        """,
    "lib/gamekid/splash-overlay": f"""\
        #!/bin/bash
        trap 'echo "splash down" >>{EVENTS}; exit 0' TERM
        echo "splash up" >>{EVENTS}
        while true; do sleep 0.02; done
        """,
    "lib/gamekid/gamekid-lockscreen": f"""\
        #!/bin/bash
        # Up once the boot splash is gone, as gamekid-splash-cover shows and removes it.
        lock_after_splash() {{
            until grep -q "^splash down" {EVENTS}; do sleep 0.02; done
            echo "lock screen up" >>{EVENTS}
            echo locked
        }}
        while read -r line; do
            [[ $line == quit ]] && exit
            echo "screen $line" >>{EVENTS}
            case $line in
                "lock splash") lock_after_splash & ;;
                lock) echo locked ;;
            esac
        done
        """,
}


def write(path: pathlib.Path, text: str, mode: int = 0o644) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(textwrap.dedent(text))
    path.chmod(mode)


def wait_until(condition: Callable[[], bool], what: str, timeout_s: float = WAIT_S) -> None:
    deadline = time.monotonic() + timeout_s
    while not condition():
        if time.monotonic() > deadline:
            logs = [log.read_text() for log in (EVENTS, JOURNAL) if log.exists()]
            raise AssertionError("\n---\n".join([f"not within {timeout_s} s: {what}", *logs]))
        time.sleep(0.02)


def build_tree(root: pathlib.Path) -> None:
    """The console's files that the sandbox needs, under root."""
    for folder in ("games/library", "home", "var", "run/gamekid", "run/user", "sys", "log", "etc"):
        (root / folder).mkdir(parents=True)
    shutil.copytree(SOFTWARE / "rootfs/usr/local/bin", root / "local/bin")
    binary = os.environ.get("GAMEKID_TIMEKEEPER") or build_timekeeper()
    shutil.copy(binary, root / "local/bin/gamekid-timekeeper")
    for path, text in STAND_INS.items():
        write(root / "local" / path, text, mode=0o755)
    write(root / "local/bin/gamekid-scummvm-vm", "#!/bin/sh\n", mode=0o755)
    write(root / "local/share/gamekid/splash.ppm", "")
    for name in ("games.conf", "systems.toml"):
        shutil.copy(SOFTWARE / "rootfs/etc/gamekid" / name, root / "etc" / name)
    write(root / "etc/players.toml", 'day_start = "04:00"\nidle_lock_min = 10\ntimezone = "America/New_York"\n')
    write(root / "passwd", f"gamekid:x:{UID}:{UID}::{HOME}:/bin/bash\n")
    for game in (KIRBY_ID, MARIO_KART_ID, SONIC_CD_ID, f"Sony - PS1 (L-Z)/{SPYRO_DISC}"):
        write(root / "games/library" / game, "")
    write(root / "games/library" / SPYRO_ID, f"{SPYRO_DISC}\n")
    write(
        root / "home/.local/share/Steam/steamapps/appmanifest_1055540.acf",
        '"name"\t\t"A Short Hike"\n"StateFlags"\t\t"4"\n'.replace('"name"', '\t"name"').replace('"State', '\t"State'),
    )


def build_timekeeper() -> str:
    command = ["cargo", "build", "--manifest-path", str(SOFTWARE / "Cargo.toml"), "-p", "gamekid-timekeeper"]
    messages = subprocess.run([*command, "--message-format=json"], check=True, stdout=subprocess.PIPE).stdout
    executables = [json.loads(line).get("executable") for line in messages.splitlines()]
    return next(executable for executable in executables if executable)


def run_in_sandbox(test: str) -> int:
    """Runs one test in a sandbox. Returns its exit code."""
    with tempfile.TemporaryDirectory(prefix="game-menu-", dir=os.environ.get("GAMEKID_TEST_DIR")) as folder:
        root = pathlib.Path(folder)
        build_tree(root)
        binds = {
            "games": "/games",
            "home": str(HOME),
            "var": "/var/lib/gamekid",
            "run/gamekid": "/run/gamekid",
            "run/user": str(RUNTIME_DIR),
            "sys": "/sys/fs/cgroup",
            "log": "/log",
            "etc": "/etc/gamekid",
            "local": "/usr/local",
            "passwd": "/etc/passwd",
        }
        command = ["bwrap", "--unshare-user", "--unshare-pid", "--unshare-net", "--die-with-parent"]
        command += ["--uid", str(UID), "--gid", str(UID), "--proc", "/proc", "--dev", "/dev", "--tmpfs", "/tmp"]
        command += ["--ro-bind", "/usr", "/usr", "--ro-bind", str(SOFTWARE), "/software"]
        for link, target in {"/bin": "usr/bin", "/lib": "usr/lib", "/lib64": "usr/lib"}.items():
            command += ["--symlink", target, link]
        for source, destination in binds.items():
            command += ["--bind", str(root / source), destination]
        environment = {
            "PATH": "/usr/local/bin:/usr/bin",
            "HOME": str(HOME),
            "XDG_RUNTIME_DIR": str(RUNTIME_DIR),
            "LANG": "C.UTF-8",
            IN_SANDBOX: "1",
        }
        command.append("--clearenv")
        for name, value in environment.items():
            command += ["--setenv", name, value]
        command += [sys.executable, f"/software/tests/{pathlib.Path(__file__).name}", test]
        return subprocess.run(command, check=False).returncode


def game(kind: str, game_id: str, audience: str | list[str], handover: str) -> dict[str, object]:
    return {"kind": kind, "id": game_id, "audience": audience, "handover": handover}


SHARED_KIRBY = game(kind="retroarch", game_id=KIRBY_ID, audience="everyone", handover="continue")
ALEX_SONIC = game(kind="retroarch", game_id=SONIC_CD_ID, audience=[ALEX], handover="close")
ROBIN_KART = game(kind="retroarch", game_id=MARIO_KART_ID, audience=[ROBIN], handover="close")
SHARED_SPYRO = game(kind="retroarch", game_id=SPYRO_ID, audience="everyone", handover="close")
SHARED_HIKE = game(kind="steam", game_id="1055540", audience="everyone", handover="continue")
GAMES = [SHARED_KIRBY, ALEX_SONIC, ROBIN_KART, SHARED_SPYRO, SHARED_HIKE]


def document(rev: int, games: list[dict[str, object]] | None) -> dict[str, object]:
    """Two unlimited players, and games if the service manages them."""
    players = [
        {"id": ALEX, "name": "Alex", "colour": [1, 2, 3], "caps": None, "cartridges": [CARTRIDGES[ALEX]]},
        {"id": ROBIN, "name": "Robin", "colour": [4, 5, 6], "caps": None, "cartridges": [CARTRIDGES[ROBIN]]},
    ]
    settings = {"rev": rev, "day_start": "04:00", "idle_lock_min": 10, "timezone": "America/New_York"}
    return settings | {"players": players} | ({} if games is None else {"games": games})


class Service:
    """The parents' service: hands out one document."""

    def __init__(self, first: dict[str, object]) -> None:
        self.document = first
        service = self

        class Handler(http.server.BaseHTTPRequestHandler):
            def answer(self, status: int, body: object = None) -> None:
                data = b"" if body is None else json.dumps(body).encode()
                self.send_response(status)
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def do_GET(self) -> None:
                if f"rev={service.document['rev']}&" not in self.path:
                    self.answer(200, service.document)
                    return
                time.sleep(0.1)
                self.answer(204)

            def do_POST(self) -> None:
                self.rfile.read(int(self.headers["Content-Length"]))
                self.answer(200, {"acked_seq": 0})

            def log_message(self, *_args: object) -> None:
                pass

        self.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.url = f"http://127.0.0.1:{self.server.server_port}"


def save_states() -> None:
    """RetroArch's answer to SAVE_STATE, whether or not it is about to be frozen."""
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as server:
        server.bind(("127.0.0.1", RETROARCH_PORT))
        while True:
            if server.recv(100) == b"SAVE_STATE":
                write(STATES_DIR / "core/game.state", "state")


def send(line: str) -> str:
    command = ["gamekid-timekeeper", "send", *line.split()]
    return subprocess.run(command, check=False, capture_output=True, text=True).stdout.strip()


def status() -> dict:
    return json.loads(send("status"))


def events() -> list[str]:
    return EVENTS.read_text().splitlines() if EVENTS.exists() else []


def shown_files() -> list[str]:
    return sorted(path.name for path in SHOWN_DIR.iterdir())


def es_de_lists() -> list[list[str]]:
    """The lists that ES-DE showed, one per start."""
    prefix = "es-de shows "
    return [event.removeprefix(prefix).split("|")[:-1] for event in events() if event.startswith(prefix)]


@unittest.skipUnless(os.environ.get(IN_SANDBOX), "outside the sandbox")
class ScriptTests(unittest.TestCase):
    """gamekid-link-roms by itself."""

    def setUp(self) -> None:
        for name in (KIRBY, MARIO_KART, SONIC_CD, HIKE):
            write(ALL_DIR / name, "")
        SHOWN_DIR.mkdir(parents=True)
        self.want(KIRBY, SONIC_CD)
        games = [
            {"file": KIRBY, "name": "Kirby & friends", "emulator": "SNES", "discs": []},
            {"file": SPYRO, "name": "Spyro", "emulator": "PlayStation", "discs": [SPYRO_DISC]},
        ]
        write(MENU_DIR / "enabled.json", json.dumps({"games": games}))

    def want(self, *files: str) -> None:
        write(WANTED, "".join(f"{file}\n" for file in files))

    def link(self) -> None:
        subprocess.run(["gamekid-link-roms"], check=True)

    def entries(self) -> dict[str, ET.Element]:
        subprocess.run(["xmllint", "--noout", str(GAMELIST)], check=True)
        return {entry.findtext("path"): entry for entry in ET.parse(GAMELIST).iter("game")}

    def test_only_the_links_that_differ_change(self) -> None:
        self.link()
        self.assertEqual(shown_files(), [KIRBY, SONIC_CD])
        self.assertEqual((SHOWN_DIR / KIRBY).readlink(), ALL_DIR / KIRBY)
        inode = (SHOWN_DIR / KIRBY).lstat().st_ino
        changed_at = (SHOWN_DIR / KIRBY).lstat().st_ctime_ns
        self.want(KIRBY, MARIO_KART, "not on this console.zip")
        self.link()
        self.assertEqual(shown_files(), [KIRBY, MARIO_KART])
        self.assertEqual((SHOWN_DIR / KIRBY).lstat().st_ino, inode)
        self.assertEqual((SHOWN_DIR / KIRBY).lstat().st_ctime_ns, changed_at)
        self.assertEqual((MENU_STATE / "shown").read_text(), WANTED.read_text())

    def test_the_folder_from_before_the_lists(self) -> None:
        """Links into the library, and launchers in the folder itself."""
        (SHOWN_DIR / KIRBY).symlink_to(LIBRARY / KIRBY_ID)
        (SHOWN_DIR / MARIO_KART).symlink_to(LIBRARY / MARIO_KART_ID)
        write(SHOWN_DIR / HIKE, "#!/bin/sh\n")
        self.want(KIRBY, HIKE)
        self.link()
        self.assertEqual(shown_files(), [HIKE, KIRBY])
        self.assertTrue(all(path.readlink().parent == ALL_DIR for path in SHOWN_DIR.iterdir()))

    def test_without_a_list_the_games_stay(self) -> None:
        (SHOWN_DIR / KIRBY).symlink_to(LIBRARY / KIRBY_ID)
        WANTED.unlink()
        self.link()
        self.assertEqual(shown_files(), [KIRBY])
        self.assertEqual((MENU_STATE / "shown").read_text(), "")

    def test_the_gamelist_keeps_what_es_de_wrote(self) -> None:
        write(
            GAMELIST,
            f"""\
            <?xml version="1.0"?>
            <alternativeEmulator>
            \t<label>SNES</label>
            </alternativeEmulator>
            <gameList>
            \t<game>
            \t\t<path>./{KIRBY}</path>
            \t\t<name>Kirby</name>
            \t\t<playcount>4</playcount>
            \t</game>
            \t<game>
            \t\t<path>./Disabled (USA).zip</path>
            \t\t<favorite>true</favorite>
            \t</game>
            </gameList>
            """,
        )
        self.link()
        text = GAMELIST.read_text()
        self.assertTrue(text.startswith('<?xml version="1.0"?>\n<alternativeEmulator>'))
        games = ET.fromstring(f"<file>{text.removeprefix('<?xml version="1.0"?>')}</file>").iter("game")
        entries = {entry.findtext("path"): entry for entry in games}
        self.assertEqual(entries[f"./{KIRBY}"].findtext("playcount"), "4")
        self.assertEqual(entries[f"./{KIRBY}"].findtext("name"), "Kirby")
        self.assertEqual(entries["./Disabled (USA).zip"].findtext("favorite"), "true")
        self.assertEqual(entries[f"./{SPYRO}"].findtext("altemulator"), "PlayStation")
        self.assertEqual(entries[f"./{SPYRO_DISC}"].findtext("hidden"), "true")
        # Nothing new: the file stays as it is.
        written_at = GAMELIST.stat().st_mtime_ns
        self.link()
        self.assertEqual(GAMELIST.stat().st_mtime_ns, written_at)

    def test_an_unreadable_gamelist_is_put_aside(self) -> None:
        for text in ("", "<gameList><game>"):
            write(GAMELIST, text)
            self.link()
            self.assertEqual(self.entries()[f"./{KIRBY}"].findtext("name"), "Kirby & friends")
        self.assertTrue(GAMELIST.with_name("gamelist.xml.unreadable").exists())

    def test_an_unreadable_list_of_enabled_games(self) -> None:
        write(MENU_DIR / "enabled.json", "{")
        self.link()
        self.assertEqual(shown_files(), [KIRBY, SONIC_CD])
        self.assertEqual((MENU_STATE / "shown").read_text(), WANTED.read_text())


@unittest.skipUnless(os.environ.get(IN_SANDBOX), "outside the sandbox")
class ConsoleTests(unittest.TestCase):
    """The timekeeper, gamekid-frontend and ES-DE together."""

    games: list[dict[str, object]] | None = GAMES

    def setUp(self) -> None:
        APP_SLICE.mkdir(parents=True)
        threading.Thread(target=save_states, daemon=True).start()
        self.service = Service(first=document(rev=1, games=self.games))
        write(pathlib.Path("/etc/gamekid/admin.toml"), f'url = "{self.service.url}"\ntoken = "test"\n')
        self.processes: list[subprocess.Popen] = []
        self.addCleanup(self.stop)

    def stop(self) -> None:
        for process in reversed(self.processes):
            process.send_signal(signal.SIGKILL)
            process.wait()

    def start(self, *command: str) -> subprocess.Popen:
        with JOURNAL.open("a") as log:
            process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
        self.processes.append(process)
        return process

    def start_timekeeper(self) -> None:
        self.timekeeper = self.start("gamekid-timekeeper")
        wait_until(lambda: send("status").startswith("{"), "the timekeeper answers")

    def boot(self) -> None:
        """Starts both, up to the lock screen in front of ES-DE."""
        self.start_timekeeper()
        self.start("gamekid-frontend")
        wait_until(lambda: status()["config"]["rev"] == self.service.document["rev"], "the document")
        wait_until((MENU_STATE / "ready").exists, "ES-DE is ready")

    def edit(self, games: list[dict[str, object]]) -> None:
        rev = self.service.document["rev"] + 1
        self.service.document = document(rev=rev, games=games)
        wait_until(lambda: status()["config"]["rev"] == rev, "the new document")

    def insert(self, player: str) -> None:
        send(f"cartridge {CARTRIDGES[player]}")
        wait_until(lambda: status()["unlocked_for"] == player, f"unlocked for {player}", timeout_s=30)

    def remove(self) -> None:
        send("remove")
        wait_until(lambda: status()["mode"] == "locked", "locked")
        wait_until(COVER_FILE.exists, "the lock screen is up")

    def launch(self, file: str) -> None:
        LAUNCH.write_text(file)
        wait_until(lambda: (status()["game"] or {}).get("name"), f"{file} is counted")

    def wait_for_list(self, *files: str) -> None:
        """Until ES-DE shows files."""
        wait_until((MENU_STATE / "ready").exists, "ES-DE is ready")
        wait_until(lambda: es_de_lists()[-1] == sorted(files), f"ES-DE shows {files}")

    @contextlib.contextmanager
    def new_events(self) -> Iterator[list[str]]:
        """The events during the block, once it is over."""
        start, seen = len(events()), []
        yield seen
        seen += events()[start:]

    def test_each_player_gets_their_games(self) -> None:
        self.boot()
        self.insert(ALEX)
        common = [HIKE, KIRBY, SPYRO, SPYRO_DISC]
        self.wait_for_list(*common, SONIC_CD)
        self.assertEqual(shown_files(), sorted([*common, SONIC_CD]))
        with self.new_events() as seen:
            self.remove()
        self.assertIn("screenshot", seen)
        with self.new_events() as seen:
            self.insert(ROBIN)
        self.wait_for_list(*common, MARIO_KART)
        # Behind the lock screen: no splash over it, and it opens once ES-DE is ready.
        self.assertNotIn("splash up", seen)
        shows = next(index for index, event in enumerate(seen) if event.startswith("es-de shows"))
        self.assertLess(shows, seen.index("screen unlock"))
        self.assertFalse(COVER_FILE.exists())
        self.assertIn("systemctl restart --no-block gamekid-fetch-media.service", events())
        entries = {entry.findtext("path") for entry in ET.parse(GAMELIST).iter("game")}
        self.assertLessEqual({f"./{SONIC_CD}", f"./{MARIO_KART}", f"./{PLACEHOLDER}"}, entries)

    def test_a_private_game_closes_for_the_next_player(self) -> None:
        self.boot()
        self.insert(ALEX)
        self.launch(SONIC_CD)
        self.assertEqual(status()["game"]["id"], SONIC_CD_ID)
        self.remove()
        self.assertEqual(status()["mode"], "locked")
        with self.new_events() as seen:
            self.insert(ROBIN)
        self.assertLess(seen.index("game quits"), seen.index("screen unlock"))
        self.assertNotIn("splash up", seen)
        self.assertIsNone(status()["game"])
        self.assertNotIn(SONIC_CD, shown_files())

    def test_a_stubborn_game_is_killed(self) -> None:
        STUBBORN.touch()
        self.boot()
        self.insert(ALEX)
        self.launch(SONIC_CD)
        self.remove()
        started = time.monotonic()
        self.insert(ROBIN)
        self.assertGreater(time.monotonic() - started, 15)
        self.assertIsNone(status()["game"])
        self.assertNotIn(SONIC_CD, es_de_lists()[-1])

    def test_a_private_game_goes_on_for_its_player(self) -> None:
        self.boot()
        self.insert(ALEX)
        self.launch(SONIC_CD)
        self.remove()
        with self.new_events() as seen:
            self.insert(ALEX)
        wait_until(lambda: status()["game"].get("id") == SONIC_CD_ID, "the game is counted again")
        self.assertNotIn("game quits", seen)
        self.assertFalse([event for event in seen if event.startswith("es-de")])

    def test_a_shared_game_goes_on_with_its_files_then_the_list_changes(self) -> None:
        self.boot()
        self.insert(ALEX)
        self.launch(KIRBY)
        self.remove()
        before = shown_files()
        with self.new_events() as seen:
            self.insert(ROBIN)
        self.assertFalse([event for event in seen if event.startswith(("es-de", "game"))])
        self.assertEqual(shown_files(), before)  # the running game's files stay
        with self.new_events() as seen:
            subprocess.run(["pkill", "-x", "retroarch"], check=True)
            self.wait_for_list(HIKE, KIRBY, MARIO_KART, SPYRO, SPYRO_DISC)
            wait_until(lambda: events()[-1] == "splash down", "the splash goes")
        # The splash covers ES-DE from the game's end until the new list is there.
        self.assertEqual(
            [event.split(" shows")[0] for event in seen],
            ["game quits", "splash up", "es-de back", "es-de quits", "es-de", "splash down"],
        )
        self.assertEqual(status()["unlocked_for"], ROBIN)

    def test_the_same_list_keeps_es_de(self) -> None:
        self.boot()
        self.edit([SHARED_KIRBY, SHARED_SPYRO])
        self.insert(ALEX)
        self.launch(SPYRO)
        self.remove()
        with self.new_events() as seen:
            self.insert(ROBIN)
        self.assertIn("game quits", seen)
        self.assertNotIn("es-de quits", seen)
        self.assertEqual(seen.count("splash up"), 0)

    def test_an_edit_during_a_game_applies_when_it_ends(self) -> None:
        self.boot()
        self.insert(ALEX)
        self.launch(SONIC_CD)
        self.edit([SHARED_KIRBY])
        time.sleep(0.5)
        self.assertEqual(status()["game"]["id"], SONIC_CD_ID)
        self.assertTrue((SHOWN_DIR / SONIC_CD).exists())
        subprocess.run(["pkill", "-x", "retroarch"], check=True)
        self.wait_for_list(KIRBY)
        self.assertEqual(status()["unlocked_for"], ALEX)

    def test_an_edit_in_the_menu_waits_for_the_next_login(self) -> None:
        self.boot()
        self.insert(ALEX)
        with self.new_events() as seen:
            self.edit([SHARED_KIRBY])
            time.sleep(1)
        self.assertEqual(seen, ["systemctl restart --no-block gamekid-fetch-media.service"])
        # What ES-DE still shows can still be played.
        self.launch(SONIC_CD)
        time.sleep(0.5)
        self.assertEqual(status()["game"]["id"], SONIC_CD_ID)
        self.remove()
        self.insert(ALEX)
        self.wait_for_list(KIRBY)

    def test_a_player_without_games(self) -> None:
        self.boot()
        self.edit([ALEX_SONIC])
        self.insert(ROBIN)
        self.wait_for_list(PLACEHOLDER)
        self.assertNotIn("es-de no-games", events())

    def test_a_game_resumed_after_a_night_reboot(self) -> None:
        self.boot()
        self.insert(ALEX)
        self.launch(SONIC_CD)
        self.remove()
        # gamekid-update: it quits the game, and has it start again after the reboot.
        shutil.copy(RUNTIME_DIR / "gamekid-game.cmd", "/log/resume")
        self.stop()
        subprocess.run(["pkill", "-KILL", "-x", "es-de|retroarch|splash-overlay"], check=False)
        wait_until(lambda: not any(APP_SLICE.iterdir()), "the scope ends")
        shutil.rmtree(MENU_STATE)
        COVER_FILE.unlink()
        resume = HOME / ".local/state/gamekid/resume-game"
        resume.parent.mkdir(parents=True)
        shutil.copy("/log/resume", resume)
        start = len(events())
        self.start("gamekid-timekeeper")
        self.start("gamekid-frontend")
        wait_until(lambda: any(event.startswith("game starts") for event in events()[start:]), "the game resumes")
        self.assertNotIn("game missing", events())
        wait_until(lambda: status()["mode"] == "locked", "locked")
        # Alex goes on with it: the play log says that it was theirs.
        self.insert(ALEX)
        self.assertNotIn("game quits", events()[start:])
        self.remove()
        self.insert(ROBIN)
        self.assertIn("game quits", events()[start:])
        self.wait_for_list(HIKE, KIRBY, MARIO_KART, SPYRO, SPYRO_DISC)

    def test_a_cartridge_in_at_boot_sees_the_lock_screen(self) -> None:
        self.start_timekeeper()
        wait_until(lambda: status()["config"]["rev"] == self.service.document["rev"], "the document")
        self.timekeeper.terminate()
        self.timekeeper.wait()
        self.start_timekeeper()  # the next boot: the players are known from the start
        self.start("gamekid-timekeeper", "send", "cartridge", CARTRIDGES[ALEX])  # answers when unlocked
        wait_until(lambda: status()["cartridge"] == ALEX, "the cartridge is read")
        self.start("gamekid-frontend")
        wait_until(lambda: status()["unlocked_for"] == ALEX, "unlocked", timeout_s=30)
        order = ["splash up", "splash down", "lock screen up", "screen unlock"]
        self.assertEqual([event for event in events() if event in order], order)
        self.assertEqual(len(es_de_lists()), 1)
        self.assertIn(SONIC_CD, shown_files())

    def test_a_broken_es_de_locks_nobody_out(self) -> None:
        self.boot()
        write(pathlib.Path("/usr/local/bin/es-de"), "#!/bin/sh\nexit 1\n", mode=0o755)
        self.insert(ALEX)
        self.assertEqual(status()["mode"], "unlocked")
        self.assertIn(SONIC_CD, shown_files())

    def test_stopping_the_timekeeper_removes_the_cover(self) -> None:
        self.boot()
        self.insert(ALEX)
        self.remove()
        self.timekeeper.terminate()
        self.timekeeper.wait()
        self.assertFalse(COVER_FILE.exists())


class UnmanagedConsoleTests(ConsoleTests):
    """A service that says nothing about games: games.conf, for everyone."""

    games = None

    def test_every_player_gets_the_games_of_games_conf(self) -> None:
        self.boot()
        self.insert(ALEX)
        games = [HIKE, KIRBY, MARIO_KART, SONIC_CD, SPYRO, SPYRO_DISC]
        self.wait_for_list(*games)
        self.launch(SONIC_CD)
        self.remove()
        with self.new_events() as seen:
            self.insert(ROBIN)
        self.assertNotIn("game quits", seen)
        self.assertFalse([event for event in seen if event.startswith("es-de")])
        self.assertIn("screenshot", events())


# Only its own tests: those of ConsoleTests need managed games.
for name in dir(ConsoleTests):
    if name.startswith("test_"):
        setattr(UnmanagedConsoleTests, name, None)


def test_names() -> Iterator[str]:
    loader = unittest.TestLoader()
    for case in (ScriptTests, ConsoleTests, UnmanagedConsoleTests):
        for name in loader.getTestCaseNames(case):
            if getattr(case, name):
                yield f"{case.__name__}.{name}"


def main() -> int:
    if os.environ.get(IN_SANDBOX):
        program = unittest.main(argv=sys.argv, exit=False)
        return int(not program.result.wasSuccessful())
    if "GAMEKID_TIMEKEEPER" not in os.environ:
        os.environ["GAMEKID_TIMEKEEPER"] = build_timekeeper()
    failed = [name for name in sys.argv[1:] or test_names() if run_in_sandbox(name) != 0]
    print(f"failed: {', '.join(failed)}" if failed else "all passed")
    return int(bool(failed))


if __name__ == "__main__":
    sys.exit(main())
