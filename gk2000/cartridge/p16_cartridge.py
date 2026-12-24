"""P16: the printed NFC cartridge (Super Famicom style) as a B-rep solid, exported as STEP in its print pose.

Super Famicom / European SNES cartridge (128 x 88 x 20) at 1.12x across and up, true 20 thickness. The front is convex
across the whole width (a parabola, 3 mm lower at the outer edges than in the middle) over a flat back; front-to-side
corners rounded 8 mm, the other edges 2.5 mm; shell split line at mid-thickness and seams that mark the side bands; five
grip slots in each side near the top; wide label recess that follows the curve; groove lines that split off the side
bands, at constant depth all round (front, ends, back); a ribbed middle band on the back with a recessed logo panel (the
GameKid 2000 wordmark, back_logo.py) and a recessed label panel; a ribbed lock groove with a deeper middle third at the
bottom (hidden in the slot), its ribs running over the rounded steps down to the middle third. Front details follow a
reproduction shell model (see LABEL).

This is the printed part, and the slot pocket P17 (slot_pocket.py) is fitted to it. For renders, use its STEP.

Two print poses, each shaped to print without supports:
- back down: flat back on the bed, the edges round the back chamfered 45 degrees; the NFC sticker drops flat into a
  pocket 2 mm above the bed (pause at the pocket's top);
- upright, on the insertion end: front and back print as smooth walls; the bottom edges and corners are chamfered, the
  ceilings of the front recesses slope at 45 degrees, the side grip slots are teardrops, and the sticker drops on edge
  into a slot 2 mm under the back (pause at the slot's top).

Model axes: x across (0..W_MM), y up from the insertion end (0..H_MM), z through the thickness (back at 0, front up
to T_MM).

Run (back_logo.py also needs potrace):
  uv run -q --python 3.12 --with build123d --with shapely --with pillow --with numpy \
    python p16_cartridge.py OUT_DIR [--stl]
"""

from __future__ import annotations

import argparse
import math
from dataclasses import dataclass, replace
from enum import Enum
from pathlib import Path

from build123d import (
    Bezier, Box, Circle, Edge, Face, Kind, Polygon, Pos, Rectangle, RectangleRounded, Rot, Sketch, Solid, Vector, Wire,
    export_step, export_stl, extrude, offset,
)

from cartridge import STICKER_CENTRE_ABOVE_BOTTOM_MM, STICKER_DIA_MM, STICKER_POCKET_DIA_MM

SCALE = 1.12
W_MM = 128 * SCALE
H_MM = 88 * SCALE
T_MM = 20.0
FRONT_DROP_MM = 3.0 * SCALE  # how much lower the front is at the outer edges than in the middle
EDGE_R_MM = 2.5
OUTLINE_CORNER_R_MM = EDGE_R_MM + 1  # corners of the outline seen from the front
FRONT_SIDE_R_MM = 8.0
BAND_W_MM = 21.35 * SCALE  # side bands: from the outer edges to the centres of the groove lines
LABEL_DEPTH_MM = 0.4
ZONE_LINE_W_MM = 0.75 * SCALE
ZONE_LINE_DEPTH_MM = 0.5
LOCK_GROOVE_FLOOR_DEPTH_MM = 4.1  # flat floor, this far under the front's highest line (3.2 at the slot's ends)
LOCK_GROOVE_MIDDLE_STEP_MM = 1.4  # the middle third goes this much deeper
LOCK_GROOVE_LIP_R_MM = 2.2  # the slot's edge on the front is rounded
LOCK_GROOVE_STRIPS = 11  # its floor is ribbed along its length: every other strip is RIB_MM deeper
LOCK_GROOVE_RIB_MM = 0.2
LOCK_GROOVE_STEP_EDGE_R_MM = 0.6  # the top edge of each step down to the middle third is rounded, and the ribs on it
LOCK_GROOVE_STEP_FOOT_R_MM = 0.3  # the step's foot
SEAM_DEPTH_MM = 0.5
# The back's middle band (between the side bands' lines): ribbed across its whole height, with a logo panel near the
# top and a flat label panel near the bottom, both recessed.
BACK_RIB_PITCH_MM = 1.465 * SCALE
BACK_RIB_GROOVE_W_MM = 0.45 * SCALE
BACK_RIB_DEPTH_MM = 0.4
BACK_PANEL_DEPTH_MM = 0.6
BACK_PANEL_R_MM = 3.0
BACK_PANEL_LEDGE_MM = 0.4 * SCALE  # round each panel, level with the ribs' grooves: the ribs stop there
GRIP_SLOT_H_MM = 2.2 * SCALE
GRIP_SLOT_COUNT = 5
STICKER_FROM_BACK_MM = 2.0  # 10 layers of 0.2 between the sticker and the reader side
STICKER_POCKET_T_MM = 0.4  # sticker thickness rounded up to whole layers: the sticker carries the layers above it
STICKER_SLOT_T_MM = 1.0  # room for the sticker (with its liner) to drop in standing
STICKER_SLOT_TOP_MM = 35.0  # on a 0.2 layer boundary: the upright print pauses here
BIG_MM = 50.0  # reach of cutting tools beyond the part


class PrintPose(Enum):
    """How the cartridge lies on the bed."""

    BACK_DOWN = "back_down"
    UPRIGHT = "upright"
    RESIN = "resin"  # printed in resin as a hollow shell and a back cover (p16_resin.py), oriented in the slicer


@dataclass(frozen=True)
class Rect:
    """Rounded rectangle in the (x, y) plane of the front."""

    x0: float
    y0: float
    x1: float
    y1: float
    r: float = 0.0

    def face(self) -> Face:
        w, h = self.x1 - self.x0, self.y1 - self.y0
        centre = Pos((self.x0 + self.x1) / 2, (self.y0 + self.y1) / 2)
        shape = RectangleRounded(w, h, self.r) if self.r > 0 else Rectangle(w, h)
        return (centre * shape).faces()[0]

    def grown(self, by: float) -> Rect:
        """Larger by this much on each side, with square corners."""
        return Rect(self.x0 - by, self.y0 - by, self.x1 + by, self.y1 + by)

    def offset(self, by: float) -> Rect:
        """This far outside all round, corners included: they stay concentric."""
        return replace(self.grown(by), r=self.r + by)


# Front details from a reproduction shell ("SNES PAL reproduction cartridge", Mattia Martelli, Printables 455661),
# scaled. The real shell's screw holes at the bottom corners are left out: they only matter for a real screw.
LABEL = Rect(W_MM / 2 - 52.5 * SCALE, 45.5 * SCALE, W_MM / 2 + 52.5 * SCALE, 83.0 * SCALE, 5.0)
LOCK_GROOVE = Rect(W_MM / 2 - 35 * SCALE, 28.25 * SCALE, W_MM / 2 + 35 * SCALE, 33.35 * SCALE, 2.55 * SCALE - 0.01)
LOCK_GROOVE_MIDDLE = Rect(W_MM / 2 - 12.5 * SCALE, LOCK_GROOVE.y0, W_MM / 2 + 12.5 * SCALE, LOCK_GROOVE.y1)
# Its ledge ends in a groove of the ribs at both ends: no thin rib is left beside it.
LOGO_PANEL = Rect(W_MM / 2 - 23.4 * SCALE, 59.26 * SCALE, W_MM / 2 + 23.4 * SCALE, 77.5 * SCALE, BACK_PANEL_R_MM)
LABEL_PANEL = Rect(W_MM / 2 - 37.4 * SCALE, 10.45 * SCALE, W_MM / 2 + 37.4 * SCALE, 40.85 * SCALE, BACK_PANEL_R_MM)


def front_curve(lowered_by: float) -> list[Edge]:
    """The front face's section in the (x, z) plane (y = 0), lowered by `lowered_by`, from x = -1 to W_MM + 1. The
    parabola is a quadratic Bezier: its control point at mid-width sits FRONT_DROP_MM above the middle."""
    edge_z = T_MM - FRONT_DROP_MM - lowered_by
    p0, p2 = Vector(0, 0, edge_z), Vector(W_MM, 0, edge_z)
    control = Vector(W_MM / 2, 0, T_MM + FRONT_DROP_MM - lowered_by)
    return [Edge.make_line(Vector(-1, 0, edge_z), p0), Bezier(p0, control, p2),
            Edge.make_line(p2, Vector(W_MM + 1, 0, edge_z))]


def along_height(face: Face, y0: float, y1: float) -> Solid:
    """A face in the (x, z) plane at y = 0, extruded from y0 to y1."""
    return Pos(0, y0, 0) * extrude(face, amount=y1 - y0, dir=(0, 1, 0))


def through_thickness(face: Face | Sketch, z0: float, z1: float) -> Solid:
    """A face in the (x, y) plane at z = 0, extruded from z0 to z1 (whichever way the face's outline turns)."""
    return Pos(0, 0, z0) * extrude(face, amount=z1 - z0, dir=(0, 0, 1))


def check_solid(part: Solid, name: str) -> None:
    """Raises unless the part is valid and in one piece."""
    if not part.is_valid:
        raise RuntimeError(f"{name}: invalid solid")
    if len(part.solids()) != 1:
        raise RuntimeError(f"{name}: {len(part.solids())} loose pieces")


def front_layer(depth_lo: float, depth_hi: float) -> Solid:
    """Everything from depth_lo down to depth_hi below the front face (depth_hi < 0 reaches above it)."""
    lower, upper = front_curve(depth_lo), front_curve(depth_hi)
    edges = [*lower, Edge.make_line(lower[-1] @ 1, upper[-1] @ 1), *[e.reversed() for e in reversed(upper)],
             Edge.make_line(upper[0] @ 0, lower[0] @ 0)]
    return along_height(Face(Wire(edges)), -BIG_MM, H_MM + BIG_MM)


def on_front(face: Face | Sketch, depth_lo: float, depth_hi: float) -> Solid:
    """face (x, y) as a layer that follows the front face, from depth_lo to depth_hi below it."""
    return through_thickness(face, -BIG_MM, BIG_MM) & front_layer(depth_lo, depth_hi)


def front_recess(face: Face | Sketch, top_y: float, depth: float, pose: PrintPose) -> Solid:
    """Recess `depth` deep into the front face, opening `face`. Upright, its ceiling (at top_y) slopes down 45
    degrees into the part, so that it prints without support."""
    return with_ceiling(on_front(face, depth, -5), top_y, pose)


def with_ceiling(recess: Solid, top_y: float, pose: PrintPose) -> Solid:
    """A recess into the front; upright, without what lies above the 45 degree ceiling that starts at top_y."""
    if pose is not PrintPose.UPRIGHT:
        return recess
    # The points under the front face at y = top_y, swept along (0, 1, 1): everything above the 45 degree ceiling.
    under = front_curve(0)
    edges = [*under, Edge.make_line(under[-1] @ 1, Vector(W_MM + 1, 0, -BIG_MM)),
             Edge.make_line(Vector(W_MM + 1, 0, -BIG_MM), Vector(-1, 0, -BIG_MM)),
             Edge.make_line(Vector(-1, 0, -BIG_MM), under[0] @ 0)]
    slope = Vector(0, 1, 1).normalized()
    above_ceiling = Pos(0, top_y, 0) * extrude(Face(Wire(edges)), amount=BIG_MM, dir=slope, both=True)
    return recess - above_ceiling


def teardrop(cx: float, cy: float, r: float) -> Sketch:
    """Circle with a 45 degree point on top (+y), for a groove cut into a vertical wall's edge, where the flat of a
    flat-topped teardrop would end on air."""
    k = r / math.sqrt(2)
    point = Polygon((cx, cy), (cx + k, cy + k), (cx, cy + r * math.sqrt(2)), (cx - k, cy + k), align=None)  # CCW
    return Pos(cx, cy) * Circle(r) + point


def flat_teardrop(r: float) -> Sketch:
    """Circle of radius r at the origin with a 45 degree point toward +y, cut flat at y = r: a hole in a vertical wall
    that prints without support (the flat is a short bridge held at both ends). Use the pointed teardrop only where
    the flat would end on air."""
    k = r / math.sqrt(2)
    e = r * (math.sqrt(2) - 1)
    point = Polygon((0, 0), (k, k), (e, r), (-e, r), (-k, k), align=None)  # CCW
    return Circle(r) + point


def circle(cx: float, cy: float, r: float) -> Sketch:
    return Pos(cx, cy) * Circle(r)


def outline(pose: PrintPose) -> Face:
    """The cartridge seen from the front. Upright, the bottom corners are 45 degree chamfers (they face the bed)."""
    c = OUTLINE_CORNER_R_MM
    if pose is not PrintPose.UPRIGHT:
        # A filleted polygon rather than RectangleRounded: OCC fails to round the body's edges on the latter at some
        # heights (87 to 88 x SCALE).
        shape = Polygon((0, 0), (W_MM, 0), (W_MM, H_MM), (0, H_MM), align=None).faces()[0]
        return shape.fillet_2d(c, shape.vertices())
    shape = Polygon((c, 0), (W_MM - c, 0), (W_MM, c), (W_MM, H_MM), (0, H_MM), (0, c), align=None).faces()[0]
    top_corners = [v for v in shape.vertices() if v.Y > H_MM - 1]
    return shape.fillet_2d(c, top_corners)


def profile() -> Face:
    """Section across the width in the (x, z) plane: flat back, parabolic front, front-to-side corners rounded."""
    front = front_curve(0)[1]
    edges = [Edge.make_line((0, 0, 0), (W_MM, 0, 0)), Edge.make_line((W_MM, 0, 0), front @ 1), front.reversed(),
             Edge.make_line(front @ 0, (0, 0, 0))]
    face = Face(Wire(edges))
    front_corners = [v for v in face.vertices() if v.Z > 1]
    return face.fillet_2d(FRONT_SIDE_R_MM, front_corners)


def slot_section() -> Face:
    """The largest section of the inserted part over both print poses, in the (x, z) plane: the profile with its back
    corners rounded EDGE_R_MM (upright; back down, they are chamfered, which takes more off)."""
    shape = profile()
    return shape.fillet_2d(EDGE_R_MM, [v for v in shape.vertices() if v.Z < 1e-6])


def body(pose: PrintPose) -> Solid:
    """The outer shape with its edges finished: rounded, except those toward the bed, which are 45 degree chamfers
    (no overhanging fillet at the bed; in resin, all rounded). The edges along the thickness stay sharp: upright,
    those of the bottom corner chamfers."""
    shape = through_thickness(outline(pose), -1, T_MM + 1) & along_height(profile(), -1, H_MM + 1)
    rounded = shape.fillet(EDGE_R_MM, finished_edges(shape))
    if pose is PrintPose.RESIN:
        return rounded
    return rounded & bed_chamfers(pose)


def bed_chamfers(pose: PrintPose) -> Solid:
    """The part's footprint on the bed shrunk by EDGE_R_MM, growing 45 degrees outward away from the bed: cuts the
    edges toward the bed into chamfers."""
    if pose is PrintPose.BACK_DOWN:
        footprint = offset(outline(pose), amount=-EDGE_R_MM, kind=Kind.ARC)
        return extrude(footprint, amount=T_MM + 1, taper=-45)
    footprint = offset(profile(), amount=-EDGE_R_MM, kind=Kind.ARC)
    return extrude(footprint, amount=H_MM + 1, dir=(0, 1, 0), taper=-45)


def adjacent_faces(shape: Solid, edge: Edge) -> list[Face]:
    return [f for f in shape.faces() if any(edge.is_same(e) for e in f.edges())]


def finished_edges(shape: Solid) -> list[Edge]:
    """Sharp edges that are rounded or chamfered: all but those along the thickness."""
    return [e for e in shape.edges() if not is_tangent(shape, e) and not is_along_thickness(e)]


def is_tangent(shape: Solid, edge: Edge) -> bool:
    """Whether the two faces on either side of edge meet smoothly (checked at the edge's middle)."""
    faces = adjacent_faces(shape, edge)
    point = edge @ 0.5
    n0, n1 = (f.normal_at(point) for f in faces)
    return n0.dot(n1) > 0.999


def is_along_thickness(edge: Edge) -> bool:
    size = edge.bounding_box().size
    return size.X < 1e-6 and size.Y < 1e-6



def seam_groove(pose: PrintPose) -> Solid:
    """Shell split line round the outline at mid-thickness. Its upper side steps in 0.25 per 0.2 layer, so that it
    prints back down without a flat overhanging roof."""
    shape = outline(pose)
    ring = offset(shape, amount=1, kind=Kind.ARC)
    mid = T_MM / 2
    return (through_thickness(ring - offset(shape, amount=-SEAM_DEPTH_MM, kind=Kind.ARC), mid - 0.2, mid + 0.2)
            + through_thickness(ring - offset(shape, amount=-SEAM_DEPTH_MM / 2, kind=Kind.ARC), mid + 0.2, mid + 0.4))


def band_lines(pose: PrintPose) -> Solid:
    """The groove lines that split off the side bands: ZONE_LINE_DEPTH_MM deep all round the cartridge, over the
    front (but across the label), the top end, the back, the insertion end and the rounded or chamfered edges between
    them. Upright, the front lines' ends under the label have a 45 degree ceiling."""
    shape = body(pose)
    half_w = ZONE_LINE_W_MM / 2
    lines = Solid()
    for x in (BAND_W_MM, W_MM - BAND_W_MM):
        slab = shape & Pos(x + 0.5, H_MM / 2, T_MM / 2) * Box(1, H_MM + 10, T_MM + 10)
        section = min(slab.faces(), key=lambda f: f.center().X)
        ring = offset(section, amount=1, kind=Kind.ARC) - offset(section, amount=-ZONE_LINE_DEPTH_MM, kind=Kind.ARC)
        lines += Pos(-half_w, 0, 0) * extrude(ring, amount=2 * half_w, dir=(1, 0, 0))
    front = Rect(-1, -BIG_MM, W_MM + 1, H_MM + BIG_MM)
    on_label = through_thickness(Rect(front.x0, LABEL.y0, front.x1, LABEL.y1).face(), T_MM / 2, T_MM + 5)
    under_label = through_thickness(Rect(front.x0, front.y0, front.x1, LABEL.y0).face(), T_MM / 2, T_MM + 5)
    return lines - on_label - under_label + with_ceiling(lines & under_label, LABEL.y0, pose)


@dataclass(frozen=True)
class LogoStyle:
    """The logo panel's sizes."""

    relief_mm: float  # the logo and its tagline stand this far out of the panel's floor
    wordmark_w_mm: float
    tagline_cap_mm: float
    top_margin_mm: float  # from the panel's top edge to the wordmark


FDM_LOGO = LogoStyle(relief_mm=0.4, wordmark_w_mm=40.0, tagline_cap_mm=2.2, top_margin_mm=5.5)
# Flush with the back's ribs. Larger, so that resin doesn't close the gaps in the letters.
RESIN_LOGO = LogoStyle(relief_mm=BACK_PANEL_DEPTH_MM, wordmark_w_mm=46.0, tagline_cap_mm=2.8, top_margin_mm=5.1)


def logo_style(pose: PrintPose) -> LogoStyle:
    return RESIN_LOGO if pose is PrintPose.RESIN else FDM_LOGO


def back_ribs() -> Solid:
    """Grooves across the back's middle band, its whole height (they fade out over the rounded ends)."""
    x0, x1 = BAND_W_MM + ZONE_LINE_W_MM / 2, W_MM - BAND_W_MM - ZONE_LINE_W_MM / 2
    count = math.ceil(H_MM / BACK_RIB_PITCH_MM) + 1
    first = H_MM / 2 - (count // 2) * BACK_RIB_PITCH_MM  # symmetric about mid-height
    grooves = Sketch() + [Rect(x0, y - BACK_RIB_GROOVE_W_MM / 2, x1, y + BACK_RIB_GROOVE_W_MM / 2).face()
                          for y in (first + k * BACK_RIB_PITCH_MM for k in range(count + 1))]
    return through_thickness(grooves, -1, BACK_RIB_DEPTH_MM)


def logo_relief(style: LogoStyle) -> Solid:
    """The GameKid 2000 wordmark and its tagline (back_logo.py), standing on the logo panel's floor."""
    from back_logo import Layout, art

    layout = Layout(centre_x=W_MM / 2, panel_y0=LOGO_PANEL.y0, panel_y1=LOGO_PANEL.y1,
                    wordmark_w_mm=style.wordmark_w_mm, tagline_cap_mm=style.tagline_cap_mm,
                    top_margin_mm=style.top_margin_mm)
    faces = [Face(Wire.make_polygon([Vector(x, y, 0) for x, y in poly.exterior.coords[:-1]], close=True),
                  [Wire.make_polygon([Vector(x, y, 0) for x, y in ring.coords[:-1]], close=True)
                   for ring in poly.interiors])
             for poly in art(layout).geoms]
    floor_z = BACK_PANEL_DEPTH_MM
    return through_thickness(Sketch() + faces, floor_z - style.relief_mm, floor_z + 0.01)


def back_details(pose: PrintPose) -> Solid:
    """The back's ribs, and (but back down, where they would hang over the bed) its recessed panels, the logo
    standing in the top one."""
    ribs = back_ribs()
    if pose is PrintPose.BACK_DOWN:
        return ribs
    panels = [LOGO_PANEL, LABEL_PANEL]
    ledges = through_thickness(Sketch() + [panel.offset(BACK_PANEL_LEDGE_MM).face() for panel in panels], -1,
                               BACK_RIB_DEPTH_MM)
    pockets = through_thickness(Sketch() + [panel.face() for panel in panels], -1, BACK_PANEL_DEPTH_MM)
    return ribs + ledges + pockets - logo_relief(logo_style(pose))


def grip_slots(pose: PrintPose) -> Solid:
    """Five half-round grooves in each side near the top (upright: teardrops with the same opening)."""
    slots = Sketch()
    for x_face in (0, W_MM):
        for i in range(GRIP_SLOT_COUNT):
            y = H_MM - 7 * SCALE - GRIP_SLOT_H_MM - i * 4.3 * SCALE
            if pose is PrintPose.UPRIGHT:
                r = GRIP_SLOT_H_MM / (1 + math.sqrt(2))
                slots += teardrop(x_face, y + r, r)
            else:
                slots += circle(x_face, y + GRIP_SLOT_H_MM / 2, GRIP_SLOT_H_MM / 2)
    return through_thickness(slots, -1, T_MM + 1)


def lock_groove_section(lowered_by: float) -> Face:
    """The lock groove's air across the width, in the (x, z) plane: the floor, the deeper middle third and the steps
    down to it with rounded edges, all `lowered_by` deeper (into the floor and the steps). It reaches past the slot's
    ends and above the front."""
    groove, middle = LOCK_GROOVE, LOCK_GROOVE_MIDDLE
    floor_z = T_MM - LOCK_GROOVE_FLOOR_DEPTH_MM - lowered_by
    deep_z = floor_z - LOCK_GROOVE_MIDDLE_STEP_MM
    step_x0, step_x1 = middle.x0 - lowered_by, middle.x1 + lowered_by
    top_z = T_MM + 5
    corners = [(groove.x0 - 1, top_z), (groove.x0 - 1, floor_z), (step_x0, floor_z), (step_x0, deep_z),
               (step_x1, deep_z), (step_x1, floor_z), (groove.x1 + 1, floor_z), (groove.x1 + 1, top_z)]
    face = Face(Wire.make_polygon([Vector(x, 0, z) for x, z in corners], close=True))
    step_edges = [v for v in face.vertices() if abs(v.Z - floor_z) < 1e-6 and step_x0 - 1e-6 < v.X < step_x1 + 1e-6]
    face = face.fillet_2d(LOCK_GROOVE_STEP_EDGE_R_MM - lowered_by, step_edges)
    feet = [v for v in face.vertices() if abs(v.Z - deep_z) < 1e-6]
    return face.fillet_2d(LOCK_GROOVE_STEP_FOOT_R_MM + lowered_by, feet)


def lock_groove(pose: PrintPose) -> Solid:
    """The slot below the label: a flat floor, and a deeper middle third with rounded steps down to it. The floor is
    ribbed along its length, and the ribs run on over the steps and across the middle third. Its edge on the front
    is rounded afterwards (see rounded_lock_groove)."""
    groove = LOCK_GROOVE
    floor_z = T_MM - LOCK_GROOVE_FLOOR_DEPTH_MM
    outline = through_thickness(groove.face(), -BIG_MM, BIG_MM)
    # Cut in two pieces, split at the floor: rounded_lock_groove's fillet fails on walls that run on down into the
    # middle third.
    above_floor = through_thickness(groove.face(), floor_z, T_MM + 5)
    below_floor = (through_thickness(groove.face(), -BIG_MM, floor_z)
                   & along_height(lock_groove_section(0), groove.y0 - 1, groove.y1 + 1))
    cut = with_ceiling(above_floor + below_floor, groove.y1, pose)
    ribs = lock_groove_section(LOCK_GROOVE_RIB_MM)
    strip_h = (groove.y1 - groove.y0) / LOCK_GROOVE_STRIPS
    for k in range(1, LOCK_GROOVE_STRIPS, 2):
        y0 = groove.y0 + k * strip_h
        cut += with_ceiling(along_height(ribs, y0, y0 + strip_h) & outline, y0 + strip_h, pose)
    return cut


def rounded_lock_groove(part: Solid) -> Solid:
    """part with the lock groove's edge on the front rounded."""
    near = LOCK_GROOVE.grown(0.05)
    lowest_rim_z = T_MM - LOCK_GROOVE_FLOOR_DEPTH_MM + 1.5  # above the floor and its ribs
    rim = [e for e in part.edges()
           if not is_along_thickness(e)
           and near.x0 < e.bounding_box().min.X and e.bounding_box().max.X < near.x1
           and near.y0 < e.bounding_box().min.Y and e.bounding_box().max.Y < near.y1
           and e.bounding_box().min.Z > lowest_rim_z]
    return part.fillet(LOCK_GROOVE_LIP_R_MM, rim)


def front_details(pose: PrintPose) -> Solid:
    """Label recess and lock groove."""
    return front_recess(LABEL.face(), LABEL.y1, LABEL_DEPTH_MM, pose) + lock_groove(pose)


def sticker_cavity(pose: PrintPose) -> Solid:
    """Where the NFC sticker goes, 2 mm under the flat back, which faces the reader. Back down: a pocket that the
    sticker drops into flat (pause at its top). Upright: a slot that the sticker drops into on edge (pause at
    STICKER_SLOT_TOP_MM); its floor leaves the sticker's centre at STICKER_CENTRE_ABOVE_BOTTOM_MM."""
    if pose is PrintPose.BACK_DOWN:
        pocket = circle(W_MM / 2, STICKER_CENTRE_ABOVE_BOTTOM_MM, STICKER_POCKET_DIA_MM / 2)
        return through_thickness(pocket, STICKER_FROM_BACK_MM, STICKER_FROM_BACK_MM + STICKER_POCKET_T_MM)
    floor = STICKER_CENTRE_ABOVE_BOTTOM_MM - STICKER_DIA_MM / 2
    slot = Rect(W_MM / 2 - STICKER_POCKET_DIA_MM / 2, floor, W_MM / 2 + STICKER_POCKET_DIA_MM / 2, STICKER_SLOT_TOP_MM)
    return through_thickness(slot.face(), STICKER_FROM_BACK_MM, STICKER_FROM_BACK_MM + STICKER_SLOT_T_MM)


def cartridge(pose: PrintPose) -> Solid:
    """The finished part, in model axes. In resin, its outside: the shell and its cover together, without the
    sticker."""
    cuts = seam_groove(pose) + band_lines(pose) + back_details(pose) + grip_slots(pose) + front_details(pose)
    if pose is not PrintPose.RESIN:
        cuts += sticker_cavity(pose)
    return rounded_lock_groove(body(pose) - cuts)


def in_print_pose(part: Solid, pose: PrintPose) -> Solid:
    """The part as it sits on the bed (bed at z = 0, in the positive quadrant). Upright: the front faces -y."""
    placed = part if pose is PrintPose.BACK_DOWN else Rot(90, 0, 0) * part
    low = placed.bounding_box().min
    return Pos(-low.X, -low.Y, -low.Z) * placed


FILE_STEMS = {PrintPose.BACK_DOWN: "P16_cartridge_print", PrintPose.UPRIGHT: "P16_cartridge_upright_print"}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out_dir", type=Path)
    parser.add_argument("--stl", action="store_true", help="also write STL meshes (for checks and renders)")
    args = parser.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for pose, stem in FILE_STEMS.items():
        part = in_print_pose(cartridge(pose), pose)
        check_solid(part, stem)
        export_step(part, args.out_dir / f"{stem}.step")
        if args.stl:
            export_stl(part, args.out_dir / f"{stem}.stl", tolerance=0.002, angular_tolerance=0.05)
        size = part.bounding_box().size
        print(f"{stem}: {size.X:.1f} x {size.Y:.1f} x {size.Z:.1f} mm, {part.volume / 1000:.1f} cm3")


if __name__ == "__main__":
    main()
