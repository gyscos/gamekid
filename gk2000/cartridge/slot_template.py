"""1:1 paper drilling templates for the cartridge slot in the GameKid 2000 top panel (U5).

The slot is two big holes joined by two straight cuts. It is centred across the panel, so each hole sits the same
distance from its own side edge: one template per hole, cut out along its reference lines and butted against the
panel's back edge and that side edge. Writes one US-letter page per hole (SVG) and a two-page PDF.

Run: python slot_template.py OUT_DIR   (needs rsvg-convert and pdfunite)
"""

from __future__ import annotations

import argparse
import subprocess
from dataclasses import dataclass
from enum import Enum
from pathlib import Path

INCH_MM = 25.4
PAGE_W_MM, PAGE_H_MM = 11 * INCH_MM, 8.5 * INCH_MM  # US letter, landscape
MARGIN_MM = 12.0  # keep everything inside the printer's unprintable border

PANEL_W_MM = 482.6  # top panel U5, side edge to side edge
BIT_MM = 1.5 * INCH_MM  # Forstner bit or hole saw
HOLE_SPACING_MM = 120.1  # between the hole centres: fits the P17 pocket with 3 mm of slack (slot_pocket.py checks it)
HOLE_FROM_BACK_MM = 41.7  # hole centres from the panel's back edge
HOLE_FROM_SIDE_MM = (PANEL_W_MM - HOLE_SPACING_MM) / 2

INK = "#000"
CUT = "#c00000"


class Side(Enum):
    LEFT = "left"
    RIGHT = "right"


@dataclass(frozen=True)
class Frame:
    """Page placement: the panel corner (back edge x side edge) and which way the panel extends from it."""

    corner_x: float
    corner_y: float
    inward: int  # +1: the panel extends to the right of the corner; -1: to the left

    def at(self, from_side: float, from_back: float) -> tuple[float, float]:
        return self.corner_x + self.inward * from_side, self.corner_y + from_back


def text(x: float, y: float, s: str, size: float = 3.5, anchor: str = "start", weight: str = "normal",
         colour: str = INK) -> str:
    return (f'<text x="{x:.2f}" y="{y:.2f}" font-family="DejaVu Sans, sans-serif" font-size="{size}" '
            f'font-weight="{weight}" text-anchor="{anchor}" fill="{colour}">{s}</text>')


def line(x0: float, y0: float, x1: float, y1: float, colour: str = INK, width: float = 0.3,
         dash: str | None = None) -> str:
    dash_attr = f' stroke-dasharray="{dash}"' if dash else ""
    return (f'<line x1="{x0:.2f}" y1="{y0:.2f}" x2="{x1:.2f}" y2="{y1:.2f}" stroke="{colour}" '
            f'stroke-width="{width}"{dash_attr}/>')


def page(side: Side) -> str:
    """One template page for the hole nearest the given side edge."""
    inward = 1 if side is Side.LEFT else -1
    corner_x = MARGIN_MM if side is Side.LEFT else PAGE_W_MM - MARGIN_MM
    frame = Frame(corner_x, MARGIN_MM + 8, inward)
    r = BIT_MM / 2
    cx, cy = frame.at(HOLE_FROM_SIDE_MM, HOLE_FROM_BACK_MM)
    out: list[str] = []

    # Reference edges: cut the paper along these, then butt them against the panel edges.
    back_end_x = frame.at(HOLE_FROM_SIDE_MM + r + 12, 0)[0]
    side_end_y = frame.at(0, HOLE_FROM_BACK_MM + r + 14)[1]
    out.append(line(frame.corner_x, frame.corner_y, back_end_x, frame.corner_y, CUT, 0.5, "3 1.5"))
    out.append(line(frame.corner_x, frame.corner_y, frame.corner_x, side_end_y, CUT, 0.5, "3 1.5"))
    out.append(text((frame.corner_x + back_end_x) / 2, frame.corner_y - 2,
                    "CUT HERE, then butt against the panel's BACK edge", 3.2, "middle", "bold", CUT))
    side_label_x = frame.corner_x + inward * 4
    out.append(f'<g transform="rotate({90 * inward} {side_label_x:.2f} {frame.corner_y + 30:.2f})">'
               + text(side_label_x, frame.corner_y + 30, f"CUT HERE: {side.value.upper()} side edge", 3.2,
                      "middle", "bold", CUT) + "</g>")

    # The hole, its centre and the two straight cuts toward the other hole.
    out.append(f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="{r:.2f}" fill="none" stroke="{INK}" stroke-width="0.4"/>')
    out.append(line(cx - 6, cy, cx + 6, cy, INK, 0.25))
    out.append(line(cx, cy - 6, cx, cy + 6, INK, 0.25))
    out.append(f'<circle cx="{cx:.2f}" cy="{cy:.2f}" r="0.6" fill="{INK}"/>')
    run_end = cx + inward * (HOLE_SPACING_MM / 2 + 10)
    for dy in (-r, r):
        out.append(line(cx, cy + dy, run_end, cy + dy, INK, 0.3, "4 2"))
    out.append(text(run_end, cy + 1.2, "to the other hole", 3, "end" if inward > 0 else "start"))

    # Dimensions.
    dim_y = cy + r + 8
    out.append(line(frame.corner_x, dim_y, cx, dim_y, INK, 0.2))
    out.append(text((frame.corner_x + cx) / 2, dim_y - 1.2, f"{HOLE_FROM_SIDE_MM:.1f} mm from the side edge", 3,
                    "middle"))
    dim_x = cx - inward * (r + 30)
    out.append(line(dim_x, frame.corner_y, dim_x, cy, INK, 0.2))
    out.append(f'<g transform="rotate(-90 {dim_x - 1.2:.2f} {(frame.corner_y + cy) / 2:.2f})">'
               + text(dim_x - 1.2, (frame.corner_y + cy) / 2, f"{HOLE_FROM_BACK_MM:.1f} mm", 3, "middle")
               + "</g>")
    out.append(text(cx, cy - r - 3, f"centre punch here: {BIT_MM / INCH_MM:.2f} in ({BIT_MM:.1f} mm) bit", 3.2,
                    "middle", "bold"))
    straight_from_back = (HOLE_FROM_BACK_MM - r, HOLE_FROM_BACK_MM + r)
    notes = [
        f"GameKid 2000 cartridge slot, {side.value} hole. Print at 100 % (actual size), then check the scale bar.",
        f"Hole centres {HOLE_SPACING_MM:.1f} mm apart: measure between the two punch marks before drilling.",
        f"Straight cuts tangent to both holes, {straight_from_back[0]:.1f} and {straight_from_back[1]:.1f} mm "
        "from the back edge.",
    ]
    for i, note in enumerate(notes):
        out.append(text(MARGIN_MM + 4, PAGE_H_MM - MARGIN_MM - 26 + i * 5.5, note, 3.2))

    # Scale check.
    bar_y = PAGE_H_MM - MARGIN_MM - 6
    bar_x = PAGE_W_MM - MARGIN_MM - 104
    out.append(line(bar_x, bar_y, bar_x + 100, bar_y, INK, 0.5))
    for k in range(11):
        out.append(line(bar_x + 10 * k, bar_y - (3 if k % 5 == 0 else 1.5), bar_x + 10 * k, bar_y, INK, 0.3))
    out.append(text(bar_x + 50, bar_y - 4, "scale check: 100 mm", 3, "middle"))

    body = "\n".join(out)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{PAGE_W_MM}mm" height="{PAGE_H_MM}mm" '
            f'viewBox="0 0 {PAGE_W_MM} {PAGE_H_MM}">\n<rect width="100%" height="100%" fill="#fff"/>\n{body}\n</svg>\n')


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("out_dir", type=Path)
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    pdfs = []
    for side in Side:
        svg = args.out_dir / f"slot_template_{side.value}.svg"
        svg.write_text(page(side))
        pdf = svg.with_suffix(".pdf")
        subprocess.run(["rsvg-convert", "-f", "pdf", "-o", str(pdf), str(svg)], check=True)
        pdfs.append(pdf)
    combined = args.out_dir / "slot_template.pdf"
    subprocess.run(["pdfunite", *map(str, pdfs), str(combined)], check=True)
    for pdf in pdfs:
        pdf.unlink()
    print(combined)


if __name__ == "__main__":
    main()
