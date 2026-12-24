"""Vinyl labels for the PinSim's button caps, as an SVG for a Cricut (Design Space).

The PinSim's buttons are 30 mm arcade buttons (29.5 mm holes in its laser files), whose caps are
about 24 mm across: every label stays within LABEL_MAX_MM so it sits on the cap's flat centre.
Letters use the cartridges' rounded font (cartridge.py); the icons are drawn here with strokes of
at least MIN_STROKE_MM, so that the vinyl weeds cleanly.

Three files:
    button_labels.cricut.svg    only the labels, filled black, sized in mm: import it into Design
                                Space as is (adhesive vinyl: not mirrored)
    button_labels.packed.svg    the same labels packed tightly, for a scrap of vinyl
    button_labels.preview.svg   the labels on outlines of the caps, with the button names

Run from this directory:
    uv run -q --with shapely --with fonttools python button_labels.py OUT_DIR
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

from shapely.affinity import scale, translate
from shapely.geometry import LineString, MultiPolygon, Polygon, box
from shapely.geometry.base import BaseGeometry
from shapely.ops import unary_union

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "cartridge"))
from cartridge import text_shape  # noqa: E402

CAP_MM = 24.0  # cap diameter of a 30 mm arcade button
LABEL_MAX_MM = 16.0  # largest label dimension
LETTER_H_MM = 11.0  # cap height of single letters
PAIR_H_MM = 9.0  # cap height of two-character labels ("L2")
ICON_MM = 12.0
MIN_STROKE_MM = 1.8
CELL_MM = 32.0
MARGIN_MM = 6.0
PACK_GAP_MM = 3.0  # between packed labels, so that each weeds and peels on its own
CAPTION_MM = 3.0  # preview only


@dataclass(frozen=True)
class Label:
    button: str  # caption on the preview
    shape: BaseGeometry  # centred on the origin, y up, mm


def text_label(text: str, height_mm: float) -> BaseGeometry:
    """text with its ink scaled to height_mm, centred on the origin."""
    glyphs = text_shape(text, cx=0, baseline_y=0, size_mm=10)
    x0, y0, x1, y1 = glyphs.bounds
    factor = height_mm / (y1 - y0)
    return centred(scale(glyphs, factor, factor, origin=(0, 0)))


def centred(shape: BaseGeometry) -> BaseGeometry:
    x0, y0, x1, y1 = shape.bounds
    return translate(shape, -(x0 + x1) / 2, -(y0 + y1) / 2)


def rounded(shape: BaseGeometry, radius_mm: float) -> BaseGeometry:
    return shape.buffer(-radius_mm, join_style="round").buffer(radius_mm, join_style="round")


def play_icon() -> BaseGeometry:
    """Start: a play triangle pointing right."""
    h = ICON_MM
    triangle = Polygon([(-h * 0.42, -h / 2), (-h * 0.42, h / 2), (h * 0.5, 0)])
    return centred(rounded(triangle, 0.8))


def outline_rect(x0: float, y0: float, x1: float, y1: float, stroke_mm: float) -> BaseGeometry:
    outer = rounded(box(x0, y0, x1, y1), 1.2)
    return outer.difference(outer.buffer(-stroke_mm, join_style="round"))


def view_icon() -> BaseGeometry:
    """Select: the Xbox "View" sign, two overlapping rectangles (the front one hides the back one)."""
    w, h, offset = ICON_MM * 0.62, ICON_MM * 0.5, ICON_MM * 0.3
    back = (-w / 2 - offset / 2, -h / 2 + offset / 2, w / 2 - offset / 2, h / 2 + offset / 2)
    front = (-w / 2 + offset / 2, -h / 2 - offset / 2, w / 2 + offset / 2, h / 2 - offset / 2)
    front_area = rounded(box(*front), 1.2)
    gap = front_area.buffer(MIN_STROKE_MM * 0.6)
    return centred(unary_union([outline_rect(*back, MIN_STROKE_MM).difference(gap),
                                outline_rect(*front, MIN_STROKE_MM)]))


def tray_arrow(is_up: bool) -> BaseGeometry:
    """An open tray with an arrow going down into it (save) or up out of it (load)."""
    s = ICON_MM
    tray = LineString([(-s / 2, 0), (-s / 2, -s / 2), (s / 2, -s / 2), (s / 2, 0)])
    tray_shape = tray.buffer(MIN_STROKE_MM / 2, cap_style="round", join_style="round")
    head_w, head_h = s * 0.54, s * 0.3
    if is_up:  # tip above the tray
        tip_y = s / 2
        head = Polygon([(-head_w / 2, tip_y - head_h), (head_w / 2, tip_y - head_h), (0, tip_y)])
        shaft = box(-MIN_STROKE_MM / 2, -s * 0.3, MIN_STROKE_MM / 2, tip_y - head_h + 0.1)
    else:  # tip inside the tray
        tip_y = -s * 0.3
        head = Polygon([(-head_w / 2, tip_y + head_h), (head_w / 2, tip_y + head_h), (0, tip_y)])
        shaft = box(-MIN_STROKE_MM / 2, tip_y + head_h - 0.1, MIN_STROKE_MM / 2, s / 2)
    return centred(unary_union([tray_shape, rounded(head, 0.4), shaft]))


def labels() -> list[list[Label]]:
    """Rows of labels, as laid out on the sheet."""
    return [
        [Label(f"{letter}", text_label(letter, LETTER_H_MM)) for letter in "ABXY"],
        [Label("column 3, top", text_label("L", LETTER_H_MM)), Label("column 3, bottom", text_label("R", LETTER_H_MM)),
         Label("left flipper", text_label("L2", PAIR_H_MM)), Label("right flipper", text_label("R2", PAIR_H_MM))],
        [Label("Start", play_icon()), Label("Select", view_icon()),
         Label("col. 3 top: save (alt.)", tray_arrow(is_up=False)),
         Label("col. 3 bottom: load (alt.)", tray_arrow(is_up=True))],
    ]


def svg_path(shape: BaseGeometry, height_mm: float) -> str:
    """SVG path data (y down, sheet height height_mm) of a polygon or multipolygon, holes included."""
    polygons = shape.geoms if isinstance(shape, MultiPolygon) else [shape]
    parts = []
    for polygon in polygons:
        for ring in [polygon.exterior, *polygon.interiors]:
            points = " ".join(f"{x:.3f},{height_mm - y:.3f}" for x, y in ring.coords[:-1])
            parts.append(f"M{points}Z")
    return " ".join(parts)


def sheet(rows: list[list[Label]], is_preview: bool) -> str:
    width = MARGIN_MM * 2 + CELL_MM * max(len(row) for row in rows)
    height = MARGIN_MM * 2 + CELL_MM * len(rows)
    body = []
    for r, row in enumerate(rows):
        for c, label in enumerate(row):
            cx = MARGIN_MM + CELL_MM * (c + 0.5)
            cy = height - (MARGIN_MM + CELL_MM * (r + 0.5))  # y up
            x0, y0, x1, y1 = label.shape.bounds
            if max(x1 - x0, y1 - y0) > LABEL_MAX_MM:
                raise ValueError(f"{label.button}: {x1 - x0:.1f} x {y1 - y0:.1f} mm is larger than the cap allows")
            path = svg_path(translate(label.shape, cx, cy), height)
            if is_preview:
                body.append(f'<circle cx="{cx:.2f}" cy="{height - cy:.2f}" r="{CAP_MM / 2}" fill="#e8e8e8" '
                            f'stroke="#999" stroke-width="0.3"/>')
                body.append(f'<text x="{cx:.2f}" y="{height - cy + CAP_MM / 2 + CAPTION_MM + 0.5:.2f}" '
                            f'font-size="{CAPTION_MM}" font-family="sans-serif" text-anchor="middle" '
                            f'fill="#555">{label.button}</text>')
            body.append(f'<path d="{path}" fill="#000" fill-rule="evenodd"><title>{label.button}</title></path>')
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{height}mm" '
            f'viewBox="0 0 {width} {height}">\n' + "\n".join(body) + "\n</svg>\n")


@dataclass(frozen=True)
class Placement:
    label: Label
    x_mm: float  # bounding box's lower left corner on the sheet, y up
    y_mm: float


@dataclass(frozen=True)
class Packing:
    placements: list[Placement]
    width_mm: float  # of the labels' ink together
    height_mm: float


def row_pack(labels: list[Label], row_count: int) -> Packing:
    """labels in row_count rows of about equal width (widest label first into the narrowest row),
    each row as tall as its tallest label, PACK_GAP_MM apart; each row keeps the labels' order."""
    rows: list[list[Label]] = [[] for _ in range(row_count)]
    for label in sorted(labels, key=lambda label: -width_of(label.shape)):
        min(rows, key=row_width).append(label)
    rows = [sorted(row, key=labels.index) for row in rows if row]
    placements = []
    y_top = 0.0  # rows go down from y 0, shifted up at the end
    for row in rows:
        row_h = max(height(label.shape) for label in row)
        x = 0.0
        for label in row:  # centred in the row's height
            placements.append(Placement(label, x, y_top - row_h / 2 - height(label.shape) / 2))
            x += width_of(label.shape) + PACK_GAP_MM
        y_top -= row_h + PACK_GAP_MM
    total_h = -(y_top + PACK_GAP_MM)
    shifted = [Placement(p.label, p.x_mm, p.y_mm + total_h) for p in placements]
    return Packing(shifted, max(row_width(row) for row in rows), total_h)


def row_width(row: list[Label]) -> float:
    return sum(width_of(label.shape) for label in row) + PACK_GAP_MM * max(len(row) - 1, 0)


def width_of(shape: BaseGeometry) -> float:
    x0, _, x1, _ = shape.bounds
    return x1 - x0


def height(shape: BaseGeometry) -> float:
    _, y0, _, y1 = shape.bounds
    return y1 - y0


def packings(labels: list[Label]) -> Iterator[Packing]:
    """One packing per row count."""
    for row_count in range(1, len(labels) + 1):
        yield row_pack(labels, row_count)


def packed_sheet(labels: list[Label]) -> str:
    """The labels packed in rows, the row count giving the shortest longest side, with no margin."""
    best = min(packings(labels), key=lambda packing: max(packing.width_mm, packing.height_mm))
    body = []
    for placement in best.placements:
        x0, y0, _, _ = placement.label.shape.bounds
        shape = translate(placement.label.shape, placement.x_mm - x0, placement.y_mm - y0)
        body.append(f'<path d="{svg_path(shape, best.height_mm)}" fill="#000" fill-rule="evenodd">'
                    f'<title>{placement.label.button}</title></path>')
    width, height_mm = round(best.width_mm, 2), round(best.height_mm, 2)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}mm" height="{height_mm}mm" '
            f'viewBox="0 0 {width} {height_mm}">\n' + "\n".join(body) + "\n</svg>\n")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out_dir", type=Path)
    out_dir = parser.parse_args().out_dir
    out_dir.mkdir(parents=True, exist_ok=True)
    rows = labels()
    (out_dir / "button_labels.cricut.svg").write_text(sheet(rows, is_preview=False))
    (out_dir / "button_labels.preview.svg").write_text(sheet(rows, is_preview=True))
    (out_dir / "button_labels.packed.svg").write_text(packed_sheet([label for row in rows for label in row]))


if __name__ == "__main__":
    main()
