"""Mockup of the GameKid back-panel engraving on the U7 preview (back view)."""
import sys
from pathlib import Path
from dataclasses import dataclass
from PIL import Image, ImageDraw, ImageFont

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "onshape"))
import vent_preview as vp

ENGRAVE = (112, 80, 48)
PIXEL_MM = 4.2
PIXEL_GAP = 0.12  # fraction of a pixel left unengraved between pixels
ITALIC_SHEAR = 0.3  # x offset per unit of height
LETTER_GAP_PX = 1
WORD_GAP_PX = 3
SPEC_FONT = "/usr/share/fonts/dm-mono/DMMono-Medium.ttf"

GLYPHS = {
    "G": [".###.", "#...#", "#....", "#.###", "#...#", "#...#", ".###."],
    "a": [".....", ".....", ".###.", "....#", ".####", "#...#", ".####"],
    "m": [".....", ".....", "##.#.", "#.#.#", "#.#.#", "#.#.#", "#.#.#"],
    "e": [".....", ".....", ".###.", "#...#", "#####", "#....", ".###."],
    "K": ["#...#", "#..#.", "#.#..", "##...", "#.#..", "#..#.", "#...#"],
    "i": ["#", ".", "#", "#", "#", "#", "#"],
    "d": ["....#", "....#", ".####", "#...#", "#...#", "#...#", ".####"],
    "0": [".###.", "#...#", "#...#", "#...#", "#...#", "#...#", ".###."],
    "2": [".###.", "#...#", "....#", "...#.", "..#..", ".#...", "#####"],
    "3": ["#####", "...#.", "..#..", "...#.", "....#", "#...#", ".###."],
}
ROWS = 7

@dataclass
class Run:
    text: str
    is_italic: bool

def run_width_px(run: Run) -> float:
    w = sum(len(GLYPHS[c][0]) for c in run.text) + LETTER_GAP_PX * (len(run.text) - 1)
    return w + (ITALIC_SHEAR * ROWS if run.is_italic else 0)

def pixel_polys(runs: list[Run], cx_mm: float, base_z_mm: float) -> list[vp.Poly]:
    """Engraved pixel quads in world (X, Z) mm, text centred on cx_mm, baseline at base_z_mm (reads left-to-right from behind)."""
    total = sum(run_width_px(r) for r in runs) + WORD_GAP_PX * (len(runs) - 1)
    # Back view mirrors X: walk the text in back-view coordinates, then convert.
    bx = (vp.UNIT_W_MM - cx_mm) - total * PIXEL_MM / 2
    polys = []
    inset = PIXEL_GAP / 2
    for run in runs:
        shear = ITALIC_SHEAR if run.is_italic else 0.0
        for c in run.text:
            glyph = GLYPHS[c]
            for r, row in enumerate(glyph):
                h0 = ROWS - 1 - r  # pixel rows above the baseline
                for col, bit in enumerate(row):
                    if bit != "#":
                        continue
                    quad = []
                    for du, dh in ((inset, inset), (1 - inset, inset), (1 - inset, 1 - inset), (inset, 1 - inset)):
                        h = h0 + dh
                        u = col + du + shear * h
                        quad.append((vp.UNIT_W_MM - (bx + u * PIXEL_MM), base_z_mm + h * PIXEL_MM))
                    polys.append(quad)
            bx += (len(glyph[0]) + LETTER_GAP_PX) * PIXEL_MM
        bx += (WORD_GAP_PX - LETTER_GAP_PX) * PIXEL_MM + (shear * ROWS * PIXEL_MM)
    return polys

def render(model: str, spec: str) -> Image.Image:
    holes = vp.triangles(vp.INTAKE, side_mm=18, graded=True, web_mm=3.5) + vp.triangles(vp.EXHAUST, side_mm=18, graded=True, web_mm=3.5)
    img = vp.render(vp.Pattern(f"GameKid {model}", holes))
    d = ImageDraw.Draw(img)
    for quad in pixel_polys([Run("GameKid", is_italic=False), Run(model, is_italic=True)], cx_mm=241.3, base_z_mm=140.0):
        d.polygon([vp.to_px(x, z) for x, z in quad], fill=ENGRAVE)
    font = ImageFont.truetype(SPEC_FONT, size=round(6.5 * vp.PX_PER_MM))
    x, _ = vp.to_px(241.3, 0)
    _, y = vp.to_px(0, 122.0)
    d.text((x, y), spec, fill=ENGRAVE, font=font, anchor="mm")
    return img

def main() -> None:
    img = render(model="2000", spec="MODEL GK-2000 · 1024×600 · N100 · USB-C 20V")
    img.save("gamekid_2000_back.png")
    w, h = img.size
    img.crop((0, round(55 * vp.PX_PER_MM), w, round(170 * vp.PX_PER_MM))).resize((w * 2 // 2, round(115 * vp.PX_PER_MM))).save("gamekid_2000_closeup.png")

if __name__ == "__main__":
    main()
