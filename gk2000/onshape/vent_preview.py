"""2D previews of U7 vent patterns (back view), with open area and cut length per option."""
import math
from dataclasses import dataclass
from PIL import Image, ImageDraw, ImageFont

PX_PER_MM = 2.0
PANEL_X = (6.0, 476.6)
PANEL_Z = (6.0, 261.44)
UNIT_W_MM = 482.6
WEB_MM = 2.5
INTAKE = (37.0, 403.0, 20.0, 70.0)    # x0, x1, z0, z1
EXHAUST = (37.0, 445.6, 200.0, 248.0)
INLET = (435.0, 21.0, 19.0, 17.0)  # P7a nose hole in U7: centre x, z, w, h (no screws in U7)
WOOD = (176, 136, 88)
HOLE = (40, 30, 24)

Poly = list[tuple[float, float]]

@dataclass
class Pattern:
    name: str
    holes: list[Poly]

def inside(poly: Poly, zone) -> bool:
    x0, x1, z0, z1 = zone
    return all(x0 <= x <= x1 and z0 <= z <= z1 for x, z in poly)

def shrink(poly: Poly, k: float) -> Poly:
    cx = sum(p[0] for p in poly) / len(poly)
    cz = sum(p[1] for p in poly) / len(poly)
    return [(cx + (x - cx) * k, cz + (z - cz) * k) for x, z in poly]

def fade(zone, x: float, z: float) -> float:
    """1 in the middle of the zone, falling towards 0.3 at the left/right ends."""
    x0, x1, _, _ = zone
    t = abs((x - (x0 + x1) / 2) / ((x1 - x0) / 2))
    return 1.0 - 0.7 * t ** 2

def hexes(zone, flats_mm: float, graded: bool) -> list[Poly]:
    pitch = flats_mm + WEB_MM
    r = flats_mm / math.sqrt(3)
    x0, x1, z0, z1 = zone
    out = []
    row = 0
    z = z0
    while z < z1 + pitch:
        x = x0 + (pitch / 2 if row % 2 else 0)
        while x < x1 + pitch:
            full = [(x + r * math.cos(math.radians(90 + 60 * i)), z + r * math.sin(math.radians(90 + 60 * i))) for i in range(6)]
            if inside(full, zone):
                out.append(shrink(full, fade(zone, x, z)) if graded else full)
            x += pitch
        z += pitch * math.sqrt(3) / 2
        row += 1
    return center(out, zone)

def triangles(zone, side_mm: float, graded: bool, web_mm: float = WEB_MM) -> list[Poly]:
    h = side_mm * math.sqrt(3) / 2
    inr = side_mm / (2 * math.sqrt(3))
    k_web = (inr - web_mm / 2) / inr
    x0, x1, z0, z1 = zone
    out = []
    z = z0
    row = 0
    while z < z1:
        x = x0 - (side_mm / 2 if row % 2 else 0)
        while x < x1:
            up = [(x, z), (x + side_mm, z), (x + side_mm / 2, z + h)]
            down = [(x + side_mm / 2, z + h), (x + side_mm * 1.5, z + h), (x + side_mm, z)]
            for tri in (up, down):
                cx = sum(p[0] for p in tri) / 3
                cz = sum(p[1] for p in tri) / 3
                full = shrink(tri, k_web)
                if inside(full, zone):
                    out.append(shrink(full, fade(zone, cx, cz)) if graded else full)
            x += side_mm
        z += h
        row += 1
    return center(out, zone)

def slots(zone, width_mm: float = 6.0, pitch_mm: float = 15.0) -> list[Poly]:
    x0, x1, z0, z1 = zone
    out = []
    n = int((x1 - x0 - width_mm) // pitch_mm) + 1
    start = (x0 + x1) / 2 - (n - 1) * pitch_mm / 2
    for i in range(n):
        cx = start + i * pitch_mm
        r = width_mm / 2
        poly = [(cx + r * math.cos(a), z1 - r + r * math.sin(a)) for a in [math.pi * j / 8 for j in range(9)]]
        poly += [(cx + r * math.cos(a), z0 + r + r * math.sin(a)) for a in [math.pi + math.pi * j / 8 for j in range(9)]]
        out.append(poly)
    return out

def center(polys: list[Poly], zone) -> list[Poly]:
    """Shift the kept holes so the pattern is centred in the zone."""
    if not polys:
        return polys
    xs = [x for p in polys for x, _ in p]
    zs = [z for p in polys for _, z in p]
    x0, x1, z0, z1 = zone
    dx = (x0 + x1) / 2 - (min(xs) + max(xs)) / 2
    dz = (z0 + z1) / 2 - (min(zs) + max(zs)) / 2
    return [[(x + dx, z + dz) for x, z in p] for p in polys]

def area(poly: Poly) -> float:
    return abs(sum(poly[i][0] * poly[i - 1][1] - poly[i - 1][0] * poly[i][1] for i in range(len(poly)))) / 2

def perimeter(poly: Poly) -> float:
    return sum(math.dist(poly[i], poly[i - 1]) for i in range(len(poly)))

def to_px(x: float, z: float) -> tuple[float, float]:
    bx = UNIT_W_MM - x  # back view: mirrored
    return ((bx - (UNIT_W_MM - PANEL_X[1])) * PX_PER_MM, (PANEL_Z[1] - z) * PX_PER_MM)

def render(p: Pattern) -> Image.Image:
    w = round((PANEL_X[1] - PANEL_X[0]) * PX_PER_MM)
    h = round((PANEL_Z[1] - PANEL_Z[0]) * PX_PER_MM)
    img = Image.new("RGB", (w, h + 40), (245, 245, 245))
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, w - 1, h - 1], fill=WOOD, outline=(90, 70, 50))
    for poly in p.holes:
        d.polygon([to_px(x, z) for x, z in poly], fill=HOLE)
    cx, cz, iw, ih = INLET
    a, b = to_px(cx - iw / 2, cz + ih / 2), to_px(cx + iw / 2, cz - ih / 2)
    d.rectangle([min(a[0], b[0]), a[1], max(a[0], b[0]), b[1]], fill=HOLE)
    open_cm2 = sum(area(q) for q in p.holes) / 100
    cut_m = sum(perimeter(q) for q in p.holes) / 1000
    font = ImageFont.load_default(size=22)
    d.text((10, h + 8), f"{p.name}: {len(p.holes)} holes, open {open_cm2:.0f} cm2, cut {cut_m:.1f} m", fill=(0, 0, 0), font=font)
    return img

def main() -> None:
    options = [
        Pattern("E1. graded triangles 18 mm, web 2.5", triangles(INTAKE, side_mm=18, graded=True) + triangles(EXHAUST, side_mm=18, graded=True)),
        Pattern("E2. graded triangles 18 mm, web 3.0", triangles(INTAKE, side_mm=18, graded=True, web_mm=3.0) + triangles(EXHAUST, side_mm=18, graded=True, web_mm=3.0)),
        Pattern("E3. graded triangles 18 mm, web 3.5", triangles(INTAKE, side_mm=18, graded=True, web_mm=3.5) + triangles(EXHAUST, side_mm=18, graded=True, web_mm=3.5)),
    ]
    tiles = [render(p) for p in options]
    tw, th = tiles[0].size
    gap = 16
    sheet = Image.new("RGB", (tw * 2 + gap * 3, (th + gap) * 2 + gap), (245, 245, 245))
    for i, t in enumerate(tiles):
        sheet.paste(t, (gap + (i % 2) * (tw + gap), gap + (i // 2) * (th + gap)))
    sheet.save("u7_vent_triangles.png")
    crop_mm = 80
    crops = []
    for t in tiles:
        x = t.size[0] // 2 - round(crop_mm * PX_PER_MM / 2)
        crops.append(t.crop((x, 0, x + round(crop_mm * PX_PER_MM), round(70 * PX_PER_MM))).resize((round(crop_mm * 6), round(70 * 6)), Image.NEAREST))
    cw, ch = crops[0].size
    detail = Image.new("RGB", (cw * 3 + gap * 4, ch + gap * 2), (245, 245, 245))
    for i, c in enumerate(crops):
        detail.paste(c, (gap + i * (cw + gap), gap))
    detail.save("u7_vent_triangles_detail.png")

if __name__ == "__main__":
    main()
