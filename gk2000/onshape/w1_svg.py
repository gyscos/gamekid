#!/usr/bin/env python3
"""1:1 laser file (SVG, mm) for W1, the screen carrier plate (its own plywood, ~5-6.4 mm: pass the measured --thickness-mm).

Values match the defaults of the "Screen stack" feature (`screen_stack.fs`: W1, P13, P14) and the W1 carrier arms
of the P4 speaker mounts (`speakers.fs`: carrierArm*, carrierBoltDv). Screen-face coordinates (u, v): u = X,
v up the face from its lower edge (see build-b-spec.md). Colours: red = inner cuts, green = outline (cut it
last), blue = score, black fill = engrave (labels).

- W1 is drawn **as seen from its front face** (the face against P13, towards the screen): u to the right, v up. Cut it
  front face up, so the scored countersink guides of the 4 P14 holes land on the front face.
- Cut lines are offset by kerf / 2 (outline grows, holes and cutouts shrink) so W1 comes out at its nominal size;
  scored lines stay nominal.

Usage: w1_svg.py W1.laser.svg [--kerf-mm 0.75] [--thickness-mm 5.1]
"""

from __future__ import annotations

import argparse
from collections.abc import Iterator
from dataclasses import dataclass

from shapely.geometry import Polygon, box
from svg_text import Anchor, engraved_text

UNIT_WIDTH_MM = 482.6

# Carrier arms of the P4L / P4R speaker mounts (bolts at the cone centre v 98.4 +- 28), mirrored about the unit centre.
CLEAT_U_MM = 106.5
"""Bolt centre u from the outer side faces."""
SCREW_V_MM = (70.4, 126.4)
SCREW_HOLE_MM = 3.4
"""W1 holes for the M3 x 10 button head bolts into the carrier arms' inserts."""

# W1 outline: ends flush with the carrier arms' outer faces (u), v w1V0..w1V1.
CLEAT_WIDTH_MM = 12.0
"""Carrier arm pad width (u)."""
W1_V0_MM = 15.0
W1_V1_MM = 172.0
CUT_RADIUS_MM = 5.0
W1_CORNER_R_MM = 6.0
"""Outer corners of the plate, including the two the I/O notch leaves (screen stack `W1_CORNER_R_MM`)."""
IO_NOTCH_U1_MM = 112.6
"""Lower-left corner notch (I/O keep-out: P3 jack / pot and the amp board hanging on the pot)."""
IO_NOTCH_V1_MM = 50.0
RIBBON_U_MM = 241.3
"""Panel ribbon centre: the panel's centre line (measured on the user's photo, 2026-12-01)."""
RIBBON_SLOT_W_MM = 45.0
RIBBON_SLOT_V_MM = (18.0, 32.0)

# P13 retainer frame bolts (oversize holes: P13 can shift to centre the panel) and P14 driver board mount bolts.
PANEL_U_MM = 241.3
PANEL_V_MM = 95.0
PANEL_W_MM = 235.0
POCKET_CLEARANCE_MM = 0.5
P13_WALL_MM = 8.0
P13_BOLT_DV_MM = 50.0
P13_BOLT_HOLE_MM = 3.4
LEAD_SLOT_DEPTH_MM = 3.0
"""P13's backlight lead slot depth into its right wall (screen stack `leadSlotDepth`)."""
LEAD_HOLE_V_MM = 57.0
LEAD_HOLE_MM = 9.0
"""W1 hole for the backlight lead's 2-pin plug (screen stack `leadHoleV`, `leadHoleD`)."""
P14_BOLTS_MM = ((298.5, 45.2), (298.5, 91.0), (197.2, 31.9), (188.3, 92.4))
"""P14 bolt centres (u, v) from the screen stack defaults: the 4 outermost standoffs (keypad pair, board's left pair)."""
M3_HOLE_MM = 3.4
M3_CSK_MM = 6.5
"""Countersink on W1's front face (M3 countersunk, flush under P13 / the panel): scored guide, cut by hand."""

MARGIN_MM = 5.0
PART_GAP_MM = 6.0
TEXT_MM = 4.0
LINE_MM = 0.1
CUT_INNER = "#ff0000"
"""Holes and inner cutouts."""
CUT_OUTLINE = "#00a000"
"""Part outlines: their own Glowforge step, set to run after the inner cuts (order within one colour is random)."""
SCORE = "#0000ff"


@dataclass(frozen=True)
class Circle:
    u_mm: float
    v_mm: float
    diameter_mm: float
    colour: str


@dataclass(frozen=True)
class Label:
    u_mm: float
    v_mm: float
    text: str


@dataclass(frozen=True)
class Part:
    """A flat part: outline polygons (holes as interiors), round holes, engraved labels, all in (u, v) mm."""

    shape: Polygon
    circles: tuple[Circle, ...]
    labels: tuple[Label, ...]


def mirrored_u(u_mm: float) -> float:
    return UNIT_WIDTH_MM - u_mm


def rounded_box(u0: float, v0: float, u1: float, v1: float, radius: float) -> Polygon:
    return box(u0 + radius, v0 + radius, u1 - radius, v1 - radius).buffer(radius, quad_segs=16)


def p4_bolts() -> Iterator[tuple[float, float]]:
    pocket_half = PANEL_W_MM / 2 + POCKET_CLEARANCE_MM / 2
    wall_mid = pocket_half + P13_WALL_MM / 2
    for du in (-wall_mid, wall_mid):
        for dv in (-P13_BOLT_DV_MM, P13_BOLT_DV_MM):
            yield (PANEL_U_MM + du, PANEL_V_MM + dv)


def w1(kerf_mm: float) -> Part:
    u0 = CLEAT_U_MM - CLEAT_WIDTH_MM / 2
    plate = rounded_box(u0, W1_V0_MM, mirrored_u(u0), W1_V1_MM, W1_CORNER_R_MM)
    pad = CUT_RADIUS_MM + 1
    io_notch = rounded_box(u0 - 2 * pad, W1_V0_MM - 2 * pad, IO_NOTCH_U1_MM, IO_NOTCH_V1_MM, CUT_RADIUS_MM)
    # Round the outer corners the notch leaves (an opening only rounds convex corners; done before the ribbon slot cut,
    # whose 3 mm strip to the bottom edge would not survive it).
    outline = plate.difference(io_notch).buffer(-W1_CORNER_R_MM, quad_segs=16).buffer(W1_CORNER_R_MM, quad_segs=16)
    slot_half = RIBBON_SLOT_W_MM / 2
    ribbon = rounded_box(RIBBON_U_MM - slot_half, RIBBON_SLOT_V_MM[0], RIBBON_U_MM + slot_half, RIBBON_SLOT_V_MM[1], CUT_RADIUS_MM)
    shape = outline.difference(ribbon).buffer(kerf_mm / 2, join_style=2)
    screws = [Circle(u, v, SCREW_HOLE_MM - kerf_mm, CUT_INNER) for u in (CLEAT_U_MM, mirrored_u(CLEAT_U_MM)) for v in SCREW_V_MM]
    p4 = [Circle(u, v, P13_BOLT_HOLE_MM - kerf_mm, CUT_INNER) for u, v in p4_bolts()]
    p5 = [Circle(u, v, d, colour) for u, v in P14_BOLTS_MM for d, colour in ((M3_HOLE_MM - kerf_mm, CUT_INNER), (M3_CSK_MM, SCORE))]
    lead_u = PANEL_U_MM + PANEL_W_MM / 2 + POCKET_CLEARANCE_MM / 2 + LEAD_SLOT_DEPTH_MM / 2 - 0.5
    lead = [Circle(lead_u, LEAD_HOLE_V_MM, LEAD_HOLE_MM - kerf_mm, CUT_INNER)]
    labels = (
        Label(PANEL_U_MM, 160.0, "W1 carrier plate - FRONT face (towards the screen)"),
        Label(PANEL_U_MM, 60.0, "scored circles: countersink M3 on this face"),
    )
    return Part(shape=shape, circles=tuple(screws + p4 + p5 + lead), labels=labels)


def svg(parts: list[Part], thickness_mm: float) -> str:
    """Stacks the parts top to bottom, PART_GAP_MM apart; v up on the page. thickness_mm is the sheet's, for
    previews (data-laser-thickness)."""
    width = max(p.shape.bounds[2] - p.shape.bounds[0] for p in parts) + 2 * MARGIN_MM
    items = []
    top = MARGIN_MM
    for part in parts:
        u0, v0, u1, v1 = part.shape.bounds

        def page(u: float, v: float, u0: float = u0, v1: float = v1, top: float = top) -> tuple[float, float]:
            return (MARGIN_MM + u - u0, top + v1 - v)

        polys = getattr(part.shape, "geoms", [part.shape])
        for poly in polys:
            for ring, colour in ((poly.exterior, CUT_OUTLINE), *((r, CUT_INNER) for r in poly.interiors)):
                pts = " ".join(f"{x:.3f},{y:.3f}" for x, y in (page(u, v) for u, v in ring.coords))
                items.append(f'<polygon points="{pts}" fill="none" stroke="{colour}" stroke-width="{LINE_MM}"/>')
        for c in part.circles:
            cx, cy = page(c.u_mm, c.v_mm)
            items.append(f'<circle cx="{cx:.3f}" cy="{cy:.3f}" r="{c.diameter_mm / 2:.3f}" fill="none" stroke="{c.colour}" stroke-width="{LINE_MM}"/>')
        for label in part.labels:
            x, y = page(label.u_mm, label.v_mm)
            items.append(engraved_text(label.text, x_mm=x, y_mm=y, size_mm=TEXT_MM, anchor=Anchor.MIDDLE))
        top += v1 - v0 + PART_GAP_MM
    height = top - PART_GAP_MM + MARGIN_MM
    body = "\n  ".join(items)
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width:.3f}mm" height="{height:.3f}mm" '
        f'viewBox="0 0 {width:.3f} {height:.3f}" data-laser-thickness="{thickness_mm:g}">\n  {body}\n</svg>\n'
    )


def describe(name: str, part: Part) -> str:
    u0, v0, u1, v1 = part.shape.bounds
    return f"{name}: u {u0:.2f}..{u1:.2f} v {v0:.2f}..{v1:.2f} ({u1 - u0:.1f} x {v1 - v0:.1f}), area {part.shape.area:.0f} mm2"


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("svg")
    ap.add_argument("--kerf-mm", type=float, default=0.75, help="cut lines offset by kerf / 2")
    ap.add_argument("--thickness-mm", type=float, default=5.1, help="measured W1 plywood, for previews (laser-view)")
    args = ap.parse_args()
    plate = w1(kerf_mm=args.kerf_mm)
    with open(args.svg, "w") as out:
        out.write(svg([plate], thickness_mm=args.thickness_mm))
    print(describe("W1", plate))
    for c in plate.circles:
        if c.colour == CUT_INNER:
            print(f"W1 hole {c.diameter_mm:.2f} drawn at ({c.u_mm:.2f}, {c.v_mm:.2f})")


if __name__ == "__main__":
    main()
