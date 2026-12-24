"""P17: the GameKid 2000 cartridge slot pocket (bezel + sleeve + reader mount), epoxied onto the top panel U5.

Built as a solid (STEP) in cabinet coordinates (mm): X across, Y front to back, Z up. The pocket drops into the
hand-cut slot from above and its bezel is glued to the panel's top face. Under the bezel, a flat rim at the outer edge
sits on the wood and stays dry; inside it, a recessed glue band with grooves takes the epoxy and sends any excess
inward, into the hole, never out onto the panel.

The NFC reader is screwed by its four corner holes onto short posts on the sleeve's back
wall, from inside the cabinet once P17 is glued in. The board (sold as a TMS512 "MiniCopy", PN532 behind a CH340
USB serial port) is mounted bare, without its acrylic covers: it reads a tag through its flat back at 25 mm.

Run from this directory:
    uv run -q --python 3.12 --with build123d --with shapely --with fonttools python slot_pocket.py OUT_DIR \
        [--print-dir DIR]
"""

from __future__ import annotations

import argparse
import json
import math
from collections.abc import Iterator
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from build123d import (
    Align, Box, Circle, Compound, Face, Kind, Mode, Plane, Pos, Rot, SlotCenterToCenter, Solid, Text, Vector, Wire,
    export_step, export_stl, extrude, loft, mirror, offset,
)
from build123d import Polygon as Polygon2D
from shapely.geometry import LineString, MultiPolygon, Point, Polygon, box
from shapely.geometry.base import BaseGeometry
from shapely.ops import polygonize, unary_union

import p16_cartridge as p16
from cartridge import FONT_PATH, INSERT_MM, STICKER_CENTRE_ABOVE_BOTTOM_MM
from slot_template import BIT_MM, HOLE_FROM_BACK_MM, HOLE_SPACING_MM, PANEL_W_MM

# Cabinet (build B) around the slot.
PANEL_TOP_Z = 267.4
PANEL_T_MM = 5.1
PANEL_UNDER_Z = PANEL_TOP_Z - PANEL_T_MM
PANEL_FRONT_Y, PANEL_BACK_Y = 61.6, 150.0
CLEAT_FRONT_Y = 132.8  # cleat under the panel's back edge, Z 250.3..262.3
# The top back cleat is in 2 pieces, with this gap behind the reader: a driver reaches its top screws.
TOP_CLEAT_GAP_X = (214.3, 278.3)
DRIVER_ROOM_MM = 8.0  # from a screw's axis to the cleat, for the driver's shaft
SLOT_X = PANEL_W_MM / 2
SLOT_Y = PANEL_BACK_Y - HOLE_FROM_BACK_MM
HOLE_WANDER_MM = 3.0  # how far the hand-cut straight edges may stray

# Pocket.
BEZEL_T_MM = 4.0
BEZEL_OVERLAP_MM = 8.0  # beyond the nominal hole
BEZEL_EDGE_CHAMFER_MM = 0.8
LEAD_IN_MM = 2.5
SLOT_CLEARANCE_MM = 0.6
WALL_MM = 1.6
TOP_Z = PANEL_TOP_Z + BEZEL_T_MM
FLOOR_FLAT_MM = 1.0  # width of the flat strip where the outer V of the bottom ends
MARK_DEPTH_MM = 0.4

# Glue face (the bezel's underside).
DRY_RIM_MM = 2.0  # flat ring at the bezel's outer edge, on the wood, kept free of glue
GLUE_RECESS_MM = 0.3  # glue band below the rim: the glue line's thickness
GROOVE_W_MM, GROOVE_DEPTH_MM, GROOVE_PITCH_MM = 2.0, 0.6, 8.0  # below the glue band, open toward the hole

# Reader board, measured 2026-12-17: long side along X, USB-C at the +X end, flat back toward the posts.
READER_LENGTH_MM = 53.0
READER_HEIGHT_MM = 38.0
READER_T_MM = 1.6
READER_HOLE_DIA_MM = 2.2  # M2
READER_HOLE_INSET_MM = 3.0  # hole centres from the board's edges: 47 x 32 apart
READER_ANTENNA_OFFSET_MM = 5.0  # antenna loop centre from the board centre, away from the USB-C end (loop 2..41 from
# the far end)
READER_PARTS_MM = 3.3  # tallest part on the front: the USB-C receptacle
USB_PLUG_T_MM = 7.0  # cable plug's overmould, centred on the receptacle
USB_PORT_W_MM = 8.9
USB_PORT_DEPTH_MM = 7.5
USB_PORT_OVERHANG_MM = 1.0  # the receptacle sticks out past the board's edge

# Posts for the reader's own M2 screws (~6 long, an M2 nut under each head as a spacer), which cut their thread in the
# pilots. Their height is what the panel hole lets through; the pilot goes 1 mm into the wall, which leaves 0.6
# between it and the cartridge's channel.
POST_H_MM = 3.0
POST_DIA_MM = 5.0
PILOT_DIA_MM = 1.6  # 1.8 if the screws turn out to be ST2.2
PILOT_DEPTH_MM = POST_H_MM + 1.0
PILOT_LEAD_IN_MM = 0.5  # 45 degrees: the mouth is the pilot + 1.0

DRAFT_EPSILON_MM = 0.003  # gap left on either side of a topology change of a shrinking outline


@dataclass
class Slot:
    """What the pocket is built from: faces in the (X, Y) plane at Z 0 unless said otherwise."""

    opening: Face  # the cavity: the cartridge's section plus clearance
    sleeve: Face  # the cavity plus its wall
    hole: Face  # nominal panel hole
    seat_depth_mm: float  # below TOP_Z: where the hopper starts
    inradius_mm: float  # of the opening: the hopper closes this far below its start
    cartridges: list[Solid]  # each print pose's cartridge, seated


@dataclass(frozen=True)
class Check:
    name: str
    value: float
    limit: float

    @property
    def is_ok(self) -> bool:
        return self.value >= self.limit


# ----------------------------------------------------------------------------- 2D <-> 3D helpers
def face_of(shape: Face | Compound) -> Face:
    faces = shape.faces()
    if len(faces) != 1:
        raise ValueError(f"expected one face, got {len(faces)}")
    return faces[0]


def upward(face: Face) -> Face:
    """face with its normal toward +Z (a face in the (X, Y) plane), so that extrusions and lofts go the right way."""
    return face if face.normal_at().Z > 0 else Face(face.wrapped.Reversed())


def grown(face: Face, by: float) -> Face:
    """face offset outward by `by` (inward if negative); round corners grow or shrink, and vanish when they reach 0."""
    return face if by == 0 else upward(face_of(offset(face, amount=by, kind=Kind.ARC)))


def prism(face: Face, z0: float, z1: float) -> Solid:
    return Pos(0, 0, z0) * extrude(face, amount=z1 - z0)


def at_z(face: Face, z: float) -> Face:
    return Pos(0, 0, z) * face


def edge_count(face: Face, inset: float) -> int:
    try:
        return len(grown(face, -inset).edges())
    except (ValueError, RuntimeError):  # nothing left: OCC fails or returns no face
        return 0


def topology_changes(face: Face, depth: float, step: float = 0.05) -> list[float]:
    """Insets (up to `depth`) at which the shrinking outline loses an edge: a round corner or a side vanishing."""
    changes, count, inset = [], edge_count(face, 0), step
    while inset < depth:
        current = edge_count(face, inset)
        if current != count:
            low, high = inset - step, inset
            while high - low > 0.001:
                middle = (low + high) / 2
                low, high = (middle, high) if edge_count(face, middle) == count else (low, middle)
            changes.append(high)
            count = current
        inset += step
    return changes


def shrinking(face: Face, z_top: float, depth: float) -> Solid:
    """The outline at z_top shrinking at 45 degrees as it goes down, for `depth`: a hip roof upside down. Ruled lofts
    between the shrunk outlines, one per stretch where the outline keeps its edges, overlapped across the changes."""
    insets = [0.0, *topology_changes(face, depth), depth]
    pieces = []
    for i, (top, bottom) in enumerate(zip(insets, insets[1:], strict=False)):
        top += DRAFT_EPSILON_MM if i else 0.0
        bottom -= DRAFT_EPSILON_MM if bottom < depth else 0.0
        upper, lower = grown(face, -top), grown(face, -bottom)
        pieces.append(loft([at_z(upper, z_top - top), at_z(lower, z_top - bottom)], ruled=True))
        if i:  # across the change: the next outline, a little higher, inside the previous stretch
            pieces.append(prism(upper, z_top - top, z_top - top + 3 * DRAFT_EPSILON_MM))
    return fuse(pieces)


def fuse(solids: list[Solid]) -> Solid:
    result = solids[0]
    for solid in solids[1:]:
        result = result + solid
    return result


def to_polygon(face: Face, samples_per_edge: int = 48) -> Polygon:
    """face's outline as a shapely polygon (X, Y), holes ignored: for distances in the checks."""
    points = []
    for edge in face.outer_wire().order_edges():
        points += [(p.X, p.Y) for p in (edge @ (i / samples_per_edge) for i in range(samples_per_edge))]
    return Polygon(points).buffer(0)


def from_polygons(geom: BaseGeometry) -> list[Face]:
    """shapely polygons (X, Y) as faces at Z 0 (straight segments), wound counter-clockwise."""
    polys = geom.geoms if isinstance(geom, MultiPolygon) else [geom]
    faces = []
    for poly in polys:
        outer = Wire.make_polygon([(x, y) for x, y in poly.exterior.coords[:-1]])
        holes = [Wire.make_polygon([(x, y) for x, y in ring.coords[:-1]]) for ring in poly.interiors]
        faces.append(upward(Face(outer, holes)))
    return faces


# ----------------------------------------------------------------------------- slot
def in_cabinet(shape, z_bottom: float):
    """A P16 model-axes shape (x across, y up, z = thickness, back at 0) in the slot: centred on it, the flat back
    toward the reader at high Y, its bottom at z_bottom."""
    return Pos(SLOT_X - p16.W_MM / 2, SLOT_Y + p16.T_MM / 2, z_bottom) * (Rot(90, 0, 0) * shape)


def seat_depth(cartridge: Solid, opening: Polygon) -> float:
    """Depth below TOP_Z at which a 45 degree hopper (the opening shrunk 1 per 1 of depth) must start so that the
    cartridge (model axes) comes to rest INSERT_MM deep."""
    heights = np.arange(0.05, 6.0, 0.1)
    depths = []
    for h, sections in zip(heights, mesh_sections(cartridge, heights), strict=True):
        inset = min(opening.exterior.distance(section) for section in sections)
        depths.append(INSERT_MM - h - inset)  # the hopper may start no higher than this for the slice at h to pass
    return max(depths)


def mesh_sections(part: Solid, heights: np.ndarray) -> Iterator[list[Polygon]]:
    """part's sections at the heights (model y), in cabinet (X, Y), from a 0.005 mm tessellation: OCC's own section
    drops a tiny edge at some heights of P16, which leaves the outline open."""
    vertices, triangles = part.tessellate(0.005, 0.05)
    v = np.array([(p.X, p.Y, p.Z) for p in vertices])
    t = np.array(triangles)
    for h in heights:
        d = v[:, 1] - (h + 1e-7)
        segments = []
        for tri in t[(np.sign(d[t]).min(axis=1) < 0) & (np.sign(d[t]).max(axis=1) > 0)]:
            points = []
            for a, b in ((tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])):
                if d[a] * d[b] < 0:
                    # Faces carry their own copies of an edge's vertices: order the ends by position, not index, so
                    # that the edge gives the same point in the triangles of both its faces.
                    if tuple(v[a]) > tuple(v[b]):
                        a, b = b, a
                    k = d[a] / (d[a] - d[b])
                    x, z = v[a, 0] + k * (v[b, 0] - v[a, 0]), v[a, 2] + k * (v[b, 2] - v[a, 2])
                    points.append((SLOT_X - p16.W_MM / 2 + x, SLOT_Y + p16.T_MM / 2 - z))
            segments.append(LineString(points))
        yield list(polygonize(unary_union(segments)))


def inradius(face: Face) -> float:
    low, high = 0.0, 50.0
    while high - low > 0.001:
        middle = (low + high) / 2
        low, high = (middle, high) if edge_count(face, middle) else (low, middle)
    return low


def slot() -> Slot:
    """The pocket fits the cartridge printed in either pose."""
    opening = grown(upward(face_of(in_cabinet(p16.slot_section(), 0))), SLOT_CLEARANCE_MM)
    cartridges = [p16.cartridge(pose) for pose in p16.PrintPose]
    depth = max(seat_depth(c, to_polygon(opening)) for c in cartridges)  # the other pose sinks a little deeper
    hole = upward(Pos(SLOT_X, SLOT_Y) * face_of(SlotCenterToCenter(HOLE_SPACING_MM, BIT_MM)))
    return Slot(opening, grown(opening, WALL_MM), hole, depth, inradius(opening),
                [in_cabinet(c, TOP_Z - INSERT_MM) for c in cartridges])


# ----------------------------------------------------------------------------- pocket
def hopper(s: Slot) -> Solid:
    """The cavity's bottom: the opening shrinking at 45 degrees until it closes. The pocket prints bezel down, so
    these slopes are its 45 degree overhangs, and the cartridge's bottom edges come to rest on them."""
    return shrinking(s.opening, TOP_Z - s.seat_depth_mm, s.inradius_mm - 0.05)


def cavity(s: Slot) -> Solid:
    z_start = TOP_Z - s.seat_depth_mm
    mouth = grown(s.opening, LEAD_IN_MM)
    lead_in = loft([at_z(s.opening, TOP_Z - LEAD_IN_MM), at_z(mouth, TOP_Z)], ruled=True)
    return prism(s.opening, z_start - 0.01, TOP_Z + 1) + lead_in + prism(mouth, TOP_Z - 0.01, TOP_Z + 1) + hopper(s)


def reader_centre_z() -> float:
    return TOP_Z - INSERT_MM + STICKER_CENTRE_ABOVE_BOTTOM_MM


@dataclass(frozen=True)
class Reader:
    """Where the board sits: its centre (X, Z) and the plane of its back (Y)."""

    centre_x: float
    centre_z: float
    back_y: float

    @property
    def holes(self) -> list[tuple[float, float]]:
        """Hole centres (X, Z)."""
        dx = READER_LENGTH_MM / 2 - READER_HOLE_INSET_MM
        dz = READER_HEIGHT_MM / 2 - READER_HOLE_INSET_MM
        return [(self.centre_x + sx * dx, self.centre_z + sz * dz) for sx in (-1, 1) for sz in (-1, 1)]

    @property
    def front_y(self) -> float:
        return self.back_y + READER_T_MM


def back_wall_y(s: Slot) -> float:
    return s.sleeve.bounding_box().max.Y


def reader(s: Slot) -> Reader:
    """The antenna loop's centre faces the sticker's; the board stands POST_H_MM off the back wall."""
    return Reader(SLOT_X + READER_ANTENNA_OFFSET_MM, reader_centre_z(), back_wall_y(s) + POST_H_MM)


def off_back_wall(face: Face, s: Slot, y0: float, y1: float) -> Solid:
    """A face drawn in the (X, Z) plane (as X, Y at Z 0), extruded along Y from y0 to y1 off the back wall."""
    return Pos(0, back_wall_y(s) + y0, 0) * (Rot(90, 0, 0) * Pos(0, 0, -(y1 - y0)) * extrude(face, amount=y1 - y0))


def circle(cx: float, cy: float, r: float) -> Face:
    return upward(face_of(Pos(cx, cy) * Circle(r)))


def hole_section(cx: float, cy: float, r: float) -> Face:
    """A pilot hole's section: a flat-topped teardrop pointing toward -y, which is up in the print (P17 prints
    upside down)."""
    return upward(face_of(Pos(cx, cy) * Rot(0, 0, 180) * p16.flat_teardrop(r)))


def posts(s: Slot) -> Solid:
    """The board's standoffs: each is the convex hull of a round post and a copy slanted 45 degrees toward its upper
    side.

    P17 prints bezel down, so a post's upper side in the cabinet is its underside in the print, and the post sticks
    out sideways from a vertical wall. The slanted copy is the post's end circle swept back to the wall while rising
    by the post's height; a triangle as wide as the post fills the gap between the two, so the sides are flat. No
    surface faces down more steeply than 45 degrees, and the straight post keeps the full screw length around the
    pilot hole."""
    r = POST_DIA_MM / 2
    wall_y = back_wall_y(s)
    sweep_mm = POST_H_MM + 0.1
    pieces = []
    for x, z in reader(s).holes:
        pieces.append(off_back_wall(circle(x, z, r), s, -0.1, POST_H_MM))
        end = Pos(0, wall_y + POST_H_MM, 0) * (Rot(90, 0, 0) * circle(x, z, r))
        pieces.append(Solid.extrude(end, Vector(0, -sweep_mm, sweep_mm)))
        # (Y, Z) side view of the web between them, extruded across the post's width.
        web = Polygon2D((wall_y - 0.1, z), (wall_y + POST_H_MM, z), (wall_y - 0.1, z + sweep_mm), align=None)  # CCW
        pieces.append(Pos(x - r, 0, 0) * (Rot(0, 90, 0) * Rot(0, 0, 90) * extrude(upward(face_of(web)), amount=2 * r)))
    return fuse(pieces)


def pilot_holes(s: Slot) -> Solid:
    """Blind pilot holes from the posts' ends into the back wall, with a 45 degree lead-in at the mouth."""
    r = PILOT_DIA_MM / 2
    wall_y = back_wall_y(s)
    pieces = []
    for x, z in reader(s).holes:
        pieces.append(off_back_wall(hole_section(x, z, r), s, POST_H_MM - PILOT_DEPTH_MM, POST_H_MM + 1))
        mouth, inner = (Pos(0, wall_y + y, 0) * (Rot(90, 0, 0) * hole_section(x, z, radius))
                        for y, radius in ((POST_H_MM, r + PILOT_LEAD_IN_MM), (POST_H_MM - PILOT_LEAD_IN_MM, r)))
        pieces.append(loft([mouth, inner], ruled=True))
    return fuse(pieces)


def reader_bottom_z(s: Slot) -> float:
    """Lowest point of the reader and its posts."""
    lowest_post = min(z for _, z in reader(s).holes) - POST_DIA_MM / 2
    return min(reader_centre_z() - READER_HEIGHT_MM / 2, lowest_post)


def sleeve_body(s: Slot) -> Solid:
    """The sleeve's outside: straight walls, then a 45 degree V that follows the hopper at a wall's thickness or
    more. The V starts below the reader, so that the posts stand on the straight back wall."""
    z_start = TOP_Z - s.seat_depth_mm
    z_parallel = z_start + WALL_MM - WALL_MM * math.sqrt(2)  # outer V at exactly WALL_MM from the hopper
    z_v = min(z_parallel, reader_bottom_z(s) - 0.5)
    last = s.inradius_mm + WALL_MM - FLOOR_FLAT_MM / 2
    return prism(s.sleeve, z_v, PANEL_TOP_Z + 0.1) + shrinking(s.sleeve, z_v, last)


def rectangle(x0: float, y0: float, x1: float, y1: float) -> Face:
    return from_polygons(box(x0, y0, x1, y1))[0]


def bezel(s: Slot) -> Solid:
    """The plate on the panel, its glue band and grooves cut into the underside."""
    rim = grown(s.hole, BEZEL_OVERLAP_MM)
    top = grown(rim, -BEZEL_EDGE_CHAMFER_MM)
    plate = prism(rim, PANEL_TOP_Z, TOP_Z - BEZEL_EDGE_CHAMFER_MM) + loft(
        [at_z(rim, TOP_Z - BEZEL_EDGE_CHAMFER_MM), at_z(top, TOP_Z)], ruled=True)
    band = grown(rim, -DRY_RIM_MM) - s.sleeve
    b = rim.bounding_box()
    xs = np.arange(SLOT_X - b.size.X / 2, b.max.X, GROOVE_PITCH_MM)
    grooves = [f for x in xs for f in (band & rectangle(x - GROOVE_W_MM / 2, b.min.Y, x + GROOVE_W_MM / 2,
                                                        b.max.Y)).faces()]
    band_cut = fuse([prism(f, PANEL_TOP_Z - 1, PANEL_TOP_Z + GLUE_RECESS_MM) for f in band.faces()])
    groove_cut = fuse([prism(f, PANEL_TOP_Z - 1, PANEL_TOP_Z + GLUE_RECESS_MM + GROOVE_DEPTH_MM) for f in grooves])
    return plate - band_cut - groove_cut


def part_mark(s: Slot) -> Solid:
    """"P17" debossed into the back wall beside the reader, reading correctly from behind (from the U7 opening)."""
    cx, cz, size = SLOT_X + 48, reader_centre_z(), 7.0
    text = Text("P17", font_size=size, font_path=str(FONT_PATH), align=(Align.CENTER, Align.CENTER))
    glyphs = Pos(cx, cz) * mirror(text, about=Plane.YZ, mode=Mode.REPLACE)
    return fuse([off_back_wall(upward(f), s, -MARK_DEPTH_MM, 1) for f in glyphs.faces()])


def pocket(s: Slot) -> Solid:
    """P17: bezel, sleeve and hopper bottom in one piece, with the reader's posts."""
    return bezel(s) + sleeve_body(s) + posts(s) - cavity(s) - pilot_holes(s) - part_mark(s)


def reader_board(s: Slot) -> Solid:
    """Placeholder of the board (estimated size), with its USB-C receptacle, for the checks and the renders."""
    r = reader(s)
    board = Pos(r.centre_x, r.back_y + READER_T_MM / 2, r.centre_z) * Box(READER_LENGTH_MM, READER_T_MM,
                                                                          READER_HEIGHT_MM)
    port_x = r.centre_x + READER_LENGTH_MM / 2 - USB_PORT_DEPTH_MM / 2 + USB_PORT_OVERHANG_MM
    port = Pos(port_x, r.front_y + READER_PARTS_MM / 2, r.centre_z) * Box(USB_PORT_DEPTH_MM, READER_PARTS_MM,
                                                                         USB_PORT_W_MM)
    return board + port


# ----------------------------------------------------------------------------- checks
def worst_hole() -> Polygon:
    """The smallest hole the hand cut can leave: straight edges HOLE_WANDER_MM in, drilled ends exact."""
    ends = [Point(SLOT_X + dx, SLOT_Y).buffer(BIT_MM / 2, 64) for dx in (-HOLE_SPACING_MM / 2, HOLE_SPACING_MM / 2)]
    middle = box(SLOT_X - HOLE_SPACING_MM / 2, SLOT_Y - BIT_MM / 2 + HOLE_WANDER_MM,
                 SLOT_X + HOLE_SPACING_MM / 2, SLOT_Y + BIT_MM / 2 - HOLE_WANDER_MM)
    return unary_union([middle, *ends])


def footprint(solid: Solid) -> Polygon:
    """Outline seen from above (convex hull of edge samples): enough for the posts, which are boxes from above."""
    points = [(p.X, p.Y) for e in solid.edges() for p in (e @ (i / 8) for i in range(9))]
    return Polygon(points).convex_hull


def checks(s: Slot, p17: Solid) -> Iterator[Check]:
    """Margins that the design relies on (value must reach limit)."""
    sleeve, hole = to_polygon(s.sleeve), to_polygon(s.hole)
    _, y0, _, _ = sleeve.bounds
    _, _, _, hy1 = hole.bounds
    small = worst_hole()
    passing = unary_union([sleeve, *(footprint(p) for p in posts(s).solids())])
    yield Check("sleeve + posts pass the smallest hole (gap)",
                passing.distance(small.exterior) if small.contains(passing) else -1.0, 0.5)
    yield Check("bezel on the wood at the worst wander", BEZEL_OVERLAP_MM - HOLE_WANDER_MM, 4.0)
    yield Check("glue band on the wood at the worst wander", BEZEL_OVERLAP_MM - DRY_RIM_MM - HOLE_WANDER_MM, 2.5)
    yield Check("bezel back edge to the panel's back edge", PANEL_BACK_Y - (hy1 + BEZEL_OVERLAP_MM), 5.0)
    yield Check("sleeve front to the panel's front edge", y0 - PANEL_FRONT_Y, 20.0)
    r = reader(s)
    plug_front_y = r.front_y + READER_PARTS_MM / 2 + USB_PLUG_T_MM / 2
    yield Check("reader bay: USB-C plug to the cleat", CLEAT_FRONT_Y - plug_front_y, 2.0)
    top_z = max(z for _, z in r.holes)
    top_xs = [x for x, z in r.holes if z == top_z]
    yield Check("reader top screws: driver room to the top cleat's gap ends",
                min(min(x - TOP_CLEAT_GAP_X[0], TOP_CLEAT_GAP_X[1] - x) for x in top_xs), DRIVER_ROOM_MM)
    # The top posts' slopes reach up into the panel hole: the pass-through check above covers them.
    yield Check("board under the panel", PANEL_UNDER_Z - (r.centre_z + READER_HEIGHT_MM / 2), 0.3)
    yield Check("pilot holes to the cartridge's channel", pilot_holes(s).distance_to(cavity(s)), 0.5)
    for pose, cartridge in zip(p16.PrintPose, s.cartridges, strict=True):
        overlap = sum(solid.volume for solid in (p17 & cartridge).solids())
        yield Check(f"P17 clear of the seated cartridge, pose {pose.value} (negated overlap mm3)", -overlap, -0.5)


# ----------------------------------------------------------------------------- output
def holed_panel(s: Slot) -> Solid:
    """U5 with the nominal hole, without its finger joints: for renders."""
    return prism(rectangle(0, PANEL_FRONT_Y, PANEL_W_MM, PANEL_BACK_Y) - s.hole, PANEL_UNDER_Z, PANEL_TOP_Z)


def in_print_pose(part: Solid) -> Solid:
    """P17 prints bezel down: half a turn about X, bed at z 0, in the positive quadrant."""
    flipped = Rot(180, 0, 0) * part
    low = flipped.bounding_box().min
    return Pos(-low.X, -low.Y, -low.Z) * flipped


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path, help="parts in cabinet coordinates (STEP, and STL for renders)")
    ap.add_argument("--print-dir", type=Path, help="write P17_slot_pocket_print.step here")
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    s = slot()
    p17 = pocket(s)
    if not p17.is_valid:
        raise RuntimeError("P17 is not a valid solid")
    for name, part in (("P17_slot_pocket", p17), ("P16_cartridge", s.cartridges[0]),
                       ("reader_placeholder", reader_board(s)), ("U5_holed", holed_panel(s))):
        export_step(part, args.out_dir / f"{name}.step")
        export_stl(part, args.out_dir / f"{name}.stl", tolerance=0.01, angular_tolerance=0.1)
    if args.print_dir:
        export_step(in_print_pose(p17), args.print_dir / "P17_slot_pocket_print.step")
    x0, y0, x1, y1 = to_polygon(s.sleeve).bounds
    size = p17.bounding_box()
    r = reader(s)
    summary = {
        "hole_bit_in": round(BIT_MM / 25.4, 3),
        "hole_spacing": HOLE_SPACING_MM,
        "slot_centre_xy": [round(SLOT_X, 2), round(SLOT_Y, 2)],
        "sleeve_size": [round(x1 - x0, 2), round(y1 - y0, 2)],
        "bezel_size": [round(size.size.X, 1), round(size.size.Y, 1)],
        "depth_below_panel_top": round(PANEL_TOP_Z - size.min.Z, 1),
        "seat_depth": round(s.seat_depth_mm, 2),
        "reader_centre_z": round(reader_centre_z(), 2),
        "reader_holes_xz": [[round(x, 1), round(z, 1)] for x, z in r.holes],
        "reader_back_y": round(r.back_y, 2),
        "volume_cm3": round(p17.volume / 1000, 1),
    }
    print(json.dumps(summary, indent=1))
    failed = False
    for check in checks(s, p17):
        print(f"{'ok  ' if check.is_ok else 'FAIL'} {check.name}: {check.value:.2f} (needs {check.limit:.2f})")
        failed |= not check.is_ok
    if failed:
        raise SystemExit(1)


if __name__ == "__main__":
    main()
