#!/usr/bin/env python3
"""Writes P3's volume-scale outlines into io_plates.fs, between the GENERATED MARKS markers.

The ring segment comes from p3_marking_test.ring_outline (same scale as the printed test coupon); the "OFF" letters
are the outlines of the M+ Rounded 1c ExtraBold glyphs (Onshape has no rounded font), as polygons in mm, relative
to the knob centre for the ring and to the text centre for the letters. The headphone icon above the jack (headband arc
+ two ear cups, stroke HEADPHONE_STROKE_MM) is one outline relative to its bounding-box centre, placed so its top lines
up with the OFF label's top.

Usage: uv run --with build123d --with trimesh python p3_marks_fs.py [io_plates.fs]
"""

from __future__ import annotations

import argparse
import math
from pathlib import Path

from build123d import Align, BuildSketch, Text

import p3_marking_test as coupon

BEGIN = "// GENERATED MARKS BEGIN (p3_marks_fs.py)"
END = "// GENERATED MARKS END"
CHORD_MM = 0.12
"""Glyph curves are sampled at about this spacing."""
DIGITS = 3
HEADPHONE_STROKE_MM = 1.0
"""Headband stroke: two 0.45 lines with a 0.4 nozzle, crisp with a 0.25 nozzle."""
HEADPHONE_BAND_R_MM = 3.6
"""Headband centreline radius; it runs from -10 to 190 deg so its ends dip into the ear cups."""
HEADPHONE_CUP_MM = (2.2, 3.4, 0.7)
"""Ear cup width, height, corner radius."""


def text_loops(text: str, cap_mm: float) -> list[list[tuple[float, float]]]:
    """Closed outlines (outer and inner) of `text` centred on the origin, in mm."""
    with BuildSketch() as sk:
        Text(text, font_size=cap_mm / coupon.CAP_PER_FONT_SIZE, font_path=coupon.FONT_PATH,
             align=(Align.CENTER, Align.CENTER))
    loops = []
    for face in sk.sketch.faces():
        for wire in [face.outer_wire(), *face.inner_wires()]:
            points = []
            for edge in wire.order_edges():
                count = max(2, round(edge.length / CHORD_MM))
                points += [(p.X, p.Y) for p in (edge.position_at(i / count) for i in range(count))]
            loops.append(points)
    return loops


def headphone_outline() -> list[tuple[float, float]]:
    """Headphone icon outline (mm), centred on its bounding box."""
    from shapely.geometry import LineString, box
    from shapely.ops import unary_union
    r = HEADPHONE_BAND_R_MM
    arc = LineString([(r * math.cos(math.radians(a)), r * math.sin(math.radians(a))) for a in range(-10, 191, 2)])
    band = arc.buffer(HEADPHONE_STROKE_MM / 2, quad_segs=16)
    w, h, rc = HEADPHONE_CUP_MM
    ex, ey = r * math.cos(math.radians(-10)), r * math.sin(math.radians(-10))
    cups = [box(sx * ex - w / 2 + rc, ey - h + 0.4 + rc, sx * ex + w / 2 - rc, ey + 0.4 - rc).buffer(rc, quad_segs=8)
            for sx in (-1, 1)]
    icon = unary_union([band, *cups]).simplify(0.01)
    assert icon.geom_type == "Polygon" and not icon.interiors, "headphone icon must be one solid outline"
    x0, y0, x1, y1 = icon.bounds
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    return [(x - cx, y - cy) for x, y in list(icon.exterior.coords)[:-1]]


def fs_points(points: list[tuple[float, float]]) -> str:
    return "[" + ", ".join(f"[{round(x, DIGITS)}, {round(y, DIGITS)}]" for x, y in points) + "]"


def generated_block() -> str:
    ring = fs_points(coupon.ring_outline())
    letters = ",\n        ".join(fs_points(loop) for loop in text_loops("OFF", coupon.OFF_CAP_MM))
    off_x, off_y = coupon.polar(coupon.OFF_TEXT_RADIUS_MM, coupon.OFF_TEXT_DEG)
    icon = headphone_outline()
    icon_w = max(x for x, _ in icon) - min(x for x, _ in icon)
    icon_h = max(y for _, y in icon) - min(y for _, y in icon)
    off_top = off_y + max(y for loop in text_loops("OFF", coupon.OFF_CAP_MM) for _, y in loop)
    return "\n".join([
        BEGIN,
        "/** Volume scale ring segment (mm, from the knob centre): " f"off at {coupon.OFF_DEG} deg, {coupon.SPAN_DEG} deg"
        " clockwise to max, width growing, half-round ends. */",
        f"const SCALE_RING_MM = {ring};",
        f"/** Centre of the OFF label from the knob centre (mm). */",
        f"const SCALE_OFF_CENTRE_MM = [{round(off_x, DIGITS)}, {round(off_y, DIGITS)}];",
        f"/** OFF label outlines (mm, from its centre): M+ Rounded 1c ExtraBold, {coupon.OFF_CAP_MM} mm cap height. */",
        "const SCALE_OFF_LOOPS_MM = [",
        f"        {letters}",
        "    ];",
        "/** Headphone icon outline (mm, from its bounding-box centre), stroke " f"{HEADPHONE_STROKE_MM} mm. */",
        f"const HEADPHONE_ICON_MM = {fs_points(icon)};",
        f"/** Headphone icon bounding box (mm): width, height. */",
        f"const HEADPHONE_ICON_SIZE_MM = [{round(icon_w, DIGITS)}, {round(icon_h, DIGITS)}];",
        "/** Icon centre v from the knob centre (mm; placed at the jack u): its top lines up with the OFF label top. */",
        f"const HEADPHONE_ICON_V_MM = {round(off_top - icon_h / 2, DIGITS)};",
        END,
    ])


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("fs", type=Path, nargs="?", default=Path(__file__).with_name("io_plates.fs"))
    args = ap.parse_args()
    source = args.fs.read_text()
    start, end = source.index(BEGIN), source.index(END) + len(END)
    args.fs.write_text(source[:start] + generated_block() + source[end:])
    print(f"{args.fs}: marks block written")


if __name__ == "__main__":
    main()
