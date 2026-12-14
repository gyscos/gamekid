"""Shared by the NFC cartridge (P16, p16_cartridge.py), its slot pocket (P17, slot_pocket.py) and the art scripts:
where the cartridge sits in the slot, the NFC sticker, and the font with a helper that turns text into outlines."""

from __future__ import annotations

from pathlib import Path

from fontTools.pens.recordingPen import DecomposingRecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from shapely.geometry import Polygon
from shapely.geometry.base import BaseGeometry
from shapely.ops import unary_union

INSERT_MM = 50.0  # how far a cartridge goes into the slot, below the bezel lip
STICKER_DIA_MM = 25.0
STICKER_POCKET_DIA_MM = 26.0
STICKER_CENTRE_ABOVE_BOTTOM_MM = 21.0  # 29 below the bezel lip = the reader's antenna centre
FONT_PATH = Path("/usr/share/fonts/rounded-mplus-1c/MPLUSRounded1c-ExtraBold.ttf")


def text_shape(text: str, cx: float, baseline_y: float, size_mm: float) -> BaseGeometry:
    """Glyph outlines of `text` centred on cx, as shapely geometry (y up)."""
    tt = TTFont(FONT_PATH)
    glyphs = tt.getGlyphSet()
    cmap = tt.getBestCmap()
    scale = size_mm / tt["head"].unitsPerEm
    names = [cmap[ord(ch)] for ch in text]
    width = sum(tt["hmtx"][n][0] for n in names) * scale
    x = cx - width / 2
    shapes = []
    for name in names:
        pen = DecomposingRecordingPen(glyphs)
        glyphs[name].draw(TransformPen(pen, (scale, 0, 0, scale, x, baseline_y)))
        shapes.append(recording_to_shape(pen.value))
        x += tt["hmtx"][name][0] * scale
    return unary_union(shapes)


def recording_to_shape(ops: list) -> BaseGeometry:
    """Fill a glyph's contours with the even-odd rule (curves flattened)."""
    rings: list[list[tuple[float, float]]] = []
    ring: list[tuple[float, float]] = []
    for op, args in ops:
        if op == "moveTo":
            ring = [args[0]]
        elif op == "lineTo":
            ring.append(args[0])
        elif op == "qCurveTo":
            ring.extend(flatten_qcurve(ring[-1], list(args)))
        elif op == "curveTo":
            ring.extend(flatten_cubic(ring[-1], *args))
        elif op in ("closePath", "endPath"):
            if len(ring) >= 3:
                rings.append(ring)
            ring = []
    shape: BaseGeometry = Polygon()
    for r in rings:
        shape = shape.symmetric_difference(Polygon(r).buffer(0))
    return shape


def flatten_qcurve(start, pts, steps: int = 8):
    """TrueType quadratic spline with implied on-curve midpoints."""
    out = []
    p0 = start
    ctrl = pts[:-1]
    end = pts[-1]
    for i, c in enumerate(ctrl):
        p2 = end if i == len(ctrl) - 1 else ((c[0] + ctrl[i + 1][0]) / 2, (c[1] + ctrl[i + 1][1]) / 2)
        for s in range(1, steps + 1):
            t = s / steps
            out.append(((1 - t) ** 2 * p0[0] + 2 * (1 - t) * t * c[0] + t * t * p2[0],
                        (1 - t) ** 2 * p0[1] + 2 * (1 - t) * t * c[1] + t * t * p2[1]))
        p0 = p2
    return out


def flatten_cubic(p0, p1, p2, p3, steps: int = 10):
    return [tuple((1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * b + 3 * (1 - t) * t * t * c + t ** 3 * d
                  for a, b, c, d in zip(p0, p1, p2, p3, strict=True)) for t in (s / steps for s in range(1, steps + 1))]
