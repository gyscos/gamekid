"""Text for laser SVGs as glyph outline paths: laser software (Glowforge, laser-view) ignores <text> elements.

The labels are engraved: black evenodd fill, no stroke (the user's laser colour standard). Kerning is ignored.
Needs fonttools.
"""

from __future__ import annotations

from enum import Enum
from functools import cache
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

FONT_PATH = Path("/usr/share/fonts/TTF/DejaVuSans.ttf")
ENGRAVE = "#000000"


class Anchor(Enum):
    """Which point of the text's baseline sits at x (as SVG text-anchor)."""

    START = "start"
    MIDDLE = "middle"
    END = "end"


@cache
def font() -> TTFont:
    return TTFont(FONT_PATH)


def text_d(text: str, x_mm: float, y_mm: float, size_mm: float, anchor: Anchor) -> str:
    """Path data of `text` with its baseline at y_mm (SVG y down) and an em of size_mm (as SVG font-size)."""
    tt = font()
    glyphs = tt.getGlyphSet()
    cmap = tt.getBestCmap()
    advances = tt["hmtx"]
    scale = size_mm / tt["head"].unitsPerEm
    names = [cmap.get(ord(ch), ".notdef") for ch in text]
    width_mm = sum(advances[name][0] for name in names) * scale
    x0 = x_mm - {Anchor.START: 0.0, Anchor.MIDDLE: width_mm / 2, Anchor.END: width_mm}[anchor]
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.3f}")
    cursor = 0
    for name in names:
        glyphs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, x0 + cursor * scale, y_mm)))
        cursor += advances[name][0]
    return pen.getCommands()


def engraved_text(text: str, x_mm: float, y_mm: float, size_mm: float, anchor: Anchor) -> str:
    """An SVG <path> engraving `text` (see text_d for the placement)."""
    d = text_d(text, x_mm=x_mm, y_mm=y_mm, size_mm=size_mm, anchor=anchor)
    return f'<path d="{d}" fill="{ENGRAVE}" fill-rule="evenodd" stroke="none"/>'
