"""P16a / P16b: the NFC cartridge (P16) for the resin printer, as a hollow shell and a back cover (STEP).

P16a, the shell, is the cartridge's whole outside (p16_cartridge.cartridge(PrintPose.RESIN): every edge rounded, no
print chamfers), hollow with RESIN_WALL_MM walls and open at the back. P16b, the cover, drops flush into a recess in
the back (round-cornered) and rests on a ledge round it. The NFC sticker sits in a shallow pocket on the cover's inner
face, so it goes in before the cover, and the cover can come off again if it is screwed rather than glued:
- glue: UV resin or CA on the ledge;
- screws: 4 x M3 x 8 socket head (ISO 4762, hex). A boss stands on the cover's inner face at each corner, in a wider
  pocket at the top of the shell's boss there.
  - top, from the back: in counterbores in the cover, through its top bosses, into pilots in the shell's top bosses.
    Tap the pilots M3 (they print at about the 2.5 tap drill size), or drive the screws straight in (tough resin only).
  - bottom, from the front (as on the real cartridge): in counterbores through the shell's bottom bosses, into M3 hex
    nuts (ISO 4032) in the cover's bottom bosses. Each nut goes in from the back, down a round hole, into a hex pocket
    that keeps it from turning; the screw pulls it against the pocket's end. Push the nut in with a hex key and turn
    the screw until the nut drops into its hex.
  Button and pan heads (lower) fit too.
The cover is a thin plate, so ribs on its inner face keep it flat: a frame just inside the ledge, a collar round each
boss, a ring round the sticker pocket and a triangular grid (isogrid) between them. They stand in the cavity, clear of
the shell all round. Posts hang from the front wall down to round pads on some of the grid's nodes, so the shell also
holds the cover in the middle, not only at the screws. They stop just short of the pads, so the cover still seats on
the ledge; when gluing, a drop of resin on each post tip also stops the middle from bowing outward.

The cavity is open while printing, so it needs no drain holes. In the slicer, turn the open back toward the build plate
(no cupping) and tilt it 30-45 degrees: the supports then land on the inside and on the back, away from the front.
Print the cover the same way: ribs toward the build plate, tilted, so the supports land on the rib tops and the back
stays clean.
Use a tough (ABS-like) resin: the cartridges get dropped.

Model axes as in p16_cartridge.py: x across, y up from the insertion end, z through the thickness (back at 0).

Run (back_logo.py also needs potrace):
  uv run -q --python 3.12 --with build123d --with fonttools --with shapely --with pillow --with numpy \
    python p16_resin.py OUT_DIR [--stl]
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path

import math

from build123d import (
    Align, Box, Circle, Cone, Cylinder, Kind, Mode, Plane, Pos, Rectangle, RegularPolygon, Rot, Sketch, Solid, Text,
    export_step,
    export_stl, mirror, offset,
)

import p16_cartridge as p16
from cartridge import FONT_PATH, STICKER_CENTRE_ABOVE_BOTTOM_MM, STICKER_POCKET_DIA_MM

RESIN_WALL_MM = 2.0
COVER_UNDER_LINES_MM = 1.2  # the cover's plate under the back lines: it closes the cavity there
DETAIL_DEPTH_MM = max(p16.LABEL_DEPTH_MM, p16.ZONE_LINE_DEPTH_MM)  # deepest recess on the front over the cavity
COVER_T_MM = p16.STICKER_FROM_BACK_MM  # the sticker lies on its inner face, as far from the reader as in the FDM part
COVER_INSET_MM = 4.0  # the cover's recess inside the cartridge's outline: past the back edges' round
COVER_CORNER_R_MM = 5.0  # the recess's corners: centred on the bosses, wide enough round the back counterbores
LEDGE_MM = 1.5  # the cover rests (and is glued) on it
COVER_GAP_MM = 0.15  # per side, round the cover
STICKER_POCKET_T_MM = 0.4  # into the cover's inner face

LOCK_GROOVE_BOTTOM_Z = (p16.T_MM - p16.LOCK_GROOVE_FLOOR_DEPTH_MM - p16.LOCK_GROOVE_MIDDLE_STEP_MM
                        - p16.LOCK_GROOVE_RIB_MM)  # its deepest floor
KEEP_OUT_ROUND_R_MM = 1.5  # the block behind the lock groove: its edges and its corners with the front wall

# Between the cover's bosses and their pockets: wide, so that resin left in the pockets or on the bosses
# doesn't hold the cover off the ledge. The cover's edge locates it.
POCKET_SIDE_GAP_MM = 1.0
POCKET_END_GAP_MM = 0.4
BOSS_DIA_MM = 15.4
# Boss centres from the cartridge's outline: they merge with the walls.
BOSS_INSET_MM = COVER_INSET_MM + COVER_CORNER_R_MM
PILOT_DIA_MM = 2.6  # resin holes print small: ~2.4-2.5 as printed, the M3 tap drill size
PILOT_LEAD_IN_MM = 0.4  # 45 degree chamfer at the pilot's mouth
PILOT_PAST_TIP_MM = 1.5
SCREW_HOLE_DIA_MM = 3.4
SCREW_LENGTH_MM = 8.0  # all four screws
SOCKET_HEAD_DIA_MM, SOCKET_HEAD_H_MM = 5.5, 3.0  # ISO 4762, M3
COUNTERBORE_DIA_MM = 6.8  # as on the real cartridge
CLEARANCE_LEAD_IN_MM = 0.5  # 45 degree chamfer at each clearance hole's entry, on its counterbore's floor
COVER_BOSS_DIA_MM = 9.4  # round the bottom ones' nut pockets: 1.4 at the hex's corners
COVER_BOSS_CHAMFER_MM = 0.5  # 45 degrees, at the tops: they find their pockets

# Top screws: from the back, in the cover's top bosses, into the shell.
BACK_HEAD_UNDER_MM = 0.2  # the heads under the back
BACK_COUNTERBORE_DEPTH_MM = SOCKET_HEAD_H_MM + BACK_HEAD_UNDER_MM
UNDER_BACK_HEAD_MM = 1.8  # the cover's boss under each head
TOP_BOSS_TOP_Z = BACK_COUNTERBORE_DEPTH_MM + UNDER_BACK_HEAD_MM
PILOT_FLOOR_Z = TOP_BOSS_TOP_Z + POCKET_END_GAP_MM  # the pilots' mouths: the top of the cover bosses' pockets

# Bottom screws: from the front, through the cover's bottom bosses, into nuts from the back.
HEAD_UNDER_FRONT_MM = 0.5  # at least, at the counterbore's rim (the front is lower toward the sides)
COUNTERBORE_FLOOR_Z = 13.0  # socket heads about 1 under the front; counterbores about as deep as Nintendo's
NUT_AF_MM, NUT_H_MM = 5.5, 2.4  # ISO 4032 M3
NUT_POCKET_AF_MM = NUT_AF_MM + 0.2  # resin holes print small
NUT_POCKET_H_MM = NUT_H_MM + 0.1
SCREW_PAST_NUT_MM = 0.6  # the screw's tip past the nut's back face
SCREW_TIP_Z = COUNTERBORE_FLOOR_Z - SCREW_LENGTH_MM
NUT_POCKET_Z0 = SCREW_TIP_Z + SCREW_PAST_NUT_MM - 0.1  # the hex pocket's back end (the nut bears on its front end)
NUT_POCKET_Z1 = NUT_POCKET_Z0 + NUT_POCKET_H_MM
NUT_HOLE_DIA_MM = COUNTERBORE_DIA_MM  # the round hole that the nut goes in by, from the back
COVER_OVER_NUT_MM = 1.6  # the boss between the nut and the shell
NUT_BOSS_TOP_Z = NUT_POCKET_Z1 + COVER_OVER_NUT_MM

MARK_DEPTH_MM = 0.4
MARK_SIZE_MM = 5.0
SHELL_MARK_Y = 44.0  # between the lock groove and the label: plain front wall behind it

# Ribs on the cover's inner face.
RIB_T_MM = 1.2
RIB_H_MM = 2.0  # above the inner face
RIB_CLEARANCE_MM = 0.3  # to the shell, all round
ISOGRID_SIDE_MM = 28.0  # the grid's triangles; one of its nodes is the sticker's centre
ISOGRID_PITCH_MM = ISOGRID_SIDE_MM * math.sqrt(3) / 2  # between parallel ribs
STICKER_RING_GAP_MM = 1.0  # from the sticker pocket to the ring round it: room for fingers
STICKER_XY = (p16.W_MM / 2, STICKER_CENTRE_ABOVE_BOTTOM_MM)
COVER_MARK_XY = (p16.W_MM / 2, STICKER_CENTRE_ABOVE_BOTTOM_MM + 4 * ISOGRID_PITCH_MM / 3)  # a grid triangle's centre
COVER_MARK_MARGIN_MM = 0.5  # from the label to the ribs

# Posts from the front wall onto the cover, on grid nodes (u, j): row j is j grid pitches above the sticker's centre,
# u is the node's distance from the centre line in triangle sides (half-integers on odd rows). Symmetric left-right.
SUPPORT_NODES = [(-1.5, 1), (-0.5, 1), (0.5, 1), (1.5, 1), (-2, 2), (-1, 2), (0, 2), (1, 2), (2, 2)]
POST_DIA_MM = 6.0
POST_PAD_DIA_MM = POST_DIA_MM + 1.6  # on the cover, under each post: 0.8 for misalignment
POST_GAP_MM = 0.3  # from the post tips to the pads: room for what the supports leave on the pads


def recess(inset_by: float) -> p16.Rect:
    """The cover's recess (inset_by 0) shrunk by inset_by, with its corners."""
    d = COVER_INSET_MM + inset_by
    return p16.Rect(d, d, p16.W_MM - d, p16.H_MM - d, COVER_CORNER_R_MM - inset_by)


def up_from(face_rect: p16.Rect, z0: float, z1: float) -> Solid:
    return p16.through_thickness(face_rect.face(), z0, z1)


def bottom_centres() -> list[tuple[float, float]]:
    """The bottom bosses' centres: screws from the front."""
    return [(BOSS_INSET_MM, BOSS_INSET_MM), (p16.W_MM - BOSS_INSET_MM, BOSS_INSET_MM)]


def top_centres() -> list[tuple[float, float]]:
    """The top bosses' centres: screws from the back."""
    y = p16.H_MM - BOSS_INSET_MM
    return [(BOSS_INSET_MM, y), (p16.W_MM - BOSS_INSET_MM, y)]


def boss_centres() -> list[tuple[float, float]]:
    return bottom_centres() + top_centres()


def cylinders(dia: float, z0: float, z1: float, centres: list[tuple[float, float]]) -> list[Solid]:
    return [Pos(x, y, z0) * Cylinder(dia / 2, z1 - z0, align=(Align.CENTER, Align.CENTER, Align.MIN))
            for x, y in centres]


def cones(dia0: float, dia1: float, z0: float, z1: float, centres: list[tuple[float, float]]) -> list[Solid]:
    """Cones from dia0 at z0 to dia1 at z1 (z1 > z0)."""
    return [Pos(x, y, z0) * Cone(dia0 / 2, dia1 / 2, z1 - z0, align=(Align.CENTER, Align.CENTER, Align.MIN))
            for x, y in centres]


def support_xys() -> list[tuple[float, float]]:
    """The grid nodes that the posts stand on."""
    side, pitch = ISOGRID_SIDE_MM, ISOGRID_PITCH_MM
    return [(STICKER_XY[0] + u * side, STICKER_XY[1] + j * pitch) for u, j in SUPPORT_NODES]


def posts() -> Solid:
    """The posts, from just above the cover's pads up through the front wall (the shell keeps only what is inside)."""
    bottom = COVER_T_MM + RIB_H_MM + POST_GAP_MM
    return Solid.fuse(*[Pos(x, y, bottom) * Cylinder(POST_DIA_MM / 2, p16.T_MM - bottom,
                                                     align=(Align.CENTER, Align.CENTER, Align.MIN))
                        for x, y in support_xys()])


def cavity() -> Solid:
    """Inside the shell, above the cover: the recess shrunk by the ledge, up to RESIN_WALL_MM under the front's
    recesses; kept RESIN_WALL_MM away from the lock groove; round the bosses."""
    under_front = offset(p16.profile(), amount=-(RESIN_WALL_MM + DETAIL_DEPTH_MM), kind=Kind.ARC)
    below = Pos(p16.W_MM / 2, 0, 0) * Rectangle(p16.W_MM - 2 * RESIN_WALL_MM, 2 * COVER_T_MM + 2)
    section = (under_front + Plane.XZ * below).faces()[0]  # the XZ plane's local y is +z: centred on z 0
    space = up_from(recess(LEDGE_MM), COVER_T_MM, p16.T_MM + 1) & p16.along_height(section, -1, p16.H_MM + 1)
    groove = p16.LOCK_GROOVE.grown(RESIN_WALL_MM)
    keep_out_z0 = LOCK_GROOVE_BOTTOM_Z - RESIN_WALL_MM
    keep_out = p16.through_thickness(groove.face(), keep_out_z0, p16.T_MM + 1)
    hollow = space - keep_out
    near = groove.grown(0.1)
    rounded = [e for e in hollow.edges()
               if near.x0 < e.bounding_box().min.X and e.bounding_box().max.X < near.x1
               and near.y0 < e.bounding_box().min.Y and e.bounding_box().max.Y < near.y1
               and e.bounding_box().min.Z > keep_out_z0 - 0.1]
    hollow = hollow.fillet(KEEP_OUT_ROUND_R_MM, rounded)
    return hollow - cylinders(BOSS_DIA_MM, COVER_T_MM, p16.T_MM, boss_centres()) - posts()


def pilots() -> list[Solid]:
    """The pilot holes into the shell's top bosses, from the cover bosses' pockets, with a lead-in at the mouth."""
    floor = PILOT_FLOOR_Z
    tip = BACK_COUNTERBORE_DEPTH_MM + SCREW_LENGTH_MM
    lead_ins = cones(PILOT_DIA_MM + 2 * PILOT_LEAD_IN_MM + 0.02, PILOT_DIA_MM, floor - 0.01, floor + PILOT_LEAD_IN_MM,
                     top_centres())
    return cylinders(PILOT_DIA_MM, floor - 0.1, tip + PILOT_PAST_TIP_MM, top_centres()) + lead_ins


def cover_bosses() -> list[Solid]:
    """The cover's bosses: the nut bosses at the bottom, the screw bosses at the top."""
    bosses = []
    for top_z, centres in ((NUT_BOSS_TOP_Z, bottom_centres()), (TOP_BOSS_TOP_Z, top_centres())):
        chamfer_z = top_z - COVER_BOSS_CHAMFER_MM
        bosses += cylinders(COVER_BOSS_DIA_MM, COVER_T_MM - 0.01, chamfer_z, centres)
        bosses += cones(COVER_BOSS_DIA_MM, COVER_BOSS_DIA_MM - 2 * COVER_BOSS_CHAMFER_MM, chamfer_z, top_z, centres)
    return bosses


def cover_boss_pockets() -> list[Solid]:
    dia = COVER_BOSS_DIA_MM + 2 * POCKET_SIDE_GAP_MM
    return (cylinders(dia, COVER_T_MM - 0.01, NUT_BOSS_TOP_Z + POCKET_END_GAP_MM, bottom_centres())
            + cylinders(dia, COVER_T_MM - 0.01, TOP_BOSS_TOP_Z + POCKET_END_GAP_MM, top_centres()))


def back_screw_holes() -> list[Solid]:
    """Through the cover's top corners: the counterbores from the back, the clearance holes with a lead-in at their
    entry."""
    floor = BACK_COUNTERBORE_DEPTH_MM
    return (cylinders(COUNTERBORE_DIA_MM, -1, floor, top_centres())
            + cones(SCREW_HOLE_DIA_MM + 2 * CLEARANCE_LEAD_IN_MM + 0.02, SCREW_HOLE_DIA_MM, floor - 0.01,
                    floor + CLEARANCE_LEAD_IN_MM, top_centres())
            + cylinders(SCREW_HOLE_DIA_MM, floor - 0.01, TOP_BOSS_TOP_Z + 1, top_centres()))


def nut_corners_dia() -> float:
    """The nut pockets' hex across its corners."""
    return NUT_POCKET_AF_MM / math.cos(math.radians(30))


def nut_holes() -> list[Solid]:
    """Through the cover's bottom bosses, from the back: the round hole that the nut goes in by, the hex pocket, and the
    clearance hole on to the boss top with a lead-in there (where the screw comes in)."""
    hexes = [p16.through_thickness(Pos(x, y) * RegularPolygon(nut_corners_dia() / 2, 6), NUT_POCKET_Z0 - 0.01,
                                   NUT_POCKET_Z1) for x, y in bottom_centres()]
    top = NUT_BOSS_TOP_Z
    return (cylinders(NUT_HOLE_DIA_MM, -1, NUT_POCKET_Z0, bottom_centres()) + hexes
            + cylinders(SCREW_HOLE_DIA_MM, NUT_POCKET_Z1 - 0.01, top + 1, bottom_centres())
            + cones(SCREW_HOLE_DIA_MM, SCREW_HOLE_DIA_MM + 2 * CLEARANCE_LEAD_IN_MM + 0.02, top - CLEARANCE_LEAD_IN_MM,
                    top + 0.01, bottom_centres()))


def front_screw_holes() -> list[Solid]:
    """Through the shell's bottom bosses, from the cover bosses' pockets: the clearance holes with a lead-in at their
    entry, and the counterbores from the front."""
    floor = COUNTERBORE_FLOOR_Z
    return (cylinders(SCREW_HOLE_DIA_MM, NUT_BOSS_TOP_Z, floor, bottom_centres())
            + cones(SCREW_HOLE_DIA_MM, SCREW_HOLE_DIA_MM + 2 * CLEARANCE_LEAD_IN_MM + 0.02,
                    floor - CLEARANCE_LEAD_IN_MM, floor + 0.01, bottom_centres())
            + cylinders(COUNTERBORE_DIA_MM, floor, p16.T_MM + 1, bottom_centres()))


def heads(dia: float, height: float) -> Solid:
    """Screw heads of this size on the counterbores' floors."""
    return Solid.fuse(*cylinders(dia, COUNTERBORE_FLOOR_Z, COUNTERBORE_FLOOR_Z + height, bottom_centres()))


def isogrid_lines(region: p16.Rect) -> Sketch:
    """The grid's ribs over region: three families of parallel lines, 60 degrees apart, through the sticker centre."""
    reach = math.hypot(region.x1 - region.x0, region.y1 - region.y0) + ISOGRID_SIDE_MM
    count = math.ceil(reach / ISOGRID_PITCH_MM)
    lines = []
    for angle in (0.0, 60.0, 120.0):
        normal = (-math.sin(math.radians(angle)), math.cos(math.radians(angle)))
        for k in range(-count, count + 1):
            offset_mm = k * ISOGRID_PITCH_MM
            centre = (STICKER_XY[0] + offset_mm * normal[0], STICKER_XY[1] + offset_mm * normal[1])
            lines.append(Pos(*centre) * Rot(0, 0, angle) * Rectangle(2 * reach, RIB_T_MM))
    return Sketch() + lines


def rib_pattern() -> Sketch:
    """The ribs seen from the inside: frame, boss collars, sticker ring and grid, clear of the shell, the sticker
    pocket and the label."""
    inside = recess(LEDGE_MM + RIB_CLEARANCE_MM)
    frame = inside.face() - recess(LEDGE_MM + RIB_CLEARANCE_MM + RIB_T_MM).face()
    boss_clear_r = BOSS_DIA_MM / 2 + RIB_CLEARANCE_MM
    collars = [Pos(x, y) * Circle(boss_clear_r + RIB_T_MM) for x, y in boss_centres()]
    ring_r = STICKER_POCKET_DIA_MM / 2 + STICKER_RING_GAP_MM
    ring = Pos(*STICKER_XY) * Circle(ring_r + RIB_T_MM)
    keep_out = ([Pos(x, y) * Circle(boss_clear_r) for x, y in boss_centres()] + [Pos(*STICKER_XY) * Circle(ring_r)]
                + [cover_mark_box().face()])
    post_pads = [Pos(x, y) * Circle(POST_PAD_DIA_MM / 2) for x, y in support_xys()]
    ribs = (isogrid_lines(inside) & inside.face()) + frame + collars + ring + post_pads
    return (ribs - keep_out) & inside.face()


def ribs() -> Solid:
    return p16.through_thickness(rib_pattern(), COVER_T_MM - 0.01, COVER_T_MM + RIB_H_MM)


def cover_mark_box() -> p16.Rect:
    """The label's bounding box, grown by its margin to the ribs."""
    box = cover_mark().bounding_box()
    return p16.Rect(box.min.X, box.min.Y, box.max.X, box.max.Y).grown(COVER_MARK_MARGIN_MM)


def cover_mark() -> Sketch:
    """"P16b", as it reads on the cover's inner face."""
    glyphs = Text("P16b", font_size=MARK_SIZE_MM, font_path=str(FONT_PATH), align=(Align.CENTER, Align.CENTER))
    return Pos(*COVER_MARK_XY) * glyphs


def shell_mark() -> Solid:
    """"P16a" debossed into the front wall's inner face, readable from the open back."""
    glyphs = Text("P16a", font_size=MARK_SIZE_MM, font_path=str(FONT_PATH), align=(Align.CENTER, Align.CENTER))
    face = Pos(p16.W_MM / 2, SHELL_MARK_Y) * mirror(glyphs, about=Plane.YZ, mode=Mode.REPLACE)
    inner_face_depth = RESIN_WALL_MM + DETAIL_DEPTH_MM
    return p16.on_front(face, inner_face_depth + 1, inner_face_depth - MARK_DEPTH_MM)


def shell() -> Solid:
    """P16a."""
    return (p16.cartridge(p16.PrintPose.RESIN) - up_from(recess(0), -1, COVER_T_MM) - cavity()
            - cover_boss_pockets() - pilots() - front_screw_holes() - shell_mark())


def cover() -> Solid:
    """P16b: flat back flush with the shell's, with the side bands' lines, the sticker pocket, the bosses, the
    ribs and "P16b" on its inner face."""
    plate = up_from(recess(COVER_GAP_MM), 0, COVER_T_MM) + cover_bosses() + ribs()
    sticker = p16.through_thickness(p16.circle(p16.W_MM / 2, STICKER_CENTRE_ABOVE_BOTTOM_MM,
                                               STICKER_POCKET_DIA_MM / 2), COVER_T_MM - STICKER_POCKET_T_MM,
                                    COVER_T_MM + 1)
    label = p16.through_thickness(cover_mark(), COVER_T_MM - MARK_DEPTH_MM, COVER_T_MM + 1)
    return (plate - p16.band_lines(p16.PrintPose.RESIN) - p16.back_details(p16.PrintPose.RESIN) - sticker
            - back_screw_holes() - nut_holes() - label)


def letters_area(p16b: Solid, z: float) -> float:
    """The area of the logo panel's letters at z."""
    layer_t = 0.02
    inside_panel = p16.LOGO_PANEL.grown(-1).face()
    return (p16b & p16.through_thickness(inside_panel, z - layer_t / 2, z + layer_t / 2)).volume / layer_t


@dataclass
class Check:
    name: str
    value: float
    limit: float  # value must be at least this

    @property
    def is_ok(self) -> bool:
        return self.value >= self.limit


def checks(p16a: Solid, p16b: Solid) -> list[Check]:
    outside = p16.cartridge(p16.PrintPose.RESIN)
    # The air round the cartridge, within reach of the cavity.
    air = Pos(p16.W_MM / 2, p16.H_MM / 2, p16.T_MM / 2) * Box(p16.W_MM + 4, p16.H_MM + 4, p16.T_MM + 4) - outside
    hollow = cavity()
    # Above the back's lines, ribs and panels: under the cover, they leave the cover's own thickness (checks of their
    # own).
    back_depth = max(p16.ZONE_LINE_DEPTH_MM, p16.BACK_RIB_DEPTH_MM, p16.BACK_PANEL_DEPTH_MM)
    air_over_back = air & Pos(p16.W_MM / 2, p16.H_MM / 2, back_depth + p16.T_MM) * Box(
        p16.W_MM + 4, p16.H_MM + 4, 2 * p16.T_MM)
    # Not behind the back face: the cover closes it.
    air_in_front = air & Pos(p16.W_MM / 2, p16.H_MM / 2, p16.T_MM) * Box(p16.W_MM + 4, p16.H_MM + 4, 2 * p16.T_MM)
    lock_groove = p16.lock_groove(p16.PrintPose.RESIN)
    recess_walls = p16a - up_from(recess(-1), COVER_T_MM - 0.001, p16.T_MM + 1)  # not the ledge
    return [
        Check("cavity to the outside (wall)", hollow.distance_to(air_over_back), RESIN_WALL_MM - 0.05),
        Check("cover under the back lines and ribs",
              COVER_T_MM - max(p16.ZONE_LINE_DEPTH_MM, p16.BACK_RIB_DEPTH_MM), COVER_UNDER_LINES_MM),
        Check("cover between the label panel and the sticker pocket",
              COVER_T_MM - p16.BACK_PANEL_DEPTH_MM - STICKER_POCKET_T_MM, 0.9),
        Check("cover behind the logo panel", COVER_T_MM - p16.BACK_PANEL_DEPTH_MM, COVER_UNDER_LINES_MM),
        Check("letters on the logo panel, at mid-height (mm2)", letters_area(p16b, p16.BACK_PANEL_DEPTH_MM / 2), 100.0),
        Check("letters on the logo panel, near its floor (mm2)",
              letters_area(p16b, p16.BACK_PANEL_DEPTH_MM - 0.05), 100.0),
        Check("cavity to the lock groove", hollow.distance_to(lock_groove), RESIN_WALL_MM - 0.05),
        Check("shell + cover overlap (negated mm3)", -(p16a & p16b).volume, -0.01),
        Check("cover gap round its edge", p16b.distance_to(recess_walls), COVER_GAP_MM - 0.01),
        Check("cover rests on the ledge (negated gap)", -p16b.distance_to(p16a - recess_walls), -0.01),
        Check("back counterbores to the cover's edge", COVER_CORNER_R_MM - COVER_GAP_MM - COUNTERBORE_DIA_MM / 2, 1.0),
        Check("cover under the back heads", UNDER_BACK_HEAD_MM, 1.5),
        Check("thread engaged in the shell (top)", BACK_COUNTERBORE_DEPTH_MM + SCREW_LENGTH_MM - PILOT_FLOOR_Z, 5.0),
        Check("pilots to the sides and front", min(pilot.distance_to(air_in_front) for pilot in pilots()),
              RESIN_WALL_MM - 0.05),
        Check("pilots to the cavity (boss wall)", min(pilot.distance_to(hollow) for pilot in pilots()), 2.0),
        Check("cover bosses' pockets to the cavity",
              min(b.distance_to(hollow) for b in cover_boss_pockets()), RESIN_WALL_MM - 0.05),
        Check("ribs to the shell, but the posts", ribs().distance_to(p16a - posts()), RIB_CLEARANCE_MM - 0.05),
        Check("post tips to their pads, at least", ribs().distance_to(p16a & posts()), POST_GAP_MM - 0.01),
        Check("post tips to their pads, at most (negated)", -ribs().distance_to(p16a & posts()), -POST_GAP_MM - 0.01),
        Check("posts within their pads (negated mm2 outside)",
              -(p16.through_thickness(Sketch() + [Pos(x, y) * Circle(POST_DIA_MM / 2) for x, y in support_xys()], 0, 1)
                - p16.through_thickness(rib_pattern(), 0, 1)).volume, -0.01),
        Check("ribs to the sticker pocket", p16.through_thickness(rib_pattern(), 0, 1).distance_to(
            p16.through_thickness(p16.circle(*STICKER_XY, STICKER_POCKET_DIA_MM / 2), 0, 1)),
              STICKER_RING_GAP_MM - 0.05),
        Check("ribs to the label", p16.through_thickness(rib_pattern(), 0, 1).distance_to(
            p16.through_thickness(cover_mark(), 0, 1)), COVER_MARK_MARGIN_MM - 0.05),
        Check("pilots to the lock groove", min(pilot.distance_to(lock_groove) for pilot in pilots()),
              RESIN_WALL_MM - 0.05),
        Check("front screw holes to the cavity", min(h.distance_to(hollow) for h in front_screw_holes()),
              RESIN_WALL_MM - 0.05),
        # The counterbores open onto the front: their walls are checked up to their floors.
        Check("front screw holes to the sides",
              min(h.distance_to(air_in_front) for h in [*cover_boss_pockets(),
                                                        *cylinders(COUNTERBORE_DIA_MM, COVER_T_MM,
                                                                   COUNTERBORE_FLOOR_Z, bottom_centres())]),
              RESIN_WALL_MM - 0.05),
        # Above the recess: there, the cover's own edge is nearer.
        Check("cover bosses' tops to the shell",
              (Solid.fuse(*cover_bosses()) - up_from(recess(-1), 0, COVER_T_MM + 0.5)).distance_to(p16a),
              POCKET_END_GAP_MM - 0.01),
        # A POCKET_SIDE_GAP_MM away from the recess below and from the pockets' ends: their sides alone.
        Check("cover bosses' sides to the shell",
              min(b.distance_to(p16a) for b in cylinders(COVER_BOSS_DIA_MM, COVER_T_MM + POCKET_SIDE_GAP_MM,
                                                         PILOT_FLOOR_Z - POCKET_SIDE_GAP_MM, boss_centres())),
              POCKET_SIDE_GAP_MM - 0.01),
        Check("nut boss wall (at the hex's corners)", (COVER_BOSS_DIA_MM - nut_corners_dia()) / 2, 1.4),
        Check("nut fits its way in (round hole over the hex's corners)", NUT_HOLE_DIA_MM - nut_corners_dia(), 0.1),
        Check("nut holes to the cover's edge", COVER_CORNER_R_MM - COVER_GAP_MM - NUT_HOLE_DIA_MM / 2, 1.0),
        Check("screw tip through the nut (past its back face)",
              NUT_POCKET_Z1 - NUT_H_MM - SCREW_TIP_Z, SCREW_PAST_NUT_MM - 0.2),
        Check("cover between the nut and the shell", COVER_OVER_NUT_MM, 1.5),
        Check("socket heads 0.5 below the front (negated mm3 proud)",
              -(heads(SOCKET_HEAD_DIA_MM, SOCKET_HEAD_H_MM + HEAD_UNDER_FRONT_MM) - outside).volume, -0.01),
        # Fused first: the chained cuts give a negative volume.
        Check("outside unchanged (negated mm3 missing)",
              -(outside - Solid.fuse(p16a, p16b, up_from(recess(0), -1, COVER_T_MM), hollow, *pilots(),
                                     *cover_boss_pockets(), *front_screw_holes(), shell_mark())).volume,
              -1.0),
    ]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("out_dir", type=Path)
    parser.add_argument("--stl", action="store_true", help="also write STL meshes (fine, for the slicer and checks)")
    args = parser.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    parts = {"P16a_cartridge_resin_shell": shell(), "P16b_cartridge_resin_cover": cover()}
    for stem, part in parts.items():
        p16.check_solid(part, stem)
        export_step(part, args.out_dir / f"{stem}.step")
        if args.stl:
            export_stl(part, args.out_dir / f"{stem}.stl", tolerance=0.005, angular_tolerance=0.05)
        size = part.bounding_box().size
        print(f"{stem}: {size.X:.1f} x {size.Y:.1f} x {size.Z:.1f} mm, {part.volume / 1000:.1f} cm3")
    for check in checks(*parts.values()):
        print(f"{'ok  ' if check.is_ok else 'FAIL'} {check.name}: {check.value:.2f} (needs {check.limit:.2f})")


if __name__ == "__main__":
    main()
