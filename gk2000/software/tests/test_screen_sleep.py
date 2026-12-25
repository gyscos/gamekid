#!/usr/bin/env python3
"""Tests of gamekid-pad's screen sleep, on a fake clock and fake cgroups.

Usage: test_screen_sleep.py [TEST...]   (needs python-evdev)
"""

import importlib.machinery
import importlib.util
import os
import pathlib
import pwd
import sys
import tempfile
import types
import unittest
from unittest import mock

SOFTWARE = pathlib.Path(__file__).resolve().parent.parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(SOFTWARE / "rootfs/usr/local/lib/gamekid"))

STEAM_SCOPE = "app-steam-app1055540-1.scope"
TICK_S = 0.5


def load_pad() -> types.ModuleType:
    loader = importlib.machinery.SourceFileLoader("gamekid_pad", str(SOFTWARE / "rootfs/usr/local/bin/gamekid-pad"))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader(loader.name, loader))
    sys.modules[loader.name] = module
    loader.exec_module(module)
    return module


pad = load_pad()
Screen = pad.Screen


class ScreenSleepTest(unittest.TestCase):
    def setUp(self) -> None:
        self.now = 1000.0
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.app_slice = pathlib.Path(folder.name)
        self.shown: list[str] = []  # what the splash and the HDMI output did, in order
        for patch in (
            mock.patch.object(pad.time, "monotonic", lambda: self.now),
            mock.patch.object(pad.pwd, "getpwnam", lambda _: pwd.getpwuid(os.getuid())),
            mock.patch.object(pad.ScreenSleep, "set_convar", self.set_convar),
            mock.patch.object(pad.subprocess, "Popen", self.start_splash),
        ):
            patch.start()
            self.addCleanup(patch.stop)
        self.screen = pad.ScreenSleep(mock.Mock())
        self.screen.app_slice = self.app_slice
        self.shown.clear()

    def start_splash(self, _command: list[str], **_options: object) -> mock.Mock:
        self.shown.append("splash in")
        splash = mock.Mock()
        splash.poll.return_value = None
        splash.terminate.side_effect = lambda: self.shown.append("splash out")
        return splash

    def set_convar(self, name: str, value: int) -> bool:
        if name == pad.SCREEN_SLEEP_CONVAR:
            self.shown.append("off" if value else "on")
        else:
            self.is_composited = value == 1
        return True

    def set_game(self, scope: str, *, is_frozen: bool) -> None:
        folder = self.app_slice / scope
        folder.mkdir(exist_ok=True)
        (folder / "cgroup.procs").write_text("4242\n")
        (folder / "cgroup.events").write_text(f"populated 1\nfrozen {int(is_frozen)}\n")

    def wait(self, duration_s: float) -> None:
        end = self.now + duration_s
        while self.now < end:
            self.now += TICK_S
            self.screen.tick()

    def test_a_running_game_keeps_the_screen_on(self) -> None:
        for scope in (pad.GAME_SCOPE, STEAM_SCOPE):
            with self.subTest(scope):
                self.set_game(scope, is_frozen=False)
                self.wait(3 * pad.SCREEN_IDLE_S)
                self.assertEqual(self.screen.state, Screen.AWAKE)
                (self.app_slice / scope / "cgroup.procs").write_text("")

    def test_a_paused_game_does_not(self) -> None:
        for scope in (pad.GAME_SCOPE, STEAM_SCOPE):
            with self.subTest(scope):
                self.set_game(scope, is_frozen=True)
                self.screen.set_locked(True)
                self.wait(pad.LOCKED_SCREEN_IDLE_S - 5)
                self.assertEqual(self.screen.state, Screen.AWAKE)
                self.wait(10)
                self.assertEqual(self.screen.state, Screen.ASLEEP)
                self.screen.note_input()
                self.wait(pad.WAKE_SPLASH_S + 2)

    def test_input_shows_the_splash_then_the_lock_screen(self) -> None:
        self.set_game(pad.GAME_SCOPE, is_frozen=True)
        self.screen.set_locked(True)
        self.wait(pad.LOCKED_SCREEN_IDLE_S + 5)
        self.assertEqual(self.shown, ["splash in", "off"])
        self.screen.note_input()
        self.assertEqual(self.shown[2:], ["on"])
        self.assertFalse(self.screen.is_accepting_input())
        self.assertTrue(self.is_composited)
        self.wait(pad.WAKE_SPLASH_S + 2)
        self.assertFalse(self.is_composited)
        self.assertEqual(self.shown[3:], ["splash out"])
        self.assertTrue(self.screen.is_accepting_input())

    def test_a_lock_restarts_the_idle_time(self) -> None:
        self.set_game(pad.GAME_SCOPE, is_frozen=False)
        self.wait(2 * pad.SCREEN_IDLE_S)  # a film: no input
        self.set_game(pad.GAME_SCOPE, is_frozen=True)
        self.screen.set_locked(True)
        self.wait(pad.LOCKED_SCREEN_IDLE_S - 5)
        self.assertEqual(self.screen.state, Screen.AWAKE)

    def test_a_lock_leaves_a_sleeping_screen_off(self) -> None:
        self.wait(pad.SCREEN_IDLE_S + 5)
        self.assertEqual(self.screen.state, Screen.ASLEEP)
        self.screen.set_locked(True)
        self.wait(5)
        self.assertEqual(self.screen.state, Screen.ASLEEP)

    def test_the_menu_keeps_its_own_idle_time(self) -> None:
        self.wait(pad.SCREEN_IDLE_S - 5)
        self.assertEqual(self.screen.state, Screen.AWAKE)
        self.wait(10)
        self.assertEqual(self.screen.state, Screen.ASLEEP)

    def test_input_restarts_the_locked_idle_time(self) -> None:
        self.screen.set_locked(True)
        self.wait(pad.LOCKED_SCREEN_IDLE_S - 5)
        self.screen.note_input()
        self.wait(pad.LOCKED_SCREEN_IDLE_S - 5)
        self.assertEqual(self.screen.state, Screen.AWAKE)


if __name__ == "__main__":
    unittest.main()
