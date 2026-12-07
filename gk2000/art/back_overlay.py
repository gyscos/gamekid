"""Overlay the back-panel engraving (logo + 20V label) onto an Onshape orthographic render of the assembly.

The shaded-view render is orthographic, so world -> image is affine. The scale and offset are fitted from the
model's silhouette against the projected unit box; the view basis matches asm_render.sh.
"""
import math
import sys
from pathlib import Path
from dataclasses import dataclass

import numpy as np
from PIL import Image, ImageChops, ImageDraw

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "onshape"))
import back_panel as bp
import engraving2 as eg
import logo_styles as ls
import vent_preview as vp

UNIT_W_MM = 482.6
UNIT_D_MM = 150.0
UNIT_H_MM = 267.44
PROFILE_YZ = [(0, 0), (UNIT_D_MM, 0), (UNIT_D_MM, UNIT_H_MM), (61.56, UNIT_H_MM), (0, 98.3)]
BACK_FACE_Y_MM = 150.0
DECAL_PX_PER_MM = 6.0
ENGRAVE_RGBA = (58, 38, 22, 215)

@dataclass
class View:
    right: np.ndarray
    up: np.ndarray
    scale: float
    offset: np.ndarray

    def project(self, p) -> np.ndarray:
        p = np.asarray(p, dtype=float)
        return np.array([self.scale * (self.right @ p), -self.scale * (self.up @ p)]) + self.offset

def basis(az_deg: float, el_deg: float) -> tuple[np.ndarray, np.ndarray]:
    az, el = math.radians(az_deg), math.radians(el_deg)
    d = np.array([math.sin(az) * math.cos(el), -math.cos(az) * math.cos(el), math.sin(el)])
    r = np.cross([0, 0, 1.0], d)
    r /= np.linalg.norm(r)
    return r, np.cross(d, r)

def fit_view(img: Image.Image, az_deg: float, el_deg: float) -> View:
    """Fit scale/offset so the projected unit box matches the render's silhouette vertically and on the right."""
    r, u = basis(az_deg, el_deg)
    bg = Image.new("RGB", img.size, img.getpixel((2, 2)))
    mask = ImageChops.difference(img.convert("RGB"), bg).convert("L").point(lambda v: 255 if v > 12 else 0)
    x0, y0, x1, y1 = mask.getbbox()
    corners = [np.array([x, y, z]) for x in (0, UNIT_W_MM) for y, z in PROFILE_YZ]
    pr = [r @ c for c in corners]
    pu = [u @ c for c in corners]
    scale = (y1 - y0) / (max(pu) - min(pu))
    offset = np.array([x1 - scale * max(pr), y0 + scale * max(pu)])
    return View(r, u, scale, offset)

def decal() -> Image.Image:
    """Logo and 20V label on a transparent image covering the back face, back-view orientation."""
    vp.PX_PER_MM = DECAL_PX_PER_MM
    w = round((vp.PANEL_X[1] - vp.PANEL_X[0]) * DECAL_PX_PER_MM)
    h = round((vp.PANEL_Z[1] - vp.PANEL_Z[0]) * DECAL_PX_PER_MM)
    canvas = Image.new("RGBA", (w, h), ls.WOOD + (255,))
    eg.draw_inlet_label(canvas)
    logo = bp.logo_layer()
    k = DECAL_PX_PER_MM / ls.PX_PER_MM
    logo = logo.resize((round(logo.size[0] * k), round(logo.size[1] * k)), Image.LANCZOS)
    cx, cz = vp.to_px(UNIT_W_MM / 2, bp.LOGO_CENTRE_Z_MM)
    canvas.alpha_composite(logo, (round(cx - logo.size[0] / 2), round(cz - logo.size[1] / 2)))
    wood = Image.new("RGB", canvas.size, ls.WOOD)
    ink = ImageChops.difference(canvas.convert("RGB"), wood).convert("L").point(lambda v: 255 if v > 8 else 0)
    out = Image.new("RGBA", canvas.size, ENGRAVE_RGBA[:3] + (0,))
    out.putalpha(ink.point(lambda v: ENGRAVE_RGBA[3] if v else 0))
    return out

def overlay(render_path: str, out_path: str, az_deg: float, el_deg: float) -> None:
    raw = Image.open(render_path).convert("RGBA")
    img = Image.new("RGBA", raw.size, (255, 255, 255, 255))
    img.alpha_composite(raw)
    view = fit_view(img, az_deg, el_deg)
    sticker = decal()
    k = DECAL_PX_PER_MM

    def world(px: float, pz: float) -> np.ndarray:
        return np.array([vp.PANEL_X[1] - px / k, BACK_FACE_Y_MM, vp.PANEL_Z[1] - pz / k])

    o, ex, ez = view.project(world(0, 0)), view.project(world(1, 0)), view.project(world(0, 1))
    forward = np.array([[ex[0] - o[0], ez[0] - o[0], o[0]], [ex[1] - o[1], ez[1] - o[1], o[1]], [0, 0, 1]])
    inv = np.linalg.inv(forward)
    warped = sticker.transform(img.size, Image.AFFINE, tuple(inv[:2].flatten()), resample=Image.BICUBIC)
    img.alpha_composite(warped)
    img.convert("RGB").save(out_path)

if __name__ == "__main__":
    overlay(sys.argv[1], sys.argv[2], float(sys.argv[3]), float(sys.argv[4]))
