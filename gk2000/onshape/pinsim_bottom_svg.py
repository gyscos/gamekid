#!/usr/bin/env python3
"""1:1 laser file (SVG, mm) for S1, the PinSim bottom panel, with the P2 notches and screw holes.

Values match the defaults of the "PinSim bottom" feature (`pinsim_bottom.fs`). Drawn **as seen from below**
(X mirrored, back edge at the top), so cut the sheet with the panel's underside facing up: the engraved
labels then land on the underside. Colours: red = holes, green = outline (cut it last), black fill = engrave.

All screw holes are plain 3.4 (no countersinks): the 2 front ones take an M3 x 12 button head through a screw-on
rubber foot, the 2 back ones (and the optional clips) an M3 x 10 button head.

Usage: pinsim_bottom_svg.py OUT.laser.svg
"""

from __future__ import annotations

import sys
from collections.abc import Iterator
from dataclasses import dataclass

from shapely.geometry import Polygon, box
from shapely.ops import unary_union
from svg_text import Anchor, engraved_text

UNIT_WIDTH_MM = 482.6
PINSIM_FRONT_Y_MM = -157.2
PINSIM_WALL_MM = 6.35
"""Front and side walls (1/4" ply)."""
PINSIM_BACK_INNER_Y_MM = -8.0
"""Back panel inner face (gap 2 + back panel 6, as in the docking feature)."""
PANEL_CLEARANCE_MM = 0.5
NOTCH_CLEARANCE_MM = 0.3
COLLAR_WALL_MM = 3.0
COLLAR_LENGTH_MM = 30.0
CORNER_RELIEF_MM = 7.5
CORNER_INSERT_MM = 12.1
"""Corner screw centre from both inner wall faces, on the diagonal (feature parameter cornerInsertOffset)."""
HAS_EDGE_CLIPS = False
"""Mid-span edge clips on the front / back walls (feature parameter edgeClips; off by default)."""
CLIP_LENGTH_MM = 24.0
CLIP_DEPTH_MM = 16.0
FRONT_CLIP_X_MM = 241.3
BACK_CLIP_X_MM = 180.0
SCREW_HOLE_MM = 3.4

MARGIN_MM = 5.0
TEXT_MM = 4.0
SHEET_MM = 5.1
"""Measured 0.203 in ply, for previews (data-laser-thickness)."""
LINE_MM = 0.1
CUT_INNER = "#ff0000"
"""Holes and inner cutouts."""
CUT_OUTLINE = "#00a000"
"""Part outlines: their own Glowforge step, set to run after the inner cuts (order within one colour is random)."""

INNER_X0_MM = PINSIM_WALL_MM
INNER_X1_MM = UNIT_WIDTH_MM - PINSIM_WALL_MM
INNER_Y0_MM = PINSIM_FRONT_Y_MM + PINSIM_WALL_MM
INNER_Y1_MM = PINSIM_BACK_INNER_Y_MM


@dataclass(frozen=True)
class Frame:
    """A wall-mounted piece: origin on the walls' inner faces, unit directions (su, sv) into the box."""

    x_mm: float
    y_mm: float
    su: int
    sv: int

    def point(self, u_mm: float, v_mm: float) -> tuple[float, float]:
        return (self.x_mm + self.su * u_mm, self.y_mm + self.sv * v_mm)

    def rect(self, u0_mm: float, u1_mm: float, v0_mm: float, v1_mm: float) -> Polygon:
        (xa, ya), (xb, yb) = self.point(u0_mm, v0_mm), self.point(u1_mm, v1_mm)
        return box(min(xa, xb), min(ya, yb), max(xa, xb), max(ya, yb))


CORNERS = (
    Frame(x_mm=INNER_X0_MM, y_mm=INNER_Y0_MM, su=1, sv=1),
    Frame(x_mm=INNER_X1_MM, y_mm=INNER_Y0_MM, su=-1, sv=1),
    Frame(x_mm=INNER_X0_MM, y_mm=INNER_Y1_MM, su=1, sv=-1),
    Frame(x_mm=INNER_X1_MM, y_mm=INNER_Y1_MM, su=-1, sv=-1),
)
CLIPS = (
    (
        Frame(x_mm=FRONT_CLIP_X_MM, y_mm=INNER_Y0_MM, su=1, sv=1),
        Frame(x_mm=BACK_CLIP_X_MM, y_mm=INNER_Y1_MM, su=1, sv=-1),
    )
    if HAS_EDGE_CLIPS
    else ()
)


def outline() -> Polygon:
    k, n = PANEL_CLEARANCE_MM, NOTCH_CLEARANCE_MM
    plate = box(INNER_X0_MM + k, INNER_Y0_MM + k, INNER_X1_MM - k, INNER_Y1_MM - k)
    notches = [
        notch
        for f in CORNERS
        for notch in (
            f.rect(-1, COLLAR_LENGTH_MM + n, -1, COLLAR_WALL_MM + n),
            f.rect(-1, COLLAR_WALL_MM + n, -1, COLLAR_LENGTH_MM + n),
            f.rect(-1, CORNER_RELIEF_MM + n, -1, CORNER_RELIEF_MM + n),
        )
    ]
    notches += [f.rect(-CLIP_LENGTH_MM / 2 - n, CLIP_LENGTH_MM / 2 + n, -1, COLLAR_WALL_MM + n) for f in CLIPS]
    return plate.difference(unary_union(notches))


def screw_points() -> Iterator[tuple[float, float]]:
    clip_insert = (COLLAR_WALL_MM + CLIP_DEPTH_MM) / 2
    yield from (f.point(CORNER_INSERT_MM, CORNER_INSERT_MM) for f in CORNERS)
    yield from (f.point(0, clip_insert) for f in CLIPS)


def to_page(x_mm: float, y_mm: float, bounds: tuple[float, float, float, float]) -> tuple[float, float]:
    """Unit (X, Y) -> page coordinates as seen from below: X mirrored, back (+Y) at the top."""
    _, _, x1, y1 = bounds
    return (MARGIN_MM + x1 - x_mm, MARGIN_MM + y1 - y_mm)


def svg(shape: Polygon) -> str:
    bounds = shape.bounds
    width = bounds[2] - bounds[0] + 2 * MARGIN_MM
    height = bounds[3] - bounds[1] + 2 * MARGIN_MM
    pts = " ".join(f"{px:.3f},{py:.3f}" for px, py in (to_page(x, y, bounds) for x, y in shape.exterior.coords))
    items = [f'<polygon points="{pts}" fill="none" stroke="{CUT_OUTLINE}" stroke-width="{LINE_MM}"/>']
    for x, y in screw_points():
        cx, cy = to_page(x, y, bounds)
        items.append(f'<circle cx="{cx:.3f}" cy="{cy:.3f}" r="{SCREW_HOLE_MM / 2}" fill="none" stroke="{CUT_INNER}" stroke-width="{LINE_MM}"/>')
    mid_x, _ = to_page(UNIT_WIDTH_MM / 2, 0, bounds)
    for y, label in ((MARGIN_MM + 25, "BACK (cable hole side) - UNDERSIDE"), (height - MARGIN_MM - 20, "FRONT (feet) - S1 PinSim bottom, seen from below")):
        items.append(engraved_text(label, x_mm=mid_x, y_mm=y, size_mm=TEXT_MM, anchor=Anchor.MIDDLE))
    body = "\n  ".join(items)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width:.3f}mm" height="{height:.3f}mm" '
        f'viewBox="0 0 {width:.3f} {height:.3f}" data-laser-thickness="{SHEET_MM:g}">\n  {body}\n</svg>\n'
    )


def main() -> None:
    shape = outline()
    with open(sys.argv[1], "w") as out:
        out.write(svg(shape))
    print(f"{sys.argv[1]}: panel {shape.bounds[2] - shape.bounds[0]:.2f} x {shape.bounds[3] - shape.bounds[1]:.2f}, area {shape.area:.1f} mm2")
    for x, y in screw_points():
        print(f"screw ({x:.2f}, {y:.2f})")


if __name__ == "__main__":
    main()
