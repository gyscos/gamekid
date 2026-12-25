#!/usr/bin/env python3
"""Tests of the analog stick: gamekid_stick.py on fields recorded from the real stick, and
what gamekid-pad makes of it for each kind of game.

Usage: test_stick.py [TEST...]   (needs python-evdev)

tests/stick/*.txt.gz: one sample per line (time in ms, field x y z in the sensor's steps), 2026-12-23.
"""

import gzip
import importlib.machinery
import importlib.util
import math
import pathlib
import sys
import tempfile
import unittest
from collections.abc import Iterator
from typing import NamedTuple

from evdev import ecodes as e

SOFTWARE = pathlib.Path(__file__).resolve().parent.parent
RECORDINGS = SOFTWARE / "tests/stick"
sys.dont_write_bytecode = True
sys.path.insert(0, str(SOFTWARE / "rootfs/usr/local/lib/gamekid"))
import gamekid_stick as stick  # noqa: E402
from gamekid_stick import CENTRE, Calibration, DirectedField, EightWay, Field, Point, StickFilter  # noqa: E402

# The circle that the stick drew in each recording (the sensor was taken off between them).
CALIBRATIONS = {
    "releases": Calibration(-0.056, -0.026, 1 / 0.806, 0, 0, 1 / 0.806),
    "lever-turned": Calibration(-0.056, -0.026, 1 / 0.806, 0, 0, 1 / 0.806),
    "held-tilts": Calibration(0.010, 0.006, 1 / 0.811, 0, 0, 1 / 0.811),
}
CIRCLES_S = ((5.7, 8.4), (50.1, 52.2))  # in held-tilts
HELD_S = ((10.9, 13.2), (15.3, 19.2), (21.3, 25.3), (27.6, 32.0), (39.2, 41.8), (44.2, 48.6))
GUIDED_BACK_S = 52.5  # the hand brought the stick back and let go


class Sample(NamedTuple):
    time_s: float
    field: Field


class Step(NamedTuple):
    time_s: float
    position: Point
    output: Point


def recording(name: str) -> Iterator[Sample]:
    with gzip.open(RECORDINGS / f"{name}.txt.gz", "rt") as lines:
        for line in lines:
            time_ms, *field = map(int, line.split())
            yield Sample(time_ms / 1000, Field(*field))


def play(name: str) -> list[Step]:
    """What the filter makes of a recording."""
    calibration, stick_filter = CALIBRATIONS[name], StickFilter()
    steps = []
    for time_s, field in recording(name):
        position = calibration.position(field)
        steps.append(Step(time_s, position, stick_filter.update(position, time_s)))
    return steps


def load_pad():
    loader = importlib.machinery.SourceFileLoader("gamekid_pad", str(SOFTWARE / "rootfs/usr/local/bin/gamekid-pad"))
    module = importlib.util.module_from_spec(importlib.util.spec_from_loader("gamekid_pad", loader))
    loader.exec_module(module)
    return module


def dipole(x: float, y: float, height: float = 1.0, strength: float = 700.0) -> Field:
    """The field of a magnet at an offset from the sensor's axis."""
    r = math.sqrt(x * x + y * y + height * height)
    scale = strength / 2 / r**5
    return Field(3 * x * height * scale, 3 * y * height * scale, (3 * height * height - r * r) * scale)


class Tilt(unittest.TestCase):
    def test_a_magnets_offset_is_found_again(self) -> None:
        for x, y in ((0, 0), (0.1, 0), (-0.5, 0.3), (0, -0.9), (1.3, 0.9)):  # the last: axial field reversed
            with self.subTest(x=x, y=y):
                found = stick.tilt(dipole(x, y))
                self.assertAlmostEqual(found.x, x)
                self.assertAlmostEqual(found.y, y)


class Calibrating(unittest.TestCase):
    TURN = math.radians(130)

    def true_direction(self, position: Point) -> Point:
        """The stick's direction for a sensor mounted turned and mirrored."""
        c, s = math.cos(self.TURN), math.sin(self.TURN)
        return Point(c * position.x + s * position.y, s * position.x - c * position.y)

    def directed_samples(self) -> list[DirectedField]:
        samples = []
        for time_s, field in recording("held-tilts"):
            if not any(start <= time_s <= end for start, end in CIRCLES_S):
                continue
            pushed = self.true_direction(CALIBRATIONS["held-tilts"].position(field))
            samples.append(DirectedField(field, Point(*(round(axis) if abs(axis) > 0.5 else 0 for axis in pushed))))
        return samples

    def test_two_circles_give_the_centre_the_size_and_the_directions(self) -> None:
        # 15 ms samples: three times over stands in for a slower circle.
        calibration = Calibration.fit(self.directed_samples() * 3)
        for time_s, field in recording("held-tilts"):
            if CIRCLES_S[0][0] <= time_s <= CIRCLES_S[0][1]:
                expected = self.true_direction(CALIBRATIONS["held-tilts"].position(field))
                self.assertLess(math.dist(calibration.position(field), expected), 0.08)

    def test_half_a_circle_is_refused(self) -> None:
        half = [sample for sample in self.directed_samples() if sample.direction.x >= 0] * 3
        with self.assertRaisesRegex(stick.CalibrationError, "directions seen"):
            Calibration.fit(half)

    def test_a_stick_left_alone_is_refused(self) -> None:
        with self.assertRaisesRegex(stick.CalibrationError, "0 samples with the stick pushed"):
            Calibration.fit([DirectedField(dipole(0, 0), CENTRE)] * 1000)

    def test_it_survives_its_file(self) -> None:
        with tempfile.TemporaryDirectory() as folder:
            path = pathlib.Path(folder) / "stick.json"
            CALIBRATIONS["releases"].save(path)
            self.assertEqual(Calibration.load(path), CALIBRATIONS["releases"])


class Filtering(unittest.TestCase):
    def test_a_released_stick_is_at_zero_wherever_it_rests(self) -> None:
        steps = play("releases")
        # A release: from the gate's edge into the middle, where it then stays (the player waited about
        # a second before the next push).
        releases = 0
        was_at_edge = False
        for i, step in enumerate(steps):
            radius = math.hypot(*step.position)
            was_at_edge |= radius > 0.8
            if radius > stick.REST_RADIUS or not was_at_edge:
                continue
            was_at_edge = False
            after = [later for later in steps[i:] if later.time_s <= step.time_s + 0.8]
            if max(math.hypot(*later.position) for later in after) > stick.REBOUND_RADIUS:
                continue
            releases += 1
            self.assertEqual({later.output for later in after}, {CENTRE}, f"at {step.time_s:.1f} s")
        self.assertGreaterEqual(releases, 39)

    def test_a_held_tilt_keeps_its_output(self) -> None:
        steps = play("held-tilts")
        for start, end in HELD_S:
            lengths = [math.hypot(*step.output) for step in steps if start <= step.time_s <= end]
            self.assertGreater(min(lengths), 0.2, f"at {start} s")

    def test_a_stick_guided_back_by_hand_is_at_zero_once_it_lies_still(self) -> None:
        still_since = GUIDED_BACK_S + stick.STILL_S + 0.3
        outputs = {step.output for step in play("held-tilts") if step.time_s >= still_since}
        self.assertEqual(outputs, {CENTRE})

    def test_the_edge_gives_full_output_in_its_direction(self) -> None:
        for step in play("held-tilts"):
            if math.hypot(*step.position) >= 0.97:
                self.assertGreater(math.hypot(*step.output), 0.99)
                turn = math.atan2(step.output.y, step.output.x) - math.atan2(step.position.y, step.position.x)
                self.assertLess(abs(math.degrees(math.remainder(turn, math.tau))), 2)

    def test_a_turned_lever_is_at_zero_once_it_lies_still(self) -> None:
        outputs = {step.output for step in play("lever-turned") if step.time_s > 35.2 or 1.1 < step.time_s < 9}
        self.assertEqual(outputs, {CENTRE})


class EightDirections(unittest.TestCase):
    @staticmethod
    def pushed(angle_deg: float, length: float = 1.0) -> Point:
        return Point(length * math.cos(math.radians(angle_deg)), length * math.sin(math.radians(angle_deg)))

    def test_each_direction_gets_an_eighth_of_the_circle(self) -> None:
        directions = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)]
        for i, direction in enumerate(directions):
            for offset_deg in (-22, 0, 22):
                self.assertEqual(EightWay().update(self.pushed(45 * i + offset_deg)), direction)

    def test_a_stick_near_a_border_keeps_its_direction(self) -> None:
        eight_way = EightWay()
        self.assertEqual(eight_way.update(self.pushed(180)), (-1, 0))
        self.assertEqual(eight_way.update(self.pushed(-154)), (-1, 0))
        self.assertEqual(eight_way.update(self.pushed(-151)), (-1, -1))
        self.assertEqual(eight_way.update(self.pushed(-161)), (-1, -1))
        self.assertEqual(eight_way.update(self.pushed(-164)), (-1, 0))

    def test_it_lets_go_nearer_to_the_centre_than_it_starts(self) -> None:
        eight_way = EightWay()
        lengths = (0.45, 0.55, 0.45, 0.3, 0.45)
        self.assertEqual([eight_way.update(self.pushed(0, length)) for length in lengths],
                         [CENTRE, (1, 0), (1, 0), CENTRE, CENTRE])

    def test_a_circle_with_the_real_stick_goes_through_all_directions_in_order(self) -> None:
        for start_s, end_s in CIRCLES_S:
            eight_way = EightWay()
            changes: list[Point] = []
            for step in play("held-tilts"):
                direction = eight_way.update(step.output)
                if start_s + 0.3 <= step.time_s <= end_s - 0.3 and direction not in changes[-1:]:
                    changes.append(direction)
            self.assertEqual(len(set(changes)), 8)
            for before, after in zip(changes, changes[1:]):
                self.assertEqual(math.dist(before, after), 1)  # to a neighbour, never through the centre

    def test_a_released_stick_gives_no_opposite_direction(self) -> None:
        eight_way = EightWay()
        previous = CENTRE
        for step in play("releases"):
            direction = eight_way.update(step.output)
            if direction != CENTRE and previous != CENTRE:
                self.assertLess(math.dist(direction, previous), 2, f"at {step.time_s:.2f} s")
            previous = direction


class FakePad:
    def __init__(self) -> None:
        self.axes = {e.ABS_X: 0, e.ABS_Y: 0}

    def write(self, _type: int, code: int, value: int) -> None:
        self.axes[code] = value

    def syn(self) -> None:
        pass

    def stick(self) -> tuple[int, int]:
        return self.axes[e.ABS_X], self.axes[e.ABS_Y]


class FakeAnalog:
    def __init__(self) -> None:
        self.value: Point | None = CENTRE

    def output(self) -> Point | None:
        return self.value


class ChoosingTheMode(unittest.TestCase):
    pad_module = load_pad()

    def setUp(self) -> None:
        self.is_analog_game = False
        self.pad, self.analog = FakePad(), FakeAnalog()
        self.stick = self.pad_module.LeftStick(self.pad, self.analog, lambda: self.is_analog_game)

    def start_game(self, is_analog: bool) -> None:
        self.is_analog_game = is_analog
        self.stick.next_mode_check = 0  # the last look for a game is long ago

    def push(self, switch: int, sensor: float | None) -> None:
        self.stick.set_switch(e.ABS_X, {-1: 0, 0: 127, 1: 255}[switch])
        self.analog.value = None if sensor is None else Point(sensor, 0.0)
        self.stick.update()

    def test_a_2d_game_gets_full_directions(self) -> None:
        self.push(0, 0.3)
        self.assertEqual(self.pad.stick(), (0, 0))
        self.push(1, 0.6)
        self.assertEqual(self.pad.stick(), (32767, 0))
        self.push(-1, -0.6)
        self.assertEqual(self.pad.stick(), (-32768, 0))

    def test_a_2d_game_gets_a_diagonal_that_closes_one_switch(self) -> None:
        self.stick.set_switch(e.ABS_X, 255)
        self.analog.value = Point(0.7, -0.6)
        self.stick.update()
        self.assertEqual(self.pad.stick(), (32767, -32768))

    def test_without_the_sensor_a_2d_game_gets_the_switches(self) -> None:
        self.push(-1, None)
        self.assertEqual(self.pad.stick(), (-32768, 0))

    def test_an_analog_game_gets_the_sensor(self) -> None:
        self.start_game(is_analog=True)
        self.push(0, 0.25)
        self.assertEqual(self.pad.stick(), (8192, 0))
        self.push(1, 0.5)
        self.assertEqual(self.pad.stick(), (16384, 0))
        self.push(0, 0.0)
        self.assertEqual(self.pad.stick(), (0, 0))

    def test_the_menu_after_an_analog_game_gets_directions_again(self) -> None:
        self.start_game(is_analog=True)
        self.push(0, 0.25)
        self.push(0, 0.0)
        self.start_game(is_analog=False)
        self.push(0, 0.25)
        self.assertEqual(self.pad.stick(), (0, 0))

    def test_without_the_sensor_an_analog_game_gets_the_switches(self) -> None:
        self.start_game(is_analog=True)
        self.push(1, None)
        self.assertEqual(self.pad.stick(), (32767, 0))

    def test_a_stick_held_during_a_lock_counts_only_after_its_release(self) -> None:
        self.push(1, 1.0)
        self.stick.release()
        self.assertEqual(self.pad.stick(), (0, 0))
        self.push(1, 1.0)
        self.assertEqual(self.pad.stick(), (0, 0))
        self.push(0, 0.0)
        self.push(1, 1.0)
        self.assertEqual(self.pad.stick(), (32767, 0))


class ChoosingAnalogGames(unittest.TestCase):
    PS1 = ["/usr/bin/retroarch", "-L", "/usr/lib/libretro/mednafen_psx_hw_libretro.so"]

    def setUp(self) -> None:
        self.pad_module = load_pad()
        self.pad_module.PS1_REMAPS = SOFTWARE / "rootfs" / self.pad_module.PS1_REMAPS.relative_to("/")

    def test_a_ps1_game_is_analog_with_a_dualshock_remap(self) -> None:
        is_analog = self.pad_module.is_analog_retroarch
        self.assertTrue(is_analog([*self.PS1, "/games/roms/games/Spyro the Dragon (Europe).m3u"]))
        self.assertFalse(is_analog([*self.PS1, "/games/roms/games/Another Game.m3u"]))

    def test_the_other_cores(self) -> None:
        is_analog = self.pad_module.is_analog_retroarch
        self.assertTrue(is_analog(["retroarch", "-L", "/usr/lib/libretro/dolphin_libretro.so", "a.rvz"]))
        self.assertFalse(is_analog(["retroarch", "-L", "/usr/lib/libretro/snes9x_libretro.so", "a.sfc"]))


if __name__ == "__main__":
    unittest.main()
