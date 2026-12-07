#!/usr/bin/env python3
"""Test coupon for the P3 volume scale: recessed markings revealed by a filament change before the top layers.

Printed face up. The body is printed in the marking colour; the filament is changed to the face colour for the
last MARK_DEPTH_MM, so only the recess floors show the marking colour.

Two knob stations, each with a 7.2 pot hole (mount the real pot + P12 knob through it, nut on the face) and "OFF"
at the off click:
- left: 7 dots growing from 1.5 to 3.3 mm;
- right: a ring segment growing from 1.0 to 3.6 mm wide, with rounded ends.
A strip below compares "OFF" sizes (cap height 2.5 / 3 / 4 mm) with an open ring and a "0"; the stations use 4 mm
(chosen for P3).

The scale spans the pot's 315 deg, clockwise from off at ~1 o'clock round to max at ~11:30 (45 deg gap at the top,
slightly right of 12): the layout chosen for P3, knob at the left end. The pot is fitted at its off click, then the
knob is pressed on pointing at OFF.

Usage: uv run --with build123d --with trimesh --with scipy python p3_marking_test.py OUT_DIR
"""

from __future__ import annotations

import argparse
import math
from dataclasses import dataclass
from pathlib import Path

import trimesh
from build123d import (
    Align,
    Axis,
    BuildPart,
    BuildSketch,
    Circle,
    Cylinder,
    Locations,
    Mode,
    Plane,
    Polygon,
    Pos,
    RectangleRounded,
    Text,
    chamfer,
    export_step,
    export_stl,
    extrude,
)

LAYER_MM = 0.2
PLATE_W_MM = 84.0
PLATE_H_MM = 56.0
PLATE_CORNER_MM = 6.0
PLATE_T_MM = 2.0
"""P3's web thickness at the pot: the pot's 5 mm thread takes the nut on the face."""
BED_CHAMFER_MM = 0.4
MARK_DEPTH_MM = 0.6
"""3 layers of face colour over the marking colour."""
POT_HOLE_MM = 7.2
OFF_DEG = 60.0
"""Off click position, CCW from 3 o'clock (~1 o'clock)."""
SPAN_DEG = 315.0
"""Clockwise travel from off to max."""
LEAD_DEG = 22.5
"""Scale starts this far clockwise past OFF."""
DOT_COUNT = 7
DOT_RADIUS_MM = 12.6
DOT_MIN_MM = 1.5
DOT_MAX_MM = 3.3
RING_INNER_MM = 10.6
RING_MIN_MM = 1.0
RING_MAX_MM = 3.6
OFF_TEXT_RADIUS_MM = 15.0
OFF_TEXT_DEG = 55.0
OFF_CAP_MM = 4.0
STATION_X_MM = 20.0
STATION_Y_MM = 6.0
STRIP_Y_MM = -21.0
FONT_PATH = "/usr/share/fonts/rounded-mplus-1c/MPLUSRounded1c-ExtraBold.ttf"
CAP_PER_FONT_SIZE = 0.75
"""Cap height / font size for M+ Rounded 1c ExtraBold ("OFF" at size 10 is 7.5 tall)."""
STL_WELD_DIGITS = 4


@dataclass(frozen=True)
class Label:
    text: str
    x_mm: float
    y_mm: float
    cap_mm: float


def polar(radius_mm: float, deg: float) -> tuple[float, float]:
    return radius_mm * math.cos(math.radians(deg)), radius_mm * math.sin(math.radians(deg))


def scale_angles() -> list[float]:
    """Dot angles from the first step after OFF to max (clockwise = decreasing angle)."""
    step = SPAN_DEG / DOT_COUNT
    return [OFF_DEG - step * (i + 1) for i in range(DOT_COUNT)]


def ring_outline() -> list[tuple[float, float]]:
    """Ring segment from OFF + LEAD_DEG to max, width growing linearly, with half-round ends (radius = half the
    local width, centred on the band's mid-line)."""
    start, end = OFF_DEG - LEAD_DEG, OFF_DEG - SPAN_DEG
    count = 90
    inner, outer = [], []
    for i in range(count + 1):
        t = i / count
        deg = start + (end - start) * t
        inner.append(polar(RING_INNER_MM, deg))
        outer.append(polar(RING_INNER_MM + RING_MIN_MM + (RING_MAX_MM - RING_MIN_MM) * t, deg))
    return inner + end_cap(end, RING_MAX_MM, bulge_sign=1) + outer[::-1] + end_cap(start, RING_MIN_MM, bulge_sign=-1)


def end_cap(deg: float, width_mm: float, bulge_sign: int) -> list[tuple[float, float]]:
    """Half circle across the band at `deg`, bulging along the travel (clockwise) for +1, against it for -1. Runs
    inner -> outer for +1 and outer -> inner for -1, so it joins the outline in order; endpoints excluded."""
    a = math.radians(deg)
    radial = (math.cos(a), math.sin(a))
    travel = (math.sin(a), -math.cos(a))
    half = width_mm / 2
    centre = polar(RING_INNER_MM + half, deg)
    points = []
    for i in range(1, 24):
        psi = math.pi * i / 24
        r_part = -math.cos(psi) * bulge_sign
        t_part = math.sin(psi) * bulge_sign
        points.append((centre[0] + half * (r_part * radial[0] + t_part * travel[0]),
                       centre[1] + half * (r_part * radial[1] + t_part * travel[1])))
    return points


def off_label(cx: float, cy: float) -> Label:
    x, y = polar(OFF_TEXT_RADIUS_MM, OFF_TEXT_DEG)
    return Label("OFF", cx + x, cy + y, OFF_CAP_MM)


def coupon():
    top = PLATE_T_MM
    left, right = (-STATION_X_MM, STATION_Y_MM), (STATION_X_MM, STATION_Y_MM)
    labels = [off_label(*left), off_label(*right)]
    strip = [("OFF", 2.5), ("OFF", 3.0), ("OFF", 4.0), ("0", 3.5)]
    xs = [-30.0, -15.0, 2.0, 30.0]
    labels += [Label(text, x, STRIP_Y_MM, cap) for (text, cap), x in zip(strip, xs)]
    with BuildPart() as part:
        with BuildSketch():
            RectangleRounded(PLATE_W_MM, PLATE_H_MM, PLATE_CORNER_MM)
        extrude(amount=top)
        chamfer(part.edges().group_by(Axis.Z)[0], length=BED_CHAMFER_MM)
        for cx, cy in (left, right):
            with Locations(Pos(cx, cy, top / 2)):
                Cylinder(POT_HOLE_MM / 2, top, mode=Mode.SUBTRACT)
        with BuildSketch(Plane.XY.offset(top - MARK_DEPTH_MM)) as marks:
            for deg, i in zip(scale_angles(), range(DOT_COUNT)):
                d = DOT_MIN_MM + (DOT_MAX_MM - DOT_MIN_MM) * i / (DOT_COUNT - 1)
                x, y = polar(DOT_RADIUS_MM, deg)
                with Locations((left[0] + x, left[1] + y)):
                    Circle(d / 2)
            with Locations(right):
                Polygon(*ring_outline(), align=None)
            # open ring in the strip (off-marker option)
            with Locations((16.0, STRIP_Y_MM)):
                Circle(1.9)
                Circle(1.1, mode=Mode.SUBTRACT)
            for label in labels:
                with Locations((label.x_mm, label.y_mm)):
                    Text(label.text, font_size=label.cap_mm / CAP_PER_FONT_SIZE, font_path=FONT_PATH,
                         align=(Align.CENTER, Align.CENTER))
        extrude(marks.sketch, amount=MARK_DEPTH_MM + 0.01, mode=Mode.SUBTRACT)
    return part.part


def write_stl(shape, path: Path) -> None:
    export_stl(shape, str(path))
    mesh = trimesh.load(str(path), process=False)
    mesh.merge_vertices(digits_vertex=STL_WELD_DIGITS)
    mesh.update_faces(mesh.nondegenerate_faces())
    mesh.remove_unreferenced_vertices()
    if not mesh.is_watertight:
        raise RuntimeError(f"{path.name}: mesh still open after welding")
    mesh.export(str(path))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path)
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    body = coupon()
    change_z = PLATE_T_MM - MARK_DEPTH_MM
    print(f"coupon {PLATE_W_MM} x {PLATE_H_MM} x {PLATE_T_MM}; filament change at Z {change_z:.1f} "
          f"(layer {round(change_z / LAYER_MM) + 1})")
    write_stl(body, args.out_dir / "P3_marking_test.stl")
    export_step(body, str(args.out_dir / "P3_marking_test.step"))


if __name__ == "__main__":
    main()
