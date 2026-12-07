"""GameKid back-panel engraving mockups: letter fill patterns (diagonal bands, gradient, halftone, hatch)."""
import math
import sys
from pathlib import Path
from collections.abc import Callable
from dataclasses import dataclass
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "onshape"))
import vent_preview as vp
from engraving import GLYPHS, ROWS, LETTER_GAP_PX, WORD_GAP_PX, ITALIC_SHEAR, PIXEL_MM, SPEC_FONT, Run, run_width_px

# Engrave shades, darkest first (on the real laser: one engrave step per shade, each with its own power).
SHADES = [(66, 45, 27), (96, 67, 40), (126, 92, 57), (150, 112, 70)]
PIXEL_GAP = 0.12
NAME_CX_MM = 241.3
NAME_BASE_Z_MM = 125.0
INLET_LABEL = "20V"
INLET_LABEL_SIZE_MM = 5.0
INLET_LABEL_GAP_MM = 2.5  # wood between the top of the inlet hole and the label

@dataclass
class TextPixel:
    """One font pixel in text space (units: font pixels; u to the right from the text start, h up from the baseline)."""
    col: float
    row_h: int
    shear: float

def layout(runs: list[Run]) -> tuple[list[TextPixel], float]:
    pixels = []
    u = 0.0
    for run in runs:
        shear = ITALIC_SHEAR if run.is_italic else 0.0
        for c in run.text:
            glyph = GLYPHS[c]
            for r, row in enumerate(glyph):
                for col, bit in enumerate(row):
                    if bit == "#":
                        pixels.append(TextPixel(col=u + col, row_h=ROWS - 1 - r, shear=shear))
            u += len(glyph[0]) + LETTER_GAP_PX
        u += WORD_GAP_PX - LETTER_GAP_PX + shear * ROWS
    total = sum(run_width_px(r) for r in runs) + WORD_GAP_PX * (len(runs) - 1)
    return pixels, total

def world(total_px: float) -> Callable[[float, float], tuple[float, float]]:
    """Text-space (u, h) in font pixels -> world (X, Z) mm, text centred and read left-to-right from behind."""
    bx0 = (vp.UNIT_W_MM - NAME_CX_MM) - total_px * PIXEL_MM / 2
    return lambda u, h: (vp.UNIT_W_MM - (bx0 + u * PIXEL_MM), NAME_BASE_Z_MM + h * PIXEL_MM)

def quad(p: TextPixel, a0: float, a1: float, b0: float, b1: float, to_w) -> vp.Poly:
    """Sub-rectangle [a0,a1] x [b0,b1] (fractions of the pixel) of a text pixel, sheared, in world mm."""
    pts = []
    for a, b in ((a0, b0), (a1, b0), (a1, b1), (a0, b1)):
        h = p.row_h + b
        pts.append(to_w(p.col + a + p.shear * h, h))
    return pts

def diag(p: TextPixel) -> float:
    """Diagonal coordinate of the pixel centre (font pixels), rising towards the top right."""
    h = p.row_h + 0.5
    return p.col + 0.5 + p.shear * h + h

Shape = tuple[vp.Poly, tuple[int, int, int]]

def solid(pixels, total, to_w) -> list[Shape]:
    g = PIXEL_GAP / 2
    return [(quad(p, g, 1 - g, g, 1 - g, to_w), SHADES[0]) for p in pixels]

def bands(pixels, total, to_w) -> list[Shape]:
    """Repeating diagonal bands, 3 font pixels wide: dark, mid, light, mid."""
    order = [0, 1, 2, 1]
    g = PIXEL_GAP / 2
    return [(quad(p, g, 1 - g, g, 1 - g, to_w), SHADES[order[int(diag(p) // 3) % len(order)]]) for p in pixels]

def gradient(pixels, total, to_w) -> list[Shape]:
    """4-step diagonal gradient across the whole name: dark bottom-left to light top-right."""
    lo, hi = 0.0, total + ROWS
    g = PIXEL_GAP / 2
    return [(quad(p, g, 1 - g, g, 1 - g, to_w), SHADES[min(3, int(4 * (diag(p) - lo) / (hi - lo)))]) for p in pixels]

BAYER3 = [[0, 7, 3], [6, 4, 2], [1, 8, 5]]

def halftone(pixels, total, to_w) -> list[Shape]:
    """Each font pixel split 3 x 3; how many sub-squares are engraved follows diagonal bands (9, 6, 3, 6 of 9)."""
    density = [9, 6, 3, 6]
    out = []
    for p in pixels:
        n = density[int(diag(p) // 3) % len(density)]
        for i in range(3):
            for j in range(3):
                if BAYER3[j][i] < n:
                    out.append((quad(p, i / 3 + 0.04, (i + 1) / 3 - 0.04, j / 3 + 0.04, (j + 1) / 3 - 0.04, to_w), SHADES[0]))
    return out

def stripes(pixels, total, to_w) -> list[Shape]:
    """Retro speed stripes: each pixel cut into diagonal-ish horizontal slices that thin out towards the top right."""
    out = []
    lo, hi = 0.0, total + ROWS
    for p in pixels:
        t = (diag(p) - lo) / (hi - lo)
        fill = 0.9 - 0.6 * t  # engraved fraction of each slice
        for k in range(2):
            b0 = k / 2 + 0.03
            out.append((quad(p, 0.06, 0.94, b0, b0 + fill / 2, to_w), SHADES[0]))
    return out

def draw_name(img: Image.Image, style) -> None:
    pixels, total = layout([Run("GameKid", is_italic=False), Run("2000", is_italic=True)])
    to_w = world(total)
    d = ImageDraw.Draw(img)
    for poly, color in style(pixels, total, to_w):
        d.polygon([vp.to_px(x, z) for x, z in poly], fill=color)

def draw_inlet_label(img: Image.Image) -> None:
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(SPEC_FONT, size=round(INLET_LABEL_SIZE_MM * vp.PX_PER_MM))
    cx, cz, _, hole_h = vp.INLET
    label_z = cz + hole_h / 2 + INLET_LABEL_GAP_MM + INLET_LABEL_SIZE_MM / 2
    d.text(vp.to_px(cx, label_z), INLET_LABEL, fill=SHADES[0], font=font, anchor="mm")

def panel(style) -> Image.Image:
    holes = vp.triangles(vp.INTAKE, side_mm=18, graded=True, web_mm=3.5) + vp.triangles(vp.EXHAUST, side_mm=18, graded=True, web_mm=3.5)
    img = vp.render(vp.Pattern("GameKid 2000", holes))
    draw_name(img, style)
    draw_inlet_label(img)
    return img

def main() -> None:
    styles = [("A. diagonal bands, 4 shades", bands), ("B. diagonal gradient, 4 shades", gradient),
              ("C. halftone bands (one engrave setting)", halftone), ("D. speed stripes fading out", stripes)]
    vp.PX_PER_MM = 5.0
    crops = []
    font = ImageFont.load_default(size=30)
    for name, style in styles:
        img = panel(style)
        x0, y0 = vp.to_px(470, 160)
        x1, y1 = vp.to_px(12, 117)
        c = img.crop((round(x0), round(y0), round(x1), round(y1)))
        tile = Image.new("RGB", (c.size[0], c.size[1] + 44), (245, 245, 245))
        tile.paste(c, (0, 0))
        ImageDraw.Draw(tile).text((8, c.size[1] + 6), name, fill=(0, 0, 0), font=font)
        crops.append(tile)
    w, h = crops[0].size
    sheet = Image.new("RGB", (w, (h + 12) * len(crops)), (245, 245, 245))
    for i, c in enumerate(crops):
        sheet.paste(c, (0, i * (h + 12)))
    sheet.save("gamekid_letter_patterns.png")
    vp.PX_PER_MM = 2.0
    panel(bands).save("gamekid_2000_back_v2.png")

if __name__ == "__main__":
    main()
