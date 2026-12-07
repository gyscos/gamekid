#!/usr/bin/env python3
"""GameKid 2000 boot splash: the screen image of the Blender renders (synthwave sky, striped sun, magenta grid, the
back-panel logo in cream with a magenta drop shadow), drawn at the panel's resolution.

Usage: uv run --with pillow --with numpy --with shapely --with fonttools python splash.py OUT.png [--size 1024x600]
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

from PIL import Image, ImageDraw

ART = Path(__file__).resolve().parent.parent / "art"
sys.path.insert(0, str(ART))
sys.path.insert(0, str(ART.parent / "onshape"))

HORIZON = 0.62
"""Horizon height as a fraction of the image height, from the top."""
SUN_RADIUS = 0.25
"""Sun radius as a fraction of the image height."""
SUN_STRIPES = 14
LOGO_WIDTH = 0.8
LOGO_TOP = 0.1
GRID_RGB = (230, 60, 210)
GROUND_RGB = (25, 10, 45)
LOGO_RGB = (255, 250, 235)
SHADOW_RGB = (255, 90, 200)
SHADOW_OFFSET = 0.0067
"""Logo shadow offset as a fraction of the image height."""
GRID_COLUMNS = 14
GRID_ROWS = 8


def sky(draw: ImageDraw.ImageDraw, width: int, height: int) -> None:
    for y in range(height):
        t = y / height
        draw.line([(0, y), (width, y)], fill=(int(30 + 60 * t), int(20 + 10 * t), int(70 + 40 * (1 - t))))


def sun(draw: ImageDraw.ImageDraw, width: int, height: int) -> None:
    """Upper half disc on the horizon, yellow to pink, its lower half cut by stripes."""
    cx, cy, r = width / 2, height * HORIZON, height * SUN_RADIUS
    for y in range(int(cy - r) + 1, int(cy)):
        t = (y - (cy - r)) / r
        if t > 0.5 and int(t * SUN_STRIPES) % 2 == 1:
            continue
        dx = max(0.0, r * r - (y - cy) ** 2) ** 0.5
        draw.line([(cx - dx, y), (cx + dx, y)], fill=(255, int(215 - 130 * t), int(70 + 60 * t)))


def grid(draw: ImageDraw.ImageDraw, width: int, height: int) -> None:
    """Ground below the horizon with a perspective grid."""
    horizon = height * HORIZON
    line_w = max(1, round(height / 376))
    draw.rectangle([0, int(horizon), width, height], fill=GROUND_RGB)
    near_step = width / 9
    far_step = width / 61
    for i in range(-GRID_COLUMNS, GRID_COLUMNS + 1):
        draw.line([(width / 2 + i * far_step, horizon), (width / 2 + i * near_step, height)], fill=GRID_RGB, width=line_w)
    for k in range(GRID_ROWS + 1):
        y = horizon + (height - horizon) * (k / GRID_ROWS) ** 1.8
        draw.line([(0, y), (width, y)], fill=GRID_RGB, width=line_w)


def logo_mask(width: int) -> Image.Image:
    """The back-panel logo (art/back_panel.logo_layer) as an L mask, LOGO_WIDTH of the image wide."""
    import back_panel as bp

    alpha = bp.logo_layer().split()[3]
    alpha = alpha.crop(alpha.getbbox())
    scale = width * LOGO_WIDTH / alpha.size[0]
    return alpha.resize((round(alpha.size[0] * scale), round(alpha.size[1] * scale)), Image.LANCZOS)


def splash(width: int, height: int) -> Image.Image:
    img = Image.new("RGB", (width, height))
    draw = ImageDraw.Draw(img)
    sky(draw, width=width, height=height)
    sun(draw, width=width, height=height)
    grid(draw, width=width, height=height)
    mask = logo_mask(width)
    x, y = (width - mask.size[0]) // 2, int(height * LOGO_TOP)
    shadow = round(height * SHADOW_OFFSET)
    img.paste(Image.new("RGB", mask.size, SHADOW_RGB), (x + shadow, y + shadow), mask)
    img.paste(Image.new("RGB", mask.size, LOGO_RGB), (x, y), mask)
    return img


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out", type=Path)
    ap.add_argument("--size", default="1024x600", help="WIDTHxHEIGHT in pixels (the panel's native mode)")
    args = ap.parse_args()
    width, height = (int(v) for v in args.size.split("x"))
    splash(width, height).save(args.out)
    print("wrote", args.out, f"{width}x{height}")


if __name__ == "__main__":
    main()
