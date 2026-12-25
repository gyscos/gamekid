"""The PinSim's analog stick: a magnet under the lever and a TLV493D sensor, which an RP2350 board
reads (gk2000/software/stick-firmware).

The raw field becomes a position (tilt, Calibration), and the position becomes the stick's output
(StickFilter). Positions and outputs are in units of the full travel: x to the right, y down (as
evdev), length 1 at the gate's edge.
"""

import json
import math
import os
import select
import struct
import time
from collections import deque
from collections.abc import Sequence
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import NamedTuple

CALIBRATION_FILE = Path("/var/lib/gamekid/stick.json")  # written by gamekid-stick-calibrate

BOARD_HID_ID = "00001209:00000001"  # as in the uevent of its hidraw device
REPORT = struct.Struct("<hhhBB")  # field x, y, z, status, sequence number
STATUS_OK = 0
MIN_FIELD = 100  # sensor steps, ~10 mT: a third of the weakest field in the gate, so the magnet is gone
REPORT_TIMEOUT_S = 0.25  # the board reports every 10 ms


class Point(NamedTuple):
    x: float
    y: float


class Field(NamedTuple):
    """A magnetic field, in the sensor's steps of 0.098 mT."""

    x: float
    y: float
    z: float


CENTRE = Point(0.0, 0.0)


def tilt(field: Field) -> Point:
    """The magnet's offset from the sensor's axis, divided by its height above the sensor.

    The magnet counts as a dipole along the sensor's z axis. The sideways field alone is ambiguous: it
    falls again towards the edge, while its ratio to the axial field keeps growing."""
    sideways = math.hypot(field.x, field.y)
    if sideways == 0:
        return CENTRE
    # sideways / axial = 3 t / (2 - t^2), solved for t. This form also holds where the axial field is 0
    # or reversed (t beyond sqrt(2)).
    ratio = 4 * sideways / (3 * field.z + math.hypot(3 * field.z, math.sqrt(8) * sideways))
    return Point(field.x / sideways * ratio, field.y / sideways * ratio)


class CalibrationError(Exception):
    """The recorded samples don't show the whole gate."""


@dataclass(frozen=True)
class DirectedField:
    """A sample recorded for a calibration."""

    field: Field
    direction: Point  # where the stick's switches say it is pushed: -1, 0 or 1 on each axis


@dataclass(frozen=True)
class Calibration:
    """How the sensor sits under the stick: position = matrix * (tilt - centre)."""

    centre_x: float
    centre_y: float
    x_from_x: float
    x_from_y: float
    y_from_x: float
    y_from_y: float

    def position(self, field: Field) -> Point:
        raw = tilt(field)
        x, y = raw.x - self.centre_x, raw.y - self.centre_y
        return Point(self.x_from_x * x + self.x_from_y * y, self.y_from_x * x + self.y_from_y * y)

    def save(self, path: Path) -> None:
        partial = path.with_suffix(".new")
        partial.write_text(json.dumps(asdict(self), indent=1) + "\n")
        partial.replace(path)

    @classmethod
    def load(cls, path: Path) -> "Calibration":
        return cls(**json.loads(path.read_text()))

    @classmethod
    def fit(cls, samples: Sequence[DirectedField]) -> "Calibration":
        """Fits the circle that the stick draws along the gate, and turns it as the switches say.

        Raises CalibrationError when the samples leave a part of the circle out."""
        edge = [(tilt(sample.field), sample.direction) for sample in samples if sample.direction != CENTRE]
        if len(edge) < MIN_EDGE_SAMPLES:
            raise CalibrationError(f"only {len(edge)} samples with the stick pushed")
        circle = fit_circle([point for point, _ in edge])
        # A switch closes before the gate: keep what lies on the gate, and fit again.
        for _ in range(3):
            edge = [(point, direction) for point, direction in edge
                    if math.dist(point, circle.centre) > EDGE_SHARE * circle.radius]
            circle = fit_circle([point for point, _ in edge])
        directions = [
            Point((point.x - circle.centre.x) / circle.radius, (point.y - circle.centre.y) / circle.radius)
            for point, _ in edge
        ]
        covered = {int((math.atan2(d.y, d.x) / math.tau % 1) * SECTORS) for d in directions}
        if len(covered) < SECTORS:
            raise CalibrationError(f"only {len(covered)} of {SECTORS} directions seen along the edge")
        return cls(circle.centre.x, circle.centre.y,
                   *(value / circle.radius for value in fit_turn(directions, [switches for _, switches in edge])))


MIN_EDGE_SAMPLES = 200
EDGE_SHARE = 0.85  # of the circle's radius
SECTORS = 16
MIN_AGREEMENT = 0.8  # mean cosine between the fitted directions and the switches (0.95 if perfect)


class Circle(NamedTuple):
    centre: Point
    radius: float


def fit_circle(points: Sequence[Point]) -> Circle:
    """The least-squares circle through the points (Kåsa)."""
    n = len(points)
    if n < 3:
        raise CalibrationError("too few samples along the edge")
    mean = Point(sum(p.x for p in points) / n, sum(p.y for p in points) / n)
    shifted = [Point(p.x - mean.x, p.y - mean.y) for p in points]
    xx = sum(p.x * p.x for p in shifted)
    yy = sum(p.y * p.y for p in shifted)
    xy = sum(p.x * p.y for p in shifted)
    x_square = sum(p.x * (p.x * p.x + p.y * p.y) for p in shifted) / 2
    y_square = sum(p.y * (p.x * p.x + p.y * p.y) for p in shifted) / 2
    determinant = xx * yy - xy * xy
    if determinant <= 0:
        raise CalibrationError("the samples lie on a line")
    x = (x_square * yy - y_square * xy) / determinant
    y = (y_square * xx - x_square * xy) / determinant
    return Circle(Point(mean.x + x, mean.y + y), math.sqrt(x * x + y * y + (xx + yy) / n))


def fit_turn(directions: Sequence[Point], switches: Sequence[Point]) -> tuple[float, float, float, float]:
    """The turn, mirrored or not, that best takes the directions to those of the switches, as a matrix
    by rows."""
    unit = [Point(s.x / math.hypot(*s), s.y / math.hypot(*s)) for s in switches]
    best = None
    for mirror in (1, -1):
        cosine = sum(d.x * u.x + mirror * d.y * u.y for d, u in zip(directions, unit))
        sine = sum(d.x * u.y - mirror * d.y * u.x for d, u in zip(directions, unit))
        agreement = math.hypot(cosine, sine) / len(directions)
        if best is None or agreement > best[0]:
            c, s = cosine / math.hypot(cosine, sine), sine / math.hypot(cosine, sine)
            best = (agreement, (c, -s * mirror, s, c * mirror))
    if best[0] < MIN_AGREEMENT:
        raise CalibrationError(f"the sensor and the switches disagree on the directions ({best[0]:.2f})")
    return best[1]


# The stick doesn't come back to one centre: it stops up to REST_RADIUS away, on the side that it came
# from, and turning the lever moves an off-axis magnet's field. So the centre is learned at each rest.
REST_RADIUS = 0.40
# A free stick lies stiller than any hand holds it: over STILL_S its position spreads up to 0.010.
STILL_S = 1.0
STILL_SPREAD = 0.010
# A released stick springs back several times faster than a hand moves it: from beyond RETURN_FROM over at
# least RETURN_DISTANCE within RETURN_S. It swings through, to less than REBOUND_RADIUS on the other
# side, and rests once it spreads less than SETTLED_SPREAD over SETTLED_S.
RETURN_FROM = 0.40
RETURN_DISTANCE = 0.30
RETURN_S = 0.045
REBOUND_RADIUS = 0.75
RETURN_TIMEOUT_S = 0.4
SETTLED_S = 0.06
SETTLED_SPREAD = 0.03
DEAD_ZONE = 0.08  # around the learned centre
FULL_AT = 0.92  # output 1 from here, so that every direction reaches it


class TimedPoint(NamedTuple):
    time_s: float
    position: Point


class StickFilter:
    """Turns positions into the stick's output: zero at rest, wherever the stick rests."""

    def __init__(self) -> None:
        self.centre = CENTRE
        self.history: deque[TimedPoint] = deque()  # the last STILL_S
        self.return_start_s: float | None = None  # while it springs back

    def update(self, position: Point, now_s: float) -> Point:
        if self.history and now_s - self.history[-1].time_s > REPORT_TIMEOUT_S:
            self.history.clear()
        self.history.append(TimedPoint(now_s, position))
        while now_s - self.history[0].time_s > STILL_S:
            self.history.popleft()
        self.follow_return(position, now_s)
        if self.return_start_s is not None:
            return CENTRE
        if math.hypot(*position) < REST_RADIUS and self.spread(STILL_S) <= STILL_SPREAD:
            self.centre = self.mean(STILL_S)
        return self.output(position)

    def follow_return(self, position: Point, now_s: float) -> None:
        """Notices a released stick that springs back, and takes the place where it stops as the centre."""
        radius = math.hypot(*position)
        if radius > REBOUND_RADIUS:
            self.return_start_s = None
            return
        if self.return_start_s is None:
            if any(math.hypot(*earlier) > max(RETURN_FROM, radius) and math.dist(earlier, position) >= RETURN_DISTANCE
                   for earlier in self.recent(RETURN_S)):
                self.return_start_s = now_s
            return
        if now_s - self.return_start_s > RETURN_TIMEOUT_S:
            self.return_start_s = None
        elif now_s - self.return_start_s >= SETTLED_S and self.spread(SETTLED_S) <= SETTLED_SPREAD:
            self.return_start_s = None
            if radius < REST_RADIUS:
                self.centre = self.mean(SETTLED_S)

    def recent(self, duration_s: float) -> list[Point]:
        start_s = self.history[-1].time_s - duration_s
        return [point.position for point in self.history if point.time_s >= start_s]

    def spread(self, duration_s: float) -> float:
        """The larger side of the box around the last positions; infinite before duration_s of them."""
        if self.history[-1].time_s - self.history[0].time_s < 0.95 * duration_s:
            return math.inf
        points = self.recent(duration_s)
        return max(max(axis) - min(axis) for axis in zip(*points))

    def mean(self, duration_s: float) -> Point:
        points = self.recent(duration_s)
        return Point(*(sum(axis) / len(points) for axis in zip(*points)))

    def output(self, position: Point) -> Point:
        # The learned centre counts fully near it and not at all at the edge, where the gate, not the
        # rest position, gives the direction.
        share = min(1.0, max(0.0, (1 - math.hypot(*position)) / (1 - math.hypot(*self.centre))))
        x, y = position.x - share * self.centre.x, position.y - share * self.centre.y
        length = math.hypot(x, y)
        if length <= DEAD_ZONE:
            return CENTRE
        scale = min(1.0, (length - DEAD_ZONE) / (FULL_AT - DEAD_ZONE)) / length
        return Point(x * scale, y * scale)


DIRECTION_ON = 0.5  # of the output, to give a direction
DIRECTION_OFF = 0.35  # of the output, to stop giving it
DIRECTION_ANGLE = math.tau / 8
DIRECTION_OVERLAP = math.radians(5)  # past the border to the next direction before it changes


class EightWay:
    """Turns the stick's outputs into the 8 directions of a d-pad, each axis -1, 0 or 1."""

    def __init__(self) -> None:
        self.direction: int | None = None  # in steps of DIRECTION_ANGLE from the right, turning down

    def update(self, output: Point) -> Point:
        if math.hypot(*output) < (DIRECTION_ON if self.direction is None else DIRECTION_OFF):
            self.direction = None
            return CENTRE
        angle = math.atan2(output.y, output.x)
        if self.direction is None or self.angle_from(angle) > DIRECTION_ANGLE / 2 + DIRECTION_OVERLAP:
            self.direction = round(angle / DIRECTION_ANGLE)
        held = self.direction * DIRECTION_ANGLE
        return Point(round(math.cos(held)), round(math.sin(held)))

    def angle_from(self, angle: float) -> float:
        """Between an angle and the current direction."""
        return abs(math.remainder(angle - self.direction * DIRECTION_ANGLE, math.tau))


def find_board() -> Path | None:
    for device in Path("/sys/class/hidraw").glob("*"):
        try:
            if BOARD_HID_ID in (device / "device/uevent").read_text():
                return Path("/dev") / device.name
        except OSError:  # it was just unplugged
            continue
    return None


class StickBoard:
    """The sensor board's reports. Raises OSError when there is no board, or once it is unplugged."""

    def __init__(self) -> None:
        path = find_board()
        if path is None:
            raise FileNotFoundError("no stick sensor board")
        self.fd = os.open(path, os.O_RDONLY | os.O_NONBLOCK)

    def close(self) -> None:
        os.close(self.fd)

    def fields(self) -> list[Field | None]:
        """The fields reported since the last call, oldest first; None where the sensor or the magnet
        was missing."""
        fields = []
        while select.select([self.fd], [], [], 0)[0]:
            report = os.read(self.fd, 64)
            if len(report) != REPORT.size:
                raise OSError(f"stick report of {len(report)} bytes")
            x, y, z, status, _ = REPORT.unpack(report)
            is_valid = status == STATUS_OK and math.hypot(x, y, z) >= MIN_FIELD
            fields.append(Field(x, y, z) if is_valid else None)
        return fields


BOARD_RETRY_S = 2.0


class AnalogStick:
    """The stick's output as the sensor sees it, for as long as the board, its sensor and a calibration
    are there."""

    def __init__(self, calibration: Calibration) -> None:
        self.calibration = calibration
        self.board: StickBoard | None = None
        self.filter = StickFilter()
        self.next_attempt_s = 0.0
        self.last_report_s = 0.0
        self.last_output: Point | None = None

    def fds(self) -> list[int]:
        return [self.board.fd] if self.board else []

    def timeout_s(self) -> float:
        """Seconds until poll must be called even without a report."""
        due_s = self.last_report_s + REPORT_TIMEOUT_S if self.board else self.next_attempt_s
        return max(0.0, due_s - time.monotonic())

    def poll(self) -> None:
        """Connects to the board if it is due, and takes its new reports in."""
        now_s = time.monotonic()
        if self.board is None:
            if now_s < self.next_attempt_s:
                return
            self.next_attempt_s = now_s + BOARD_RETRY_S
            try:
                self.board = StickBoard()
            except OSError:
                return
            self.last_report_s = now_s
            self.filter = StickFilter()
        try:
            fields = self.board.fields()
        except OSError:
            self.disconnect()
            return
        if not fields and now_s - self.last_report_s >= REPORT_TIMEOUT_S:
            self.disconnect()
            return
        for field in fields:
            self.last_report_s = now_s
            self.last_output = field and self.filter.update(self.calibration.position(field), now_s)

    def disconnect(self) -> None:
        self.board.close()
        self.board = None
        self.last_output = None

    def close(self) -> None:
        if self.board:
            self.disconnect()

    def output(self) -> Point | None:
        """The stick's output now, or None without a working sensor."""
        return self.last_output
