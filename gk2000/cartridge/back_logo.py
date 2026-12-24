"""The cartridge back's logo panel art: the GameKid 2000 wordmark (art/logo_styles.wordmark) over a line of text,
traced to outlines (laser_boards.traced_rings, potrace) in millimetres."""

from __future__ import annotations

import sys
from dataclasses import dataclass
from pathlib import Path

from PIL import Image
from shapely import affinity
from shapely.geometry import MultiPolygon, Polygon
from shapely.ops import unary_union

GK2000 = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(GK2000 / "art"), str(GK2000 / "onshape")]

import logo_styles as ls  # noqa: E402
from laser_boards import traced_rings  # noqa: E402

TAGLINE = "MADE IN GIBSONIA"
TAGLINE_WEIGHT = 800
TRACE_PX_PER_MM = 10.0  # logo_styles' resolution while tracing (its own sizes, before scaling to the panel)
SIMPLIFY_MM = 0.01  # after scaling


@dataclass(frozen=True)
class Layout:
    """Where the art goes, in the back's (x, y) plane."""

    centre_x: float
    panel_y0: float  # the panel's bottom edge
    panel_y1: float
    wordmark_w_mm: float
    tagline_cap_mm: float  # the tagline's letter height
    top_margin_mm: float  # from the panel's top edge to the wordmark


def traced(layer: Image.Image) -> MultiPolygon:
    """An RGBA layer's ink as polygons, in its pixels with y up from its bottom edge."""
    polys = [Polygon(rings[0], rings[1:]).buffer(0) for rings in traced_rings(layer)]
    return unary_union(polys)


def rendered() -> tuple[Image.Image, Image.Image]:
    """The wordmark and the tagline as RGBA layers cropped to their ink, at TRACE_PX_PER_MM."""
    default_px_per_mm = ls.PX_PER_MM
    ls.PX_PER_MM = TRACE_PX_PER_MM
    try:
        wordmark = ls.wordmark()
        tagline = ls.text_layer(TAGLINE, ls.font("exo-2/Exo2[wght].ttf", 30, weight=TAGLINE_WEIGHT), ls.ENGRAVE)
    finally:
        ls.PX_PER_MM = default_px_per_mm
    return wordmark, tagline


def placed(ink: MultiPolygon, size_px: tuple[int, int], scale: float, centre: tuple[float, float]) -> MultiPolygon:
    """ink (pixels, y up) scaled by `scale` mm per pixel, its layer's centre on `centre`, mirrored left to right: the
    back is read from behind, where +x points left."""
    w, h = size_px
    moved = affinity.translate(ink, -w / 2, -h / 2)
    return affinity.translate(affinity.scale(moved, -scale, scale, origin=(0, 0)), *centre)


def art(layout: Layout) -> MultiPolygon:
    """The wordmark over the tagline, which is halfway between the wordmark and the panel's bottom edge."""
    wordmark, tagline = rendered()
    word_scale = layout.wordmark_w_mm / wordmark.size[0]
    word_h = wordmark.size[1] * word_scale
    tag_scale = layout.tagline_cap_mm / tagline.size[1]  # all capitals: the ink's height is the letter height
    word_bottom = layout.panel_y1 - layout.top_margin_mm - word_h
    word = placed(traced(wordmark), wordmark.size, word_scale, (layout.centre_x, word_bottom + word_h / 2))
    tag = placed(traced(tagline), tagline.size, tag_scale, (layout.centre_x, (layout.panel_y0 + word_bottom) / 2))
    merged = unary_union([word, tag]).simplify(SIMPLIFY_MM)
    return merged if isinstance(merged, MultiPolygon) else MultiPolygon([merged])
