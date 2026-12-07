"""Engraving artwork for the control panel, as 2D paths in panel coordinates.

Coordinates are mm: u along the cabinet width (same as X), v along the panel slope
measured from its front edge. Paths are geometry only, so the same artwork can be
drawn in the concept render or exported to SVG for the laser.
"""
import math
from dataclasses import dataclass
from enum import Enum

import numpy as np

Point = tuple[float, float]


class Style(Enum):
    TRON = "tron"
    NOUVEAU = "nouveau"


@dataclass
class Controls:
    """Centres of the controls on the panel."""
    stick: Point
    ball: Point
    clicks: list[Point]
    start_select: list[Point]
    buttons: list[Point]


@dataclass
class Extent:
    """Usable engraving area: between the side panels, front edge to back edge."""
    u0: float
    u1: float
    v0: float
    v1: float


@dataclass
class Path:
    """A stroked line (`widths` per point, mm) or, when `widths` is None, a filled shape."""
    points: np.ndarray  # (N, 2)
    widths: np.ndarray | None
    closed: bool = False


# radii (mm) of the hardware rings that sit on the panel: art must stay outside them
STICK_WASHER_R = 20.0
BALL_BEZEL_R = 46.0
BUTTON_RING_R = 16.9
SMALL_RING_R = 13.5


def line(pts, w=1.2, closed=False) -> Path:
    pts = np.asarray(pts, float)
    return Path(pts, np.full(len(pts), w), closed)


def tapered(pts, w0, w1) -> Path:
    pts = np.asarray(pts, float)
    return Path(pts, np.linspace(w0, w1, len(pts)))


def arc(c, r, a0_deg, a1_deg, n=48) -> np.ndarray:
    a = np.radians(np.linspace(a0_deg, a1_deg, n))
    return np.stack([c[0] + r * np.cos(a), c[1] + r * np.sin(a)], axis=1)


def ring(c, r, w=1.2, n=72) -> Path:
    return line(arc(c, r, 0, 360, n)[:-1], w, closed=True)


def bezier(p0, p1, p2, p3, n=40) -> np.ndarray:
    t = np.linspace(0, 1, n)[:, None]
    p0, p1, p2, p3 = (np.asarray(q, float) for q in (p0, p1, p2, p3))
    return (1 - t) ** 3 * p0 + 3 * (1 - t) ** 2 * t * p1 + 3 * (1 - t) * t ** 2 * p2 + t ** 3 * p3


def spiral(c, r0, r1, a0_deg, sweep_deg, n=60) -> np.ndarray:
    """Spiral from radius r0 at angle a0 to r1 after `sweep_deg` (sign = direction)."""
    s = np.linspace(0, 1, n)
    a = np.radians(a0_deg + sweep_deg * s)
    r = r0 + (r1 - r0) * s
    return np.stack([c[0] + r * np.cos(a), c[1] + r * np.sin(a)], axis=1)


def cross2(a, b) -> float:
    return float(a[0] * b[1] - a[1] * b[0])


def hull_outline(centers, r, w=1.2) -> Path:
    """Closed outline around a group of circles (convex hull of the circles)."""
    pts = np.concatenate([arc(c, r, 0, 360, 36)[:-1] for c in centers])
    pts = sorted(map(tuple, pts))

    def half(seq):
        out = []
        for q in seq:
            while len(out) >= 2 and cross2(np.subtract(out[-1], out[-2]), np.subtract(q, out[-2])) <= 0:
                out.pop()
            out.append(q)
        return out
    lower, upper = half(pts), half(pts[::-1])
    return line(lower[:-1] + upper[:-1], w, closed=True)


def leaf(base, angle_deg, length, width) -> Path:
    """Filled almond-shaped leaf starting at `base`, pointing along `angle_deg`."""
    s = np.linspace(-1, 1, 24)
    x = (s + 1) / 2 * length
    y = width / 2 * (1 - s ** 2)
    pts = np.concatenate([np.stack([x, y], 1), np.stack([x, -y], 1)[::-1]])
    a = math.radians(angle_deg)
    rot = np.array([[math.cos(a), -math.sin(a)], [math.sin(a), math.cos(a)]])
    return Path(pts @ rot.T + np.asarray(base, float), None)


def petal(c, r0, r1, angle_deg, width, w=1.0) -> Path:
    """Almond outline between radii r0 and r1 around centre c."""
    a = math.radians(angle_deg)
    base = (c[0] + r0 * math.cos(a), c[1] + r0 * math.sin(a))
    shape = leaf(base, angle_deg, r1 - r0, width)
    return line(shape.points, w, closed=True)


def via(c, r=2.4) -> Path:
    return ring(c, r, w=1.0, n=20)


def polar(c, r, a_deg) -> Point:
    a = math.radians(a_deg)
    return (c[0] + r * math.cos(a), c[1] + r * math.sin(a))


def tron(ctl: Controls, ext: Extent) -> list[Path]:
    """Circuit-board look: halos, dial ticks, chamfered border, traces ending in vias."""
    out = []
    m = 9.0
    u0, u1, v0, v1 = ext.u0 + m, ext.u1 - m, ext.v0 + m, ext.v1 - 7.0
    ch = 14.0
    bu, bv = ctl.ball
    gap0, gap1 = bu - 62, bu + 62  # border opens around the click buttons
    out.append(line([(gap0, v0), (u0 + ch, v0), (u0, v0 + ch), (u0, v1 - ch), (u0 + ch, v1),
                     (u1 - ch, v1), (u1, v1 - ch), (u1, v0 + ch), (u1 - ch, v0), (gap1, v0)]))
    out += [via((gap0 - 2.4, v0)), via((gap1 + 2.4, v0))]

    su, sv = ctl.stick
    out.append(ring(ctl.stick, 27))
    for k in range(8):  # gate directions
        r1 = 39 if k % 2 == 0 else 35
        out.append(line([polar(ctl.stick, 31, 45 * k), polar(ctl.stick, r1, 45 * k)], 1.6))

    out.append(ring(ctl.ball, 52, 1.4))
    for k in range(48):
        a = 7.5 * k
        long_tick = k % 6 == 3  # diagonals
        out.append(line([polar(ctl.ball, 56, a), polar(ctl.ball, 63 if long_tick else 59.5, a)], 1.0))

    out.append(hull_outline(ctl.clicks, 21))
    out.append(hull_outline(ctl.buttons, 22))
    for c in ctl.start_select:
        out.append(ring(c, 18))
        out.append(line([(c[0], c[1] + 18), (c[0], v1)]))

    # traces
    out.append(line([(su - 27, sv), (u0, sv)]))
    out.append(line([(su, sv - 27), (su, sv - 48), (su - 14, sv - 62)]))
    out.append(via((su - 15.7, sv - 63.7)))
    out.append(line([(bu, bv - 52), (bu, ctl.clicks[0][1] + 21)]))
    out.append(line([(bu - 52, bv), (bu - 76, bv), polar(ctl.stick, 27, 20)]))
    left_btn = min(ctl.buttons, key=lambda q: q[0])
    out.append(line([(bu + 52, bv), (left_btn[0] - 22, bv)]))
    right_btn = max(ctl.buttons, key=lambda q: (q[0], -q[1]))
    out.append(line([(right_btn[0] + 22, right_btn[1]), (u1, right_btn[1])]))
    back_btn = max(ctl.buttons, key=lambda q: (q[1], q[0]))
    out.append(line([(back_btn[0] + 22, back_btn[1]), (back_btn[0] + 32, back_btn[1]),
                     (back_btn[0] + 44, back_btn[1] + 12)]))
    out.append(via((back_btn[0] + 45.7, back_btn[1] + 13.7)))
    return out


def nouveau(ctl: Controls, ext: Extent) -> list[Path]:
    """Art-nouveau look: whiplash vines with leaves and curls, a petal halo round the ball."""
    out = []
    u0, u1, v0, v1 = ext.u0, ext.u1, ext.v0, ext.v1

    # petal halo, back half of the ball (front half leads down to the clicks)
    out.append(ring(ctl.ball, 52, 1.6))
    for k in range(9):
        out.append(petal(ctl.ball, 55, 67, 10 + 20 * k, 9))

    # tendrils from the halo wrapping each click button
    for c, sgn in zip(sorted(ctl.clicks), (-1, 1)):
        start = polar(ctl.ball, 52, 270 + sgn * 22)
        a_in = 90 - sgn * 30  # arc entry angle on the click's ring (upper inner side)
        wrap = arc(c, 22, a_in, a_in - sgn * 270, 60)
        stem = bezier(start, (start[0], start[1] - 8), (wrap[0][0] + sgn * 4, wrap[0][1] + 8), wrap[0], 16)
        end = wrap[-1]
        a_end = math.degrees(math.atan2(end[1] - c[1], end[0] - c[0]))
        curl_c = polar(c, 22 - 7, a_end)
        curl = spiral(curl_c, 7, 1.5, a_end, sgn * 300, 40)
        pts = np.concatenate([stem, wrap[1:], curl[1:]])
        out.append(tapered(pts, 1.8, 0.6))

    # left vine: from the front-left corner, past the stick, curling behind it
    sel = min(ctl.start_select)
    vine_l = np.concatenate([
        bezier((u0 + 6, v0 + 8), (u0 + 60, v0 + 6), (u0 + 10, v0 + 70), (u0 + 30, v0 + 112), 40),
        bezier((u0 + 30, v0 + 112), (u0 + 40, v0 + 150), (u0 + 85, v1 - 10), (sel[0] - 32, sel[1] + 18), 40)[1:],
    ])
    curl_c = (sel[0] - 36, sel[1] + 6)
    a0 = math.degrees(math.atan2(vine_l[-1][1] - curl_c[1], vine_l[-1][0] - curl_c[0]))
    r0 = float(np.hypot(*(vine_l[-1] - curl_c)))
    vine_l = np.concatenate([vine_l, spiral(curl_c, r0, 2.0, a0, -330, 50)[1:]])
    out.append(tapered(vine_l, 3.0, 0.6))
    for t, side in ((0.18, 1), (0.32, -1), (0.48, 1), (0.62, -1)):
        i = int(t * (len(vine_l) - 1))
        d = vine_l[i + 1] - vine_l[i]
        a = math.degrees(math.atan2(d[1], d[0]))
        out.append(leaf(vine_l[i], a + side * 50, 15, 6))

    # right vine: from the front-right corner, round the button cluster, curling behind it
    sta = max(ctl.start_select)
    vine_r = np.concatenate([
        bezier((u1 - 6, v0 + 8), (u1 - 60, v0 + 6), (u1 - 6, v0 + 70), (u1 - 24, v0 + 112), 40),
        bezier((u1 - 24, v0 + 112), (u1 - 34, v0 + 150), (u1 - 80, v1 - 8), (sta[0] + 46, v1 - 22), 40)[1:],
    ])
    curl_c = (sta[0] + 44, sta[1] + 2)
    a0 = math.degrees(math.atan2(vine_r[-1][1] - curl_c[1], vine_r[-1][0] - curl_c[0]))
    r0 = float(np.hypot(*(vine_r[-1] - curl_c)))
    vine_r = np.concatenate([vine_r, spiral(curl_c, r0, 2.0, a0, 330, 50)[1:]])
    out.append(tapered(vine_r, 3.0, 0.6))
    for t, side in ((0.18, -1), (0.32, 1), (0.48, -1), (0.62, 1)):
        i = int(t * (len(vine_r) - 1))
        d = vine_r[i + 1] - vine_r[i]
        a = math.degrees(math.atan2(d[1], d[0]))
        out.append(leaf(vine_r[i], a + side * 50, 15, 6))

    # stick: ring with four leaves on the diagonals, like a flower
    out.append(ring(ctl.stick, 26, 1.4))
    for a in (45, 135, 225, 315):
        out.append(leaf(polar(ctl.stick, 29, a), a, 14, 6.5))
    for c in ctl.start_select:
        out.append(ring(c, 17, 1.0))

    # front flourishes between the controls
    cl = min(ctl.clicks)
    cr = max(ctl.clicks)
    out.append(tapered(bezier((u0 + 40, v0 + 6), (u0 + 90, v0 + 22), (cl[0] - 70, v0 + 2), (cl[0] - 30, v0 + 10), 40),
                       0.6, 1.6))
    out.append(tapered(bezier((u1 - 40, v0 + 6), (u1 - 90, v0 + 22), (cr[0] + 70, v0 + 2), (cr[0] + 30, v0 + 10), 40),
                       0.6, 1.6))
    return out


def artwork(style: Style, ctl: Controls, ext: Extent) -> list[Path]:
    return {Style.TRON: tron, Style.NOUVEAU: nouveau}[style](ctl, ext)
