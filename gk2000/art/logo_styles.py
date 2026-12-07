"""Vintage logo style mockups for the GameKid back panel (single engrave shade, wood = unengraved)."""
from collections.abc import Callable
from dataclasses import dataclass
from PIL import Image, ImageDraw, ImageFont

PX_PER_MM = 4.0
TILE_W_MM = 460.0
TILE_H_MM = 120.0
WOOD = (176, 136, 88)
ENGRAVE = (78, 54, 32)
FONTS = "/usr/share/fonts"
ITALIC_SHEAR = 0.22

def mm(v: float) -> int:
    return round(v * PX_PER_MM)

def font(path: str, size_mm: float, weight: float | None = None) -> ImageFont.FreeTypeFont:
    f = ImageFont.truetype(f"{FONTS}/{path}", size=mm(size_mm))
    if weight is not None:
        f.set_variation_by_axes([weight])
    return f

def text_layer(text: str, f: ImageFont.FreeTypeFont, fill, tracking_mm: float = 0.0,
               stroke_mm: float = 0.0, stroke_fill=None) -> Image.Image:
    """Text rendered on a transparent layer cropped to its ink, optional letter spacing and outline."""
    pad = mm(10)
    widths = [f.getlength(c) for c in text]
    w = int(sum(widths) + mm(tracking_mm) * (len(text) - 1)) + 2 * pad
    asc, desc = f.getmetrics()
    layer = Image.new("RGBA", (w, asc + desc + 2 * pad), (0, 0, 0, 0))
    d = ImageDraw.Draw(layer)
    x = pad
    for c, cw in zip(text, widths):
        d.text((x, pad), c, font=f, fill=fill, stroke_width=mm(stroke_mm), stroke_fill=stroke_fill)
        x += cw + mm(tracking_mm)
    return layer.crop(layer.getbbox())

def sheared(layer: Image.Image, shear: float) -> Image.Image:
    """Slant a layer to the right by `shear` (x offset per unit height), like an oblique italic."""
    w, h = layer.size
    extra = int(shear * h)
    return layer.transform((w + extra, h), Image.AFFINE, (1, shear, -extra, 0, 1, 0), resample=Image.BICUBIC)

def row(layers: list[Image.Image], gaps_mm: list[float], align: str = "bottom") -> Image.Image:
    """Lay layers out left to right, bottoms (baselines, roughly) aligned."""
    h = max(l.size[1] for l in layers)
    w = sum(l.size[0] for l in layers) + sum(mm(g) for g in gaps_mm)
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    x = 0
    for i, l in enumerate(layers):
        y = h - l.size[1] if align == "bottom" else (h - l.size[1]) // 2
        out.alpha_composite(l, (x, y))
        x += l.size[0] + (mm(gaps_mm[i]) if i < len(gaps_mm) else 0)
    return out

def tile() -> tuple[Image.Image, ImageDraw.ImageDraw]:
    img = Image.new("RGBA", (mm(TILE_W_MM), mm(TILE_H_MM)), WOOD + (255,))
    return img, ImageDraw.Draw(img)

def paste_centered(img: Image.Image, layer: Image.Image, cx: float, cy: float) -> tuple[int, int]:
    x, y = int(cx - layer.size[0] / 2), int(cy - layer.size[1] / 2)
    img.alpha_composite(layer, (x, y))
    return x, y

# ------------------------------------------------------------------ styles

def wordmark(fill=ENGRAVE) -> Image.Image:
    """'GameKid 2000' (heavy sans name, italic number) on a transparent layer cropped to its ink, 34 mm type."""
    name = text_layer("GameKid", font("exo-2/Exo2[wght].ttf", 34, weight=900), fill)
    num = sheared(text_layer("2000", font("exo-2/Exo2[wght].ttf", 34, weight=900), fill), ITALIC_SHEAR)
    return row([name, num], [8])

def handheld() -> Image.Image:
    """Late-80s handheld: the wordmark with thin pinstripes and a small tagline."""
    img, d = tile()
    logo = wordmark()
    cx, cy = img.size[0] / 2, img.size[1] / 2 + mm(8)
    x, y = paste_centered(img, logo, cx, cy)
    tag = text_layer("HOME ARCADE SYSTEM", font("exo-2/Exo2[wght].ttf", 5.5, weight=700), ENGRAVE, tracking_mm=1.2)
    ty = y - mm(14)
    tx = x + logo.size[0] - tag.size[0]
    img.alpha_composite(tag, (tx, ty))
    for k in range(3):
        yy = ty + tag.size[1] // 2 - mm(3.2) + k * mm(3.2)
        d.rounded_rectangle([x, yy - mm(0.6), tx - mm(5), yy + mm(0.6)], radius=mm(0.6), fill=ENGRAVE)
    return img

def marquee() -> Image.Image:
    """Arcade marquee: wood letters outlined, with a solid offset block shadow."""
    img, _ = tile()
    f = font("bungee/Bungee-Regular.ttf", 30)
    def word(text: str, slant: float) -> Image.Image:
        shadow = sheared(text_layer(text, f, ENGRAVE, tracking_mm=2.5, stroke_mm=0.7, stroke_fill=ENGRAVE), slant)
        face = sheared(text_layer(text, f, WOOD, tracking_mm=2.5, stroke_mm=0.7, stroke_fill=ENGRAVE), slant)
        off = mm(2.8)
        out = Image.new("RGBA", (face.size[0] + off, face.size[1] + off), (0, 0, 0, 0))
        out.alpha_composite(shadow, (off, off))
        out.alpha_composite(face, (0, 0))
        return out
    paste_centered(img, row([word("GAMEKID", 0), word("2000", ITALIC_SHEAR)], [9]), img.size[0] / 2, img.size[1] / 2)
    return img

def nameplate() -> Image.Image:
    """70s/80s hi-fi nameplate: engraved plate with wood letters, wide tracking, pinstripes."""
    img, d = tile()
    f = font("michroma/Michroma-Regular.ttf", 15)
    name = text_layer("GAMEKID", f, WOOD, tracking_mm=5)
    num = sheared(text_layer("2000", font("michroma/Michroma-Regular.ttf", 15), WOOD, tracking_mm=1.5), ITALIC_SHEAR)
    plate_w = name.size[0] + num.size[0] + mm(56)
    plate_h = mm(34)
    cx, cy = img.size[0] / 2, img.size[1] / 2
    x0, y0 = int(cx - plate_w / 2), int(cy - plate_h / 2)
    d.rounded_rectangle([x0, y0, x0 + plate_w, y0 + plate_h], radius=mm(4), fill=ENGRAVE)
    img.alpha_composite(name, (x0 + mm(14), int(cy - name.size[1] / 2)))
    sep_x = x0 + mm(14) + name.size[0] + mm(14)
    d.rectangle([sep_x, y0 + mm(7), sep_x + mm(1.2), y0 + plate_h - mm(7)], fill=WOOD)
    img.alpha_composite(num, (sep_x + mm(13), int(cy - num.size[1] / 2)))
    for k, off in enumerate((-mm(6), mm(6))):
        yy = (y0 if off < 0 else y0 + plate_h) + off
        d.rectangle([x0 - mm(30), yy - mm(0.5), x0 + plate_w + mm(30), yy + mm(0.5)], fill=ENGRAVE)
    return img

def sunset() -> Image.Image:
    """80s sunset emblem (striped half sun) beside a rounded display face."""
    img, d = tile()
    name = text_layer("GameKid", font("righteous/Righteous-Regular.ttf", 32), ENGRAVE)
    num = sheared(text_layer("2000", font("righteous/Righteous-Regular.ttf", 32), ENGRAVE), ITALIC_SHEAR)
    text = row([name, num], [8])
    r = mm(21)
    gap = mm(10)
    total = 2 * r + gap + text.size[0]
    cx, cy = img.size[0] / 2, img.size[1] / 2
    ex, ey = cx - total / 2 + r, cy + mm(4)
    sun = Image.new("L", img.size, 0)
    sd = ImageDraw.Draw(sun)
    # sun: a disc whose lower part sits behind the horizon, cut by gaps that thicken towards it
    sd.ellipse([ex - r, ey - 1.6 * r, ex + r, ey + 0.4 * r], fill=255)
    sd.rectangle([ex - r, ey, ex + r, ey + r], fill=0)
    y = ey - r * 0.75
    for k, th in enumerate((1.0, 1.6, 2.2, 2.8)):
        sd.rectangle([ex - r, y, ex + r, y + mm(th)], fill=0)
        y += mm(th) + mm(4.2 - 0.7 * k)
    img.paste(ENGRAVE + (255,), (0, 0), sun)
    d.rectangle([ex - r - mm(4), ey + mm(2.2), ex + r + mm(4), ey + mm(3.4)], fill=ENGRAVE)
    img.alpha_composite(text, (int(ex + r + gap), int(ey - text.size[1] + mm(3.4))))
    return img

def script() -> Image.Image:
    """50s-80s Americana: script name with a swash underline, boxed italic number."""
    img, d = tile()
    name = text_layer("GameKid", font("yellowtail/Yellowtail-Regular.ttf", 46), ENGRAVE)
    num = text_layer("2000", font("racing-sans-one/RacingSansOne-Regular.ttf", 22), WOOD)
    box = Image.new("RGBA", (num.size[0] + mm(10), num.size[1] + mm(8)), (0, 0, 0, 0))
    ImageDraw.Draw(box).rounded_rectangle([0, 0, box.size[0] - 1, box.size[1] - 1], radius=mm(2.5), fill=ENGRAVE)
    box.alpha_composite(num, (mm(5), mm(4)))
    box = sheared(box, ITALIC_SHEAR)
    logo = row([name, box], [8], align="center")
    x, y = paste_centered(img, logo, img.size[0] / 2, img.size[1] / 2 - mm(4))
    # swash: tapered underline under the script
    y0 = y + logo.size[1] + mm(4)
    x0, x1 = x + mm(6), x + name.size[0] + mm(2)
    d.polygon([(x0, y0), (x1, y0 - mm(1.8)), (x1 - mm(6), y0 + mm(0.8)), (x0 + mm(3), y0 + mm(1.0))], fill=ENGRAVE)
    return img

def computer() -> Image.Image:
    """Early-80s home computer badge: outlined label, chunky pixel face, diagonal stripe flash."""
    img, d = tile()
    f = font("press-start-2p/PressStart2P-Regular.ttf", 12)
    name = text_layer("GameKid", f, ENGRAVE)
    num = sheared(text_layer("2000", f, ENGRAVE), ITALIC_SHEAR)
    text = row([name, num], [6])
    stripes_w = mm(46)
    w = text.size[0] + stripes_w + mm(30)
    h = mm(30)
    cx, cy = img.size[0] / 2, img.size[1] / 2
    x0, y0 = int(cx - w / 2), int(cy - h / 2)
    d.rounded_rectangle([x0, y0, x0 + w, y0 + h], radius=mm(2), outline=ENGRAVE, width=mm(1.2))
    img.alpha_composite(text, (x0 + mm(10), int(cy - text.size[1] / 2)))
    sx = x0 + w - stripes_w - mm(2)
    for k in range(4):
        a = sx + k * mm(9)
        band = mm(5.5)
        d.polygon([(a + mm(14), y0 + mm(1.2)), (a + mm(14) + band, y0 + mm(1.2)),
                   (a + band, y0 + h - mm(1.2)), (a, y0 + h - mm(1.2))], fill=ENGRAVE)
    return img

STYLES: list[tuple[str, Callable[[], Image.Image]]] = [
    ("1. Handheld (pinstripes + tagline)", handheld),
    ("2. Arcade marquee (outlined, block shadow)", marquee),
    ("3. Hi-fi nameplate (engraved plate, wood letters)", nameplate),
    ("4. 80s sunset emblem", sunset),
    ("5. Script Americana (swash + boxed number)", script),
    ("6. Home computer badge (pixel face, stripe flash)", computer),
]

def main() -> None:
    label_font = ImageFont.load_default(size=34)
    tiles = []
    for title, style in STYLES:
        t = style().convert("RGB")
        framed = Image.new("RGB", (t.size[0], t.size[1] + 52), (245, 245, 245))
        framed.paste(t, (0, 0))
        ImageDraw.Draw(framed).text((10, t.size[1] + 8), title, fill=(0, 0, 0), font=label_font)
        tiles.append(framed)
    w, h = tiles[0].size
    gap = 20
    sheet = Image.new("RGB", (2 * w + 3 * gap, 3 * (h + gap) + gap), (245, 245, 245))
    for i, t in enumerate(tiles):
        sheet.paste(t, (gap + (i % 2) * (w + gap), gap + (i // 2) * (h + gap)))
    sheet = sheet.resize((sheet.size[0] // 2, sheet.size[1] // 2), Image.LANCZOS)
    sheet.save("gamekid_logo_styles.png")

if __name__ == "__main__":
    main()
