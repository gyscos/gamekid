#!/usr/bin/env python3
"""1:1 drilling template (SVG, mm) for the PinSim back panel: the 4 T-nut holes of the build B rigid joint.

Values match the docking feature defaults (`docking.fs`): bolt layout jointBolt*, T-nut hole and flange, PinSim
panel sizes. Colours: red = holes, green = outline (cut it last), blue = score, black fill = engrave (Glowforge treats each colour as a step).

Usage: pinsim_template.py OUT.laser.svg
"""

from __future__ import annotations

import math
import sys
from dataclasses import dataclass

from svg_text import Anchor, engraved_text

PANEL_WIDTH_MM = 482.6
PANEL_HEIGHT_MM = 98.3
"""PinSim back view outline (side panels included); bottom edge = the PinSim's bottom face (unit Z 0)."""
SIDE_PANEL_MM = 6.35
BOTTOM_PANEL_MM = 5.16
"""S1, cut from the unit's 1/4" ply (docking pinsimBottomT)."""
CABLE_HOLE_X_MM = 241.3
CABLE_HOLE_Z_MM = 20.6
CABLE_HOLE_DIAMETER_MM = 21.2
CABLE_HOLE_FLATS_MM = 20.2
"""The PinSim's own cable hole is a double-D: a 21.2 circle with flats 20.2 apart (left / right)."""

HIGH_X_MM = 100.0
HIGH_Z_MM = 69.25
LOW_X_MM = 26.3
LOW_Z_MM = 25.0
TNUT_HOLE_MM = 6.4
TNUT_FLANGE_MM = 19.0

MARGIN_MM = 5.0
PAGE_HEIGHT_MM = 170.0
SCALE_BAR_MM = 50.0
CROSS_HALF_MM = 12.0
TEXT_MM = 3.5
LINE_MM = 0.1

CUT_INNER = "#ff0000"
"""Holes and inner cutouts."""
CUT_OUTLINE = "#00a000"
"""Part outline: its own Glowforge step, set to run after the inner cuts (order within one colour is random)."""
SCORE = "#0000ff"
ENGRAVE = "#000000"


@dataclass(frozen=True)
class Hole:
    label: str
    x_mm: float
    z_mm: float


def holes() -> list[Hole]:
    return [
        Hole(label="high L", x_mm=HIGH_X_MM, z_mm=HIGH_Z_MM),
        Hole(label="high R", x_mm=PANEL_WIDTH_MM - HIGH_X_MM, z_mm=HIGH_Z_MM),
        Hole(label="low L", x_mm=LOW_X_MM, z_mm=LOW_Z_MM),
        Hole(label="low R", x_mm=PANEL_WIDTH_MM - LOW_X_MM, z_mm=LOW_Z_MM),
    ]


def sx(x_mm: float) -> float:
    return MARGIN_MM + x_mm


def sy(z_mm: float) -> float:
    return MARGIN_MM + PANEL_HEIGHT_MM - z_mm


def stroke(colour: str, dashed: bool = False) -> str:
    dash = ' stroke-dasharray="2 1.5"' if dashed else ""
    return f'fill="none" stroke="{colour}" stroke-width="{LINE_MM}"{dash}'


def text(x: float, y: float, content: str, size_mm: float = TEXT_MM, anchor: Anchor = Anchor.START) -> str:
    return engraved_text(content, x_mm=x, y_mm=y, size_mm=size_mm, anchor=anchor)


def double_d_path(cx: float, cy: float, diameter: float, flats: float) -> str:
    """Circle of `diameter` with two vertical flats `flats` apart, centred on (cx, cy) in page mm."""
    r = diameter / 2
    h = flats / 2
    dy = math.sqrt(r * r - h * h)
    return (
        f"M {cx + h:.3f} {cy - dy:.3f} L {cx + h:.3f} {cy + dy:.3f} "
        f"A {r} {r} 0 0 1 {cx - h:.3f} {cy + dy:.3f} L {cx - h:.3f} {cy - dy:.3f} "
        f"A {r} {r} 0 0 1 {cx + h:.3f} {cy - dy:.3f} Z"
    )


def panel_elements() -> list[str]:
    els = [
        f'<rect x="{sx(0)}" y="{sy(PANEL_HEIGHT_MM)}" width="{PANEL_WIDTH_MM}" height="{PANEL_HEIGHT_MM}" {stroke(CUT_OUTLINE)}/>',
        f'<path d="{double_d_path(sx(CABLE_HOLE_X_MM), sy(CABLE_HOLE_Z_MM), CABLE_HOLE_DIAMETER_MM, CABLE_HOLE_FLATS_MM)}" {stroke(CUT_INNER)}/>',
        # Inside reference lines: bottom panel top, side panel inner faces, centre line
        f'<line x1="{sx(SIDE_PANEL_MM)}" y1="{sy(BOTTOM_PANEL_MM)}" x2="{sx(PANEL_WIDTH_MM - SIDE_PANEL_MM)}" '
        f'y2="{sy(BOTTOM_PANEL_MM)}" {stroke(SCORE, dashed=True)}/>',
    ]
    for x in (SIDE_PANEL_MM, PANEL_WIDTH_MM - SIDE_PANEL_MM):
        els.append(f'<line x1="{sx(x)}" y1="{sy(0)}" x2="{sx(x)}" y2="{sy(PANEL_HEIGHT_MM)}" {stroke(SCORE, dashed=True)}/>')
    els.append(
        f'<line x1="{sx(PANEL_WIDTH_MM / 2)}" y1="{sy(PANEL_HEIGHT_MM) + 2}" x2="{sx(PANEL_WIDTH_MM / 2)}" '
        f'y2="{sy(CABLE_HOLE_Z_MM) - 14}" {stroke(SCORE, dashed=True)}/>'
    )
    els.append(text(sx(CABLE_HOLE_X_MM), sy(CABLE_HOLE_Z_MM) - 12, "PinSim cable hole: align", anchor=Anchor.MIDDLE))
    return els


def hole_elements(hole: Hole) -> list[str]:
    cx, cy = sx(hole.x_mm), sy(hole.z_mm)
    is_left = hole.x_mm < PANEL_WIDTH_MM / 2
    label_x = cx + (TNUT_FLANGE_MM / 2 + 2) * (1 if is_left else -1)
    anchor = Anchor.START if is_left else Anchor.END
    return [
        f'<circle cx="{cx:.3f}" cy="{cy:.3f}" r="{TNUT_HOLE_MM / 2}" {stroke(CUT_INNER)}/>',
        f'<circle cx="{cx:.3f}" cy="{cy:.3f}" r="{TNUT_FLANGE_MM / 2}" {stroke(SCORE, dashed=True)}/>',
        f'<line x1="{cx - CROSS_HALF_MM:.3f}" y1="{cy:.3f}" x2="{cx + CROSS_HALF_MM:.3f}" y2="{cy:.3f}" {stroke(SCORE)}/>',
        f'<line x1="{cx:.3f}" y1="{cy - CROSS_HALF_MM:.3f}" x2="{cx:.3f}" y2="{cy + CROSS_HALF_MM:.3f}" {stroke(SCORE)}/>',
        text(label_x, cy - 1, f"{TNUT_HOLE_MM} drill", anchor=anchor),
        text(label_x, cy + TEXT_MM + 0.5, f"{min(hole.x_mm, PANEL_WIDTH_MM - hole.x_mm):g} from side, {hole.z_mm:g} up", size_mm=2.8, anchor=anchor),
    ]


def scale_bar(x0: float, y0: float) -> list[str]:
    els = [f'<rect x="{x0}" y="{y0}" width="{SCALE_BAR_MM}" height="2" fill="{ENGRAVE}"/>']
    for i in range(int(SCALE_BAR_MM / 10) + 1):
        x = x0 + 10 * i
        els.append(f'<line x1="{x}" y1="{y0 - 3}" x2="{x}" y2="{y0 + 2}" {stroke(SCORE)}/>')
    els.append(text(x0 + SCALE_BAR_MM + 3, y0 + 2, "50 mm: check this before drilling"))
    return els


NOTES = [
    "GameKid 2000: PinSim back panel drilling template, 1:1, mm. Seen from behind; the layout is symmetric.",
    "Align: bottom edge = the PinSim's bottom face (the surface it stands on, as the unit's U6 underside);"
    " side edges = its outer side faces; the cut double-D must sit over the PinSim's cable hole.",
    f"Drill 4 x {TNUT_HOLE_MM} (1/4 in) for the #8-32 four-prong T-nut barrels: check the T-nut package for the barrel size.",
    "Already drilled the old 4.5 hook holes at 69.25 up? Open them to 6.4. Old holes at 87.25 are not used.",
    "T-nuts go in from inside, flange on the inside face: pull them in with a #8-32 screw and washers from outside"
    " (no hammering), so only finger access inside is needed.",
    f"Dashed circles: T-nut flange {TNUT_FLANGE_MM:g} (inside). Dashed lines: PinSim bottom panel top ({BOTTOM_PANEL_MM:g})"
    f" and side panel inner faces ({SIDE_PANEL_MM:g}): the flanges stay clear of them.",
    "Most accurate alternative: dock the boxes, drill 4.5 through U3's 4.6 holes into the PinSim back, then open to 6.4.",
    "Red = holes, green = outline (cut it last), blue = score, black = engrave.",
]


def template_svg() -> str:
    width = PANEL_WIDTH_MM + 2 * MARGIN_MM
    els = panel_elements()
    for hole in holes():
        els.extend(hole_elements(hole))
    y = sy(0) + 9
    for line in NOTES:
        els.append(text(MARGIN_MM, y, line, size_mm=3.2))
        y += 5.2
    els.extend(scale_bar(x0=MARGIN_MM, y0=y + 4))
    body = "\n  ".join(els)
    return (
        '<?xml version="1.0" encoding="UTF-8"?>\n'
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{PAGE_HEIGHT_MM}mm" '
        f'viewBox="0 0 {width} {PAGE_HEIGHT_MM}">\n  {body}\n</svg>\n'
    )


def main() -> None:
    with open(sys.argv[1], "w") as f:
        f.write(template_svg())


if __name__ == "__main__":
    main()
