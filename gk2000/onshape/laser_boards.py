#!/usr/bin/env python3
"""Per-board laser files (SVG, mm, 1:1) for GameKid 2000 build B: U1-U7 from the Shell STEP, plus S1 and a fit coupon
from their own generators. Five 12 x 19 in boards; W1 is cut on its own from w1_svg.py's file (other plywood).

Each panel is drawn as seen from its outer face (cut it outer face up: smoke marks and the engravings land on
the show face). The cut outline is the union of the panel's sections just inside both faces, so hand-cut bevels
(U4 / U5 top edges) get the full stock and countersunk holes get their through diameter.

Engraving: U7 gets the back logo and the 20V label; U4 gets the "GameKid 2000" wordmark centred under the screen;
U1 / U2 get a scored frame line inset from the panel edges and an engraved triangle field inside it, largest at the
front and fading towards the back (the same pattern in (Y, Z) on both sides, so they mirror each other).

Kerf: U1-U7 and the coupon's finger pieces are offset by kerf / 2 (outlines grow, holes shrink) so they come out
at the model's size (U7's clearance in its opening is in the model). S1 comes from
its generator unchanged (nominal, not joint-critical).

Measured on this Glowforge Pro (140 / Full / 2 passes, autofocus) with the 0.203 in Home Depot maple ply: the sheet is
5.1 thick and the effective kerf is 0.75 (a slot drawn 4.35 holds the board snugly). See ~/dev/3d/laser-calibration.
The model keeps t = 5.16, so its sockets leave 0.06 of play on a 5.1 board.

Colours (one Glowforge step each): red stroke = inner cuts, green stroke = part outlines (cut them last, after the red
step), blue stroke = score, black fill = engrave, grey stroke = board outline (set to "ignore").

Power inlet (--power-inlet): usb-c (default, the built unit) cuts U7's rectangular hole for P7's nose and engraves
"20V"; dc-jack is for a unit fed with 12 V through a panel-mount barrel jack with a pigtail (no P7, no PD trigger, no
buck converter: the pigtail goes to the lever connectors). It cuts a round hole for the jack's thread instead
(--dc-jack-hole-mm, measure the jack), engraves "12V", and leaves out the U6 holes of P7 and of the buck converter.
The shell model only has the USB-C layout; the dc-jack changes are made here.

Usage: laser_boards.py SHELL.step OUT_DIR [--kerf-mm 0.75] [--thickness-mm 5.1] [--power-inlet dc-jack]
"""

from __future__ import annotations

import argparse
import math
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from enum import StrEnum
from pathlib import Path
from xml.etree import ElementTree

import numpy as np
from build123d import Plane, Vector, import_step
from shapely import affinity
from shapely.geometry import MultiPolygon, Point, Polygon, box
from shapely.ops import unary_union
from step_labels import step_label

HERE = Path(__file__).resolve().parent
EXPORTS = HERE.parent / "exports/build-b"
sys.path[:0] = [str(HERE), str(HERE.parent / "art")]

BOARD_W_MM = 482.6
"""12 x 19 in board: length along SVG x."""
BOARD_H_MM = 304.8
CUT_AREA_H_MM = 279.4
"""Glowforge Pro reach across the board (11 in); the parts stack is centred in the board's width."""
GAP_MM = 4.0
EMBED_MARGIN_MM = 5.0
"""Margin round the drawing in the w1_svg.py / pinsim_bottom.py SVGs."""
CUT_AREA_Y0_MM = (BOARD_H_MM - CUT_AREA_H_MM) / 2
FACE_INSET_MM = 0.02
"""Section depth inside each face."""
SAGITTA_MM = 0.01
"""Max chord error when curved edges are turned into polylines."""
ENGRAVE_PX_PER_MM = 10.0
U4_LOGO_CENTRE_UV_MM = (241.3, 15.75)
"""Screen-face (u, v) of the U4 wordmark's centre: under the screen window's centre, mid-way between the window's
bottom edge (v 31.5) and U4's lower edge (v 0)."""
U4_LOGO_HEIGHT_MM = 14.0
"""Ink height of the U4 wordmark."""
U4_FACE_ORIGIN_Z_MM = 98.3
"""World Z of U4's outer surface at v = 0 (profile corner C, Y 0)."""
ENGRAVING_CLIP_TOLERANCE_MM2 = 0.01
SIDE_PROFILE_YZ_MM = [(0.0, 0.0), (150.0, 0.0), (150.0, 267.44), (61.56, 267.44), (0.0, 98.3)]
"""Unit side profile (Y, Z), counter-clockwise: the side panels' outer edges (finger tips), see build-b-spec.md."""
SIDE_PROFILE_TOLERANCE_MM = 0.05
SIDE_FRAME_INSET_MM = 15.0
"""Side frame line: inset from SIDE_PROFILE_YZ_MM, measured to the line's centre."""
SIDE_FRAME_CORNER_R_MM = 6.0
SCORE_WIDTH_MM = 0.4
"""Width of a scored line on the ply (measured): the side triangles stop at the score's inner edge."""
SIDE_TRIANGLE_MM = 15.0
"""Side of a full-size triangle of the side field (equilateral, alternating up / down)."""
SIDE_TRIANGLE_WEB_MM = 5.0
"""Wood between two full-size triangles."""
SIDE_FADE_Y_MM = (10.0, 150.0)
"""Triangle scale is 1 at the first Y (front) and 0 at the second (back), linear in between."""
SIDE_MIN_SCALE = 0.15
"""Smaller triangles are left out."""
SIDE_CSK_DIAMETER_MM = 6.8
"""Hand countersinks on the cup bolt holes (shell boltCskDiameter): the field is cut back to them."""
SIDE_SMALL_HOLE_MM2 = 50.0
"""Panel openings smaller than this are the cup bolt holes (countersunk); larger ones are kept as cut."""
MIN_ENGRAVE_AREA_MM2 = 0.5
INLET_CENTRE_XZ_MM = (435.0, 21.0)
"""Centre of U7's power inlet hole (vent_preview.INLET), in either layout."""
U7_OUTER_Y_MM = 150.0
USB_C_ONLY_U6_HOLES_XY_MM = ((435.0, 122.0), (435.0, 132.0), (394.5, 75.0), (445.5, 75.0))
"""U6 holes used only by the USB-C layout: P7's two M3 screws and the buck converter's two pilots."""
DC_JACK_HOLE_MM = 8.0
"""Typical panel-mount 5.5 x 2.1 jack with an M8 thread."""
DC_JACK_LABEL_GAP_MM = 2.0
"""Wood between the top of the jack hole and the "12V" label."""


class PowerInlet(StrEnum):
    USB_C = "usb-c"
    DC_JACK = "dc-jack"


INLET_LABELS = {PowerInlet.USB_C: "20V", PowerInlet.DC_JACK: "12V"}
COUPON_FINGER_MM = 32.17
COUPON_SLOT_OFFSETS_MM = [-0.2, -0.15, -0.1, -0.05, 0.0, 0.05, 0.1, 0.15, 0.2]
"""Comb slot widths relative to thickness - kerf: a snug slot of drawn width w means kerf = measured thickness - w."""
COUPON_SLOT_DEPTH_MM = 15.0
COUPON_SLOT_PITCH_MM = 14.0

CUT_INNER = "#ff0000"
"""Holes and inner cutouts."""
CUT_OUTLINE = "#00a000"
"""Part outlines: their own Glowforge step, set to run after the inner cuts (order within one colour is random)."""
SCORE = "#0000ff"
ENGRAVE = "#000000"
IGNORE = "#b0b0b0"
LINE_MM = 0.1

C20, S20 = math.cos(math.radians(20)), math.sin(math.radians(20))


@dataclass(frozen=True)
class PanelView:
    label_prefix: str
    outward: tuple[float, float, float]
    up: tuple[float, float, float]
    is_kerf_compensated: bool


PANELS = {
    "U1": PanelView("U1_", (-1, 0, 0), (0, 0, 1), True),
    "U2": PanelView("U2_", (1, 0, 0), (0, 0, 1), True),
    "U3": PanelView("U3_", (0, -1, 0), (0, 0, 1), True),
    "U4": PanelView("U4_", (0, -C20, S20), (0, S20, C20), True),
    "U5": PanelView("U5_", (0, 0, 1), (0, 1, 0), True),
    "U6": PanelView("U6_", (0, 0, -1), (0, 1, 0), True),
    "U7": PanelView("U7_", (0, 1, 0), (0, 0, 1), True),
}


@dataclass(frozen=True)
class Frame:
    """2D drawing frame of a panel seen from outside: u right, v up, both in mm from the world origin."""

    right: np.ndarray
    up: np.ndarray

    def project(self, p) -> tuple[float, float]:
        p = np.asarray(p, dtype=float)
        return float(p @ self.right), float(p @ self.up)


def frame_of(view: PanelView) -> Frame:
    n = np.array(view.outward, float)
    up = np.array(view.up, float)
    return Frame(right=np.cross(up, n), up=up)


def edge_points(edge) -> list[np.ndarray]:
    if edge.geom_type.name == "LINE":
        count = 1
    else:
        radius = edge.radius if edge.geom_type.name == "CIRCLE" else 1.0
        step = 2 * math.acos(max(-1.0, 1 - SAGITTA_MM / radius)) * radius
        count = max(4, math.ceil(edge.length / max(step, 0.05)))
    return [np.array(tuple(edge.position_at(t / count))) for t in range(count + 1)]


def wire_ring(wire, frame: Frame) -> list[tuple[float, float]]:
    """Ordered 2D ring of a closed wire (edges chained head to tail)."""
    pts: list[np.ndarray] = []
    for edge in wire.order_edges():
        seg = edge_points(edge)
        if pts and np.linalg.norm(seg[0] - pts[-1]) > np.linalg.norm(seg[-1] - pts[-1]):
            seg = seg[::-1]
        pts += seg if not pts else seg[1:]
    return [frame.project(p) for p in pts]


def section_polygon(solid, origin: np.ndarray, normal: np.ndarray, frame: Frame) -> Polygon | MultiPolygon:
    faces = solid.intersect(Plane(origin=tuple(origin), z_dir=tuple(normal))).faces()
    if not faces:
        raise RuntimeError("empty section")
    polys = [Polygon(wire_ring(f.outer_wire(), frame), [wire_ring(w, frame) for w in f.inner_wires()]) for f in faces]
    return unary_union([p.buffer(0) for p in polys])


def panel_outline(solid, view: PanelView) -> Polygon | MultiPolygon:
    frame = frame_of(view)
    n = np.array(view.outward, float)
    depths = [np.array((v.X, v.Y, v.Z)) @ n for v in solid.vertices()]
    lo, hi = min(depths), max(depths)
    slices = [section_polygon(solid, n * d, n, frame) for d in (lo + FACE_INSET_MM, (lo + hi) / 2, hi - FACE_INSET_MM)]
    return unary_union(slices)


def traced_rings(layer) -> list[list[list[tuple[float, float]]]]:
    """Ink of an RGBA layer (alpha > 100) traced by potrace: one list of rings (outer first, then holes) per filled
    region, in pixels with y up from the layer's bottom edge."""
    import json

    ink = layer.split()[3].point(lambda a: 0 if a > 100 else 255).convert("1")
    with tempfile.TemporaryDirectory() as tmp:
        bmp = Path(tmp) / "ink.bmp"
        ink.save(bmp)
        out = Path(tmp) / "ink.json"
        subprocess.run(["potrace", "-b", "geojson", "-a", "1.0", "-O", "0.2", "-o", str(out), str(bmp)], check=True)
        gj = json.loads(out.read_text())
    return [feat["geometry"]["coordinates"] for feat in gj["features"]]


def u7_engraving(frame: Frame, power_inlet: PowerInlet, dc_jack_hole_mm: float) -> MultiPolygon:
    """Logo + voltage label (art/back_overlay.decal) traced to filled polygons, in U7's projected frame. The label
    sits above the inlet hole of the chosen layout."""
    import back_overlay as bo
    import engraving2 as eg
    import vent_preview as vp

    bo.DECAL_PX_PER_MM = ENGRAVE_PX_PER_MM
    eg.INLET_LABEL = INLET_LABELS[power_inlet]
    if power_inlet is PowerInlet.DC_JACK:
        eg.INLET_LABEL_GAP_MM = DC_JACK_LABEL_GAP_MM
        vp.INLET = (*INLET_CENTRE_XZ_MM, dc_jack_hole_mm, dc_jack_hole_mm)
    img = bo.decal()
    h = img.size[1]
    polys = []
    for rings in traced_rings(img):
        conv = [[(vp.PANEL_X[1] - x / ENGRAVE_PX_PER_MM, vp.PANEL_Z[1] - (h - y) / ENGRAVE_PX_PER_MM) for x, y in r] for r in rings]
        world = [[frame.project((x, 150.0, z)) for x, z in r] for r in conv]
        polys.append(Polygon(world[0], world[1:]).buffer(0))
    return unary_union(polys)


def screen_face_point(u: float, v: float) -> tuple[float, float, float]:
    """World point of screen-face coordinates (u, v) on U4's outer surface (n = 0)."""
    return (u, S20 * v, U4_FACE_ORIGIN_Z_MM + C20 * v)


def u4_engraving(frame: Frame) -> MultiPolygon:
    """The 'GameKid 2000' wordmark (art/logo_styles.wordmark), U4_LOGO_HEIGHT_MM tall, centred on
    U4_LOGO_CENTRE_UV_MM, traced to filled polygons in U4's projected frame."""
    import logo_styles as ls

    # logo_styles renders at its module-wide resolution; restore it so U7's logo is unaffected.
    default_px_per_mm = ls.PX_PER_MM
    ls.PX_PER_MM = ENGRAVE_PX_PER_MM
    try:
        mark = ls.wordmark()
    finally:
        ls.PX_PER_MM = default_px_per_mm
    w, h = mark.size
    scale = U4_LOGO_HEIGHT_MM / h
    uc, vc = U4_LOGO_CENTRE_UV_MM
    polys = []
    for rings in traced_rings(mark):
        world = [[frame.project(screen_face_point(uc + (x - w / 2) * scale, vc + (y - h / 2) * scale)) for x, y in r] for r in rings]
        polys.append(Polygon(world[0], world[1:]).buffer(0))
    return unary_union(polys)


def triangle_lattice(bounds: tuple[float, float, float, float], side_mm: float, web_mm: float) -> list[Polygon]:
    """Alternating up / down equilateral triangles covering `bounds` (minx, miny, maxx, maxy), each shrunk about its
    centroid so that neighbours are `web_mm` apart. Rows run along x; the lattice is anchored at (0, 0)."""
    h = side_mm * math.sqrt(3) / 2
    inradius = side_mm / (2 * math.sqrt(3))
    k = (inradius - web_mm / 2) / inradius
    minx, miny, maxx, maxy = bounds
    tris = []
    for row in range(math.floor(miny / h) - 1, math.ceil(maxy / h) + 1):
        y = row * h
        shift = side_mm / 2 if row % 2 else 0.0
        for col in range(math.floor((minx - shift) / side_mm) - 1, math.ceil((maxx - shift) / side_mm) + 1):
            x = col * side_mm + shift
            for pts in ([(x, y), (x + side_mm, y), (x + side_mm / 2, y + h)],
                        [(x + side_mm / 2, y + h), (x + side_mm * 1.5, y + h), (x + side_mm, y)]):
                t = Polygon(pts)
                tris.append(affinity.scale(t, k, k, origin=t.centroid))
    return tris


@dataclass(frozen=True)
class PanelMarks:
    """What a panel gets on its outer face besides the cut: filled engraving and scored lines (polygon rings)."""

    engrave: Polygon | MultiPolygon | None = None
    score: Polygon | MultiPolygon | None = None


def side_pattern_yz(outline_yz: Polygon) -> PanelMarks:
    """Side panel marks in (Y, Z) mm: the scored frame line (SIDE_FRAME_*, the ring of `score`) inset from the side
    profile's edges, and the engraved triangle field inside it, graded along Y (SIDE_FADE_Y_MM), clipped at the
    score's inner edge, the panel openings and the bolt countersinks. `outline_yz` is the panel as cut (finger
    notches and openings included)."""
    edges = Polygon(SIDE_PROFILE_YZ_MM)
    if not edges.buffer(SIDE_PROFILE_TOLERANCE_MM).contains(outline_yz) or \
            outline_yz.buffer(SIDE_PROFILE_TOLERANCE_MM).exterior.distance(edges.exterior) > 0:
        raise RuntimeError("side panel outline does not match SIDE_PROFILE_YZ_MM")
    r = SIDE_FRAME_CORNER_R_MM
    centre_line = edges.buffer(-SIDE_FRAME_INSET_MM, join_style=2).buffer(-r).buffer(r)
    field = centre_line.buffer(-SCORE_WIDTH_MM / 2)
    for ring in outline_yz.interiors:
        hole = Polygon(ring)
        cut = hole.centroid.buffer(SIDE_CSK_DIAMETER_MM / 2) if hole.area < SIDE_SMALL_HOLE_MM2 else hole
        field = field.difference(cut)
    y_full, y_zero = SIDE_FADE_Y_MM
    tris = []
    for t in triangle_lattice(field.bounds, SIDE_TRIANGLE_MM, SIDE_TRIANGLE_WEB_MM):
        scale = min(1.0, (t.centroid.x - y_zero) / (y_full - y_zero))
        if scale < SIDE_MIN_SCALE:
            continue
        g = affinity.scale(t, scale, scale, origin=t.centroid).intersection(field)
        if g.area > MIN_ENGRAVE_AREA_MM2:
            tris.append(g)
    return PanelMarks(engrave=unary_union(tris), score=centre_line)


def side_marks(frame: Frame, outline: Polygon) -> PanelMarks:
    """side_pattern_yz for a side panel (U1 / U2) whose drawing frame runs along +-Y: x = Y * frame.right[1]."""
    sign = float(frame.right[1])
    if abs(abs(sign) - 1) > 1e-9:
        raise RuntimeError("side marks need a panel whose drawing x runs along Y")
    to_yz = lambda g: affinity.scale(g, xfact=sign, yfact=1, origin=(0, 0))
    marks = side_pattern_yz(to_yz(outline))
    return PanelMarks(engrave=to_yz(marks.engrave), score=to_yz(marks.score))


def panel_marks(power_inlet: PowerInlet, dc_jack_hole_mm: float) -> dict:
    """Panels with marks on their outer face: (drawing frame, panel outline as modelled) -> PanelMarks."""
    return {
        "U7": lambda frame, outline: PanelMarks(engrave=u7_engraving(frame, power_inlet, dc_jack_hole_mm)),
        "U4": lambda frame, outline: PanelMarks(engrave=u4_engraving(frame)),
        "U1": side_marks,
        "U2": side_marks,
    }


def fill_opening(outline: Polygon | MultiPolygon, point: tuple[float, float]) -> Polygon | MultiPolygon:
    """The outline with the one opening that contains `point` (drawing frame) filled in."""
    polygons = list(getattr(outline, "geoms", [outline]))
    filled, hits = [], 0
    for poly in polygons:
        keep = [ring for ring in poly.interiors if not Polygon(ring).contains(Point(point))]
        hits += len(poly.interiors) - len(keep)
        filled.append(Polygon(poly.exterior, keep))
    if hits != 1:
        raise RuntimeError(f"{hits} openings contain {point}")
    return unary_union(filled)


def dc_jack_layout(name: str, outline, frame: Frame, dc_jack_hole_mm: float):
    """Turns a panel outline from the USB-C layout into the DC-jack one (see the module docstring)."""
    if name == "U7":
        centre = frame.project((INLET_CENTRE_XZ_MM[0], U7_OUTER_Y_MM, INLET_CENTRE_XZ_MM[1]))
        return fill_opening(outline, centre).difference(Point(centre).buffer(dc_jack_hole_mm / 2, quad_segs=64))
    if name == "U6":
        for x, y in USB_C_ONLY_U6_HOLES_XY_MM:
            outline = fill_opening(outline, frame.project((x, y, 0.0)))
    return outline


# ----------------------------------------------------------------------------- SVG
def ring_d(coords) -> str:
    pts = list(coords)
    return "M" + " L".join(f"{x:.3f},{y:.3f}" for x, y in pts[:-1]) + " Z"


def poly_d(geom) -> str:
    parts = []
    for p in getattr(geom, "geoms", [geom]):
        parts.append(ring_d(p.exterior.coords))
        parts += [ring_d(r.coords) for r in p.interiors]
    return " ".join(parts)


class Board:
    def __init__(self, name: str, title: str):
        self.name, self.title = name, title
        self.items: list[str] = []

    def cut(self, geom) -> None:
        """Cuts each polygon: its exterior in CUT_OUTLINE, its holes in CUT_INNER."""
        for p in getattr(geom, "geoms", [geom]):
            self.stroke(p.exterior, CUT_OUTLINE)
            for ring in p.interiors:
                self.stroke(ring, CUT_INNER)

    def score(self, geom) -> None:
        for p in getattr(geom, "geoms", [geom]):
            for ring in [p.exterior, *p.interiors]:
                self.stroke(ring, SCORE)

    def stroke(self, ring, colour: str) -> None:
        self.items.append(f'<path d="{ring_d(ring.coords)}" fill="none" stroke="{colour}" stroke-width="{LINE_MM}"/>')

    def engrave(self, geom) -> None:
        self.items.append(f'<path d="{poly_d(geom)}" fill="{ENGRAVE}" fill-rule="evenodd" stroke="none"/>')

    def raw(self, xml: str) -> None:
        self.items.append(xml)

    def write(self, out_dir: Path, thickness_mm: float) -> Path:
        """Writes NAME.laser.svg; thickness_mm is the sheet's, for previews (data-laser-thickness)."""
        path = out_dir / f"{self.name}.laser.svg"
        outline = f'<rect x="0" y="0" width="{BOARD_W_MM}" height="{BOARD_H_MM}" fill="none" stroke="{IGNORE}" stroke-width="{LINE_MM}"/>'
        body = "\n  ".join([outline, *self.items])
        path.write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{BOARD_W_MM}mm" height="{BOARD_H_MM}mm" '
            f'viewBox="0 0 {BOARD_W_MM} {BOARD_H_MM}" data-laser-thickness="{thickness_mm:g}">\n  <title>{self.title}</title>\n  {body}\n</svg>\n'
        )
        return path


def to_svg(geom, dx: float, dy: float, height: float):
    """Drawing frame (v up, origin at the geometry's lower-left) -> board SVG (y down), placed at (dx, dy) top-left."""
    flipped = affinity.scale(geom, xfact=1, yfact=-1, origin=(0, 0))
    return affinity.translate(flipped, dx, dy + height)


@dataclass
class Placed:
    geom: Polygon | MultiPolygon
    width: float
    height: float
    engraving: MultiPolygon | None = None
    score: Polygon | MultiPolygon | None = None


def normalise(geom, engraving=None, score=None) -> Placed:
    minx, miny, maxx, maxy = geom.bounds
    shift = lambda g: affinity.translate(g, -minx, -miny) if g is not None else None
    return Placed(shift(geom), maxx - minx, maxy - miny, shift(engraving), shift(score))


def place(board: Board, part: Placed, x: float, y: float) -> None:
    board.cut(to_svg(part.geom, x, y, part.height))
    if part.engraving is not None:
        board.engrave(to_svg(part.engraving, x, y, part.height))
    if part.score is not None:
        board.score(to_svg(part.score, x, y, part.height))


def stack_y(heights: list[float]) -> list[float]:
    """Top y of each part in a vertical stack centred across the board."""
    total = sum(heights) + GAP_MM * (len(heights) - 1)
    if total > CUT_AREA_H_MM:
        raise RuntimeError(f"stack {total:.1f} mm is deeper than the cut area {CUT_AREA_H_MM}")
    y = (BOARD_H_MM - total) / 2
    out = []
    for h in heights:
        out.append(y)
        y += h + GAP_MM
    return out


def embed_svg(board: Board, path: Path, x: float, y: float) -> tuple[float, float]:
    """Copy another generator's SVG (mm viewBox, EMBED_MARGIN_MM margin) into the board with its top-left corner at
    (x, y); returns its drawn size."""
    tree = ElementTree.parse(path)
    root = tree.getroot()
    _, _, w, h = (float(v) for v in root.get("viewBox").split())
    ns = "{http://www.w3.org/2000/svg}"
    inner = []
    for el in root:
        if el.tag in (ns + "title", ns + "desc"):
            continue
        xml = ElementTree.tostring(el, encoding="unicode").replace("ns0:", "").replace(' xmlns:ns0="http://www.w3.org/2000/svg"', "")
        inner.append(xml)
    board.raw(f'<g transform="translate({x:.3f},{y:.3f})">' + "".join(inner) + "</g>")
    return w, h


# ----------------------------------------------------------------------------- coupon
def coupon(kerf_mm: float, thickness_mm: float) -> tuple[list[Placed], list[tuple[float, float, str]]]:
    """Slot comb (drawn widths, uncompensated) + a 3-finger corner pair cut exactly like the panels."""
    slots_mm = [thickness_mm - kerf_mm + offset for offset in COUPON_SLOT_OFFSETS_MM]
    n = len(slots_mm)
    comb_w = COUPON_SLOT_PITCH_MM * (n + 1)
    comb_h = 32.0
    comb = box(0, 0, comb_w, comb_h)
    labels = []
    for i, w in enumerate(slots_mm):
        cx = COUPON_SLOT_PITCH_MM * (i + 1)
        comb = comb.difference(box(cx - w / 2, comb_h - COUPON_SLOT_DEPTH_MM, cx + w / 2, comb_h + 1))
        labels.append((cx, comb_h - COUPON_SLOT_DEPTH_MM - 5, f"{w:.2f}"))
    plate_w = 3 * COUPON_FINGER_MM
    plate_h = 50.0
    a = box(0, 0, plate_w, plate_h)
    b = box(0, 0, plate_w, plate_h)
    for i in range(3):
        x0, x1 = i * COUPON_FINGER_MM, (i + 1) * COUPON_FINGER_MM
        tab = box(x0, plate_h, x1, plate_h + thickness_mm)
        if i % 2 == 0:
            a = a.union(tab)
        else:
            b = b.union(tab)
    a = a.buffer(kerf_mm / 2, join_style=2)
    b = b.buffer(kerf_mm / 2, join_style=2)
    return [normalise(comb), normalise(a), normalise(b)], labels


def text_paths(text: str, x: float, y: float, size_mm: float) -> str:
    """Scored label as single-stroke-free outline paths (Glowforge needs text as paths): tiny seven-segment digits."""
    seg = {
        "0": "abcdef", "1": "bc", "2": "abged", "3": "abgcd", "4": "fgbc", "5": "afgcd", "6": "afgcde", "7": "abc",
        "8": "abcdefg", "9": "abcdfg", ".": "p",
    }
    w, h = size_mm * 0.55, size_mm
    out = []
    cx = x - (len(text) * (w + size_mm * 0.3)) / 2
    for ch in text:
        lines = {
            "a": ((0, 0), (w, 0)), "b": ((w, 0), (w, h / 2)), "c": ((w, h / 2), (w, h)), "d": ((0, h), (w, h)),
            "e": ((0, h / 2), (0, h)), "f": ((0, 0), (0, h / 2)), "g": ((0, h / 2), (w, h / 2)),
            "p": ((w / 2 - 0.2, h), (w / 2 + 0.2, h)),
        }
        for s in seg[ch]:
            (x0, y0), (x1, y1) = lines[s]
            out.append(f"M{cx + x0:.2f},{y + y0:.2f} L{cx + x1:.2f},{y + y1:.2f}")
        cx += (w if ch != "." else w * 0.6) + size_mm * 0.3
    return f'<path d="{" ".join(out)}" fill="none" stroke="{SCORE}" stroke-width="{LINE_MM}"/>'


# ----------------------------------------------------------------------------- main
def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("step", type=Path)
    ap.add_argument("out_dir", type=Path)
    ap.add_argument("--kerf-mm", type=float, default=0.75)
    ap.add_argument("--thickness-mm", type=float, default=5.1, help="measured sheet thickness: the coupon (finger depth, slot comb range) and previews; the panels use the model's t")
    ap.add_argument("--power-inlet", type=PowerInlet, choices=list(PowerInlet), default=PowerInlet.USB_C)
    ap.add_argument("--dc-jack-hole-mm", type=float, default=DC_JACK_HOLE_MM,
                    help="U7 hole for the jack's thread (dc-jack layout)")
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    marks_of = panel_marks(args.power_inlet, args.dc_jack_hole_mm)

    shapes = {step_label(ch): ch for ch in import_step(str(args.step)).children}
    parts: dict[str, Placed] = {}
    for name, view in PANELS.items():
        hits = [s for label, s in shapes.items() if label.startswith(view.label_prefix)]
        if len(hits) != 1:
            raise RuntimeError(f"{name}: {len(hits)} bodies labelled {view.label_prefix}*")
        frame = frame_of(view)
        outline = panel_outline(hits[0], view)
        if args.power_inlet is PowerInlet.DC_JACK:
            outline = dc_jack_layout(name, outline, frame, args.dc_jack_hole_mm)
        marks = marks_of[name](frame, outline) if name in marks_of else PanelMarks()
        if view.is_kerf_compensated:
            outline = outline.buffer(args.kerf_mm / 2, join_style=2)
        engraving = marks.engrave
        if engraving is not None:
            clipped = engraving.intersection(outline)
            if engraving.area - clipped.area > ENGRAVING_CLIP_TOLERANCE_MM2:
                raise RuntimeError(f"{name}: engraving runs off the panel or into an opening")
            engraving = clipped
        if marks.score is not None and not outline.contains(marks.score.exterior):
            raise RuntimeError(f"{name}: score line runs off the panel or into an opening")
        parts[name] = normalise(outline, engraving, marks.score)
        p = parts[name]
        holes = sum(len(g.interiors) for g in getattr(p.geom, "geoms", [p.geom]))
        print(f"{name}: {p.width:.2f} x {p.height:.2f} mm, {holes} openings")

    boards = []
    inlet_label = INLET_LABELS[args.power_inlet]
    b = Board("board1_U7_back", f"Board 1: U7 back panel (outer face up; engrave = logo + {inlet_label})")
    (y,) = stack_y([parts["U7"].height])
    place(b, parts["U7"], (BOARD_W_MM - parts["U7"].width) / 2, y)
    boards.append(b)

    for idx, (top, bottom, title) in enumerate([("U4", "U5", "U4 screen face (engrave = wordmark) + U5 top"), ("U6", "U3", "U6 bottom + U3 front")], start=2):
        b = Board(f"board{idx}_{top}_{bottom}", f"Board {idx}: {title} (outer faces up)")
        ys = stack_y([parts[top].height, parts[bottom].height])
        for name, y in zip((top, bottom), ys):
            place(b, parts[name], (BOARD_W_MM - parts[name].width) / 2, y)
        boards.append(b)

    b = Board("board4_U1_U2", "Board 4: U1 left side + U2 right side (outer faces up; score = frame line, engrave = triangles)")
    (y,) = stack_y([max(parts["U1"].height, parts["U2"].height)])
    x = 5.0
    for name in ("U1", "U2"):
        place(b, parts[name], x, y)
        x += parts[name].width + GAP_MM
    boards.append(b)

    b = Board("board5_S1_coupon", "Board 5: fit coupon (cut it first) + S1 PinSim bottom (underside up, see pinsim_bottom.laser.svg)")
    s1_w, s1_h = embed_svg(b, EXPORTS / "pinsim_bottom.laser.svg", 0, 0)
    s1_y = CUT_AREA_Y0_MM - EMBED_MARGIN_MM
    b.items[-1] = b.items[-1].replace("translate(0.000,0.000)", f"translate({(BOARD_W_MM - s1_w) / 2:.3f},{s1_y:.3f})")
    pieces, labels = coupon(args.kerf_mm, args.thickness_mm)
    comb = pieces[0]
    y0 = s1_y + s1_h - EMBED_MARGIN_MM + GAP_MM
    if y0 + max(piece.height for piece in pieces) > CUT_AREA_Y0_MM + CUT_AREA_H_MM:
        raise RuntimeError("the coupon does not fit under S1")
    x = (BOARD_W_MM - sum(piece.width for piece in pieces) - GAP_MM * (len(pieces) - 1)) / 2
    for cx, cy, text in labels:
        b.raw(text_paths(text, x + cx, y0 + comb.height - cy - 2.5, 3.0))
    for piece in pieces:
        place(b, piece, x, y0)
        x += piece.width + GAP_MM
    boards.append(b)

    for b in boards:
        print("wrote", b.write(args.out_dir, thickness_mm=args.thickness_mm))


if __name__ == "__main__":
    main()
