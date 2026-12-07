"""Full back-panel mockup: triangle vents, 'Handheld' logo between the bands, 20V label by the USB-C inlet."""
import sys
from pathlib import Path
from PIL import Image, ImageChops

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "onshape"))
import vent_preview as vp
import logo_styles as ls
import engraving2 as eg

PANEL_PX_PER_MM = 4.0
LOGO_CENTRE_Z_MM = 135.0

def logo_layer() -> Image.Image:
    """The handheld logo on a transparent layer (wood removed), at ls.PX_PER_MM."""
    tile = ls.handheld()
    wood = Image.new("RGBA", tile.size, ls.WOOD + (255,))
    diff = ImageChops.difference(tile.convert("RGB"), wood.convert("RGB")).convert("L").point(lambda v: 255 if v > 8 else 0)
    tile.putalpha(diff)
    return tile.crop(diff.getbbox())

def main() -> None:
    vp.PX_PER_MM = PANEL_PX_PER_MM
    holes = vp.triangles(vp.INTAKE, side_mm=18, graded=True, web_mm=3.5) + vp.triangles(vp.EXHAUST, side_mm=18, graded=True, web_mm=3.5)
    img = vp.render(vp.Pattern("GameKid 2000 back panel (U7), seen from behind", holes)).convert("RGBA")
    eg.draw_inlet_label(img)
    logo = logo_layer()
    scale = PANEL_PX_PER_MM / ls.PX_PER_MM
    logo = logo.resize((round(logo.size[0] * scale), round(logo.size[1] * scale)), Image.LANCZOS)
    cx, cz = vp.to_px(vp.UNIT_W_MM / 2, LOGO_CENTRE_Z_MM)
    img.alpha_composite(logo, (round(cx - logo.size[0] / 2), round(cz - logo.size[1] / 2)))
    img.convert("RGB").resize((img.size[0] // 2, img.size[1] // 2), Image.LANCZOS).save("gamekid_2000_back_v3.png")

if __name__ == "__main__":
    main()
