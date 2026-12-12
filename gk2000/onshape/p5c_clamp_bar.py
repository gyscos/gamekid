#!/usr/bin/env python3
"""P5c, mini PC clamp bar of GameKid 2000 (build B): a bar over the PC top with a leg down to the back bottom cleat.

Everything is modelled in the unit frame (X along the width, Y front to back, Z up, mm). The front end is bolted
down into the P5a tower (M3 into its insert). The leg stands on the back bottom cleat, and an open pad at its foot,
beside the bar (+X), is screwed down into the cleat: the screw head sits on top of the pad, in plain view from above.

It prints on its side, the -X face on the bed (print Z = X), so the layers run along both the bar and the leg; the
pad then stands on the print's top face. Both holes are horizontal in the print: flat-topped teardrops towards +X.

Usage: uv run --with build123d python p5c_clamp_bar.py [OUT_DIR]
Writes to OUT_DIR (default exports/build-b): P5c_pc_clamp_bar.stl (installed), P5c_pc_clamp_bar_print.stl and
P5c_pc_clamp_bar_print.step (print orientation, bed at Z 0).
"""

from __future__ import annotations

import argparse
from pathlib import Path

from build123d import Part, Plane, Polygon, chamfer, export_step, extrude, fillet
from p7_inlet import EXPORT_DIR, bore, labelled, write_stl

# ----------------------------------------------------------------------------- cabinet and PC (given: holders.fs)

SHEET_MM = 5.16
CLEAT_SIZE_MM = 12.0
BACK_CLEAT_Y_MM = 132.84
"""Front face of the back bottom cleat."""
CLEAT_MARGIN_MM = 0.5
"""Kept between the leg and the hand-cut cleat's front and back faces."""
PC_X_MM = 110.0
PC_Y_MM = 15.0
PC_LX_MM = 102.5
PC_H_MM = 39.9
BODY_CLEAR_MM = 0.5
RAIL_H_MM = 4.84
"""P5 rails under the PC."""
HOLDER_WALL_T_MM = 8.0
"""P5a front wall and tower thickness (Y); the tower's insert is on its mid line."""
BOLT_HOLE_D_MM = 3.4

# ----------------------------------------------------------------------------- process

EDGE_ROUND_MM = 1.0
"""Fillet on the edges that are vertical in the print (parallel to X)."""
SMALL_EDGE_ROUND_MM = 0.5
BED_CHAMFER_MM = 0.4
SCREW_LEAD_IN_MM = 0.5

# ----------------------------------------------------------------------------- design choices

PAD_GAP_MM = 1.0
"""Bar underside above the PC top: room for a felt strip (1.5 to 3 thick uncompressed)."""
CLAMP_W_MM = 20.0
CLAMP_T_MM = 6.0
LEG_ROOT_ROUND_MM = 2.0
"""Inside corner between the bar underside and the leg, where the bar's preload bends the leg."""
PAD_T_MM = 3.0
"""Pad thickness under the screw head: a screw 8 long under the head still gets 5 into the cleat."""
PAD_SCREW_OFFSET_MM = 9.0
"""Screw axis from the leg's +X face: a 1/4 in bit holder (dia ~11) passes beside the bar."""
PAD_END_MM = 6.0
"""Pad past the screw axis."""
PAD_GUSSET_MM = 4.0
"""45 deg gusset from the pad top up the leg face; it leaves a flat of radius 5 around the screw axis."""
GUSSET_INSET_MM = 1.0
"""Gusset sides inside the pad's side faces: clear of the fillets on the pad's top edges."""
PART_NAME = "P5c Mini PC clamp bar"
STEM = "P5c_pc_clamp_bar"

# ----------------------------------------------------------------------------- derived

X0_MM = PC_X_MM + PC_LX_MM / 2 - CLAMP_W_MM / 2
"""The bed face (-X)."""
X1_MM = X0_MM + CLAMP_W_MM
FRONT_Y_MM = PC_Y_MM - BODY_CLEAR_MM - HOLDER_WALL_T_MM
BOLT_XY_MM = (X0_MM + CLAMP_W_MM / 2, FRONT_Y_MM + HOLDER_WALL_T_MM / 2)
BAR_BOTTOM_Z_MM = SHEET_MM + RAIL_H_MM + PC_H_MM + PAD_GAP_MM
BAR_TOP_Z_MM = BAR_BOTTOM_Z_MM + CLAMP_T_MM
CLEAT_TOP_Z_MM = SHEET_MM + CLEAT_SIZE_MM
LEG_Y_MM = (BACK_CLEAT_Y_MM + CLEAT_MARGIN_MM, BACK_CLEAT_Y_MM + CLEAT_SIZE_MM - CLEAT_MARGIN_MM)
PAD_TOP_Z_MM = CLEAT_TOP_Z_MM + PAD_T_MM
PAD_SCREW_XY_MM = (X1_MM + PAD_SCREW_OFFSET_MM, (LEG_Y_MM[0] + LEG_Y_MM[1]) / 2)
PAD_END_X_MM = PAD_SCREW_XY_MM[0] + PAD_END_MM
CUT_MARGIN_MM = 1.0
X_DIR = (1, 0, 0)
Y_DIR = (0, 1, 0)



def yz_plane(x: float) -> Plane:
    """Sketch plane at X = `x` with (u, v) = (Y, Z)."""
    return Plane(origin=(x, 0, 0), x_dir=(0, 1, 0), z_dir=(1, 0, 0))


def zx_plane(y: float) -> Plane:
    """Sketch plane at Y = `y` with (u, v) = (Z, X)."""
    return Plane(origin=(0, y, 0), x_dir=(0, 0, 1), z_dir=(0, 1, 0))


def rounded(profile, radius: float, corners: list[tuple[float, float]]):
    """`profile` with a fillet on those of its corners (u, v) listed in `corners`."""
    picked = [v for v in profile.vertices() if any(abs(v.X - u) < 1e-6 and abs(v.Y - w) < 1e-6 for u, w in corners)]
    if len(picked) != len(corners):
        raise ValueError(f"{len(corners)} corners asked, {len(picked)} found")
    return fillet(picked, radius=radius)


def bar_and_leg() -> Part:
    """The L profile (Y, Z) across the bar's width."""
    y0, (leg_y0, leg_y1) = FRONT_Y_MM, LEG_Y_MM
    root = (leg_y0, BAR_BOTTOM_Z_MM)
    outer = [
        (y0, BAR_BOTTOM_Z_MM),
        (leg_y0, CLEAT_TOP_Z_MM),
        (leg_y1, CLEAT_TOP_Z_MM),
        (leg_y1, BAR_TOP_Z_MM),
        (y0, BAR_TOP_Z_MM),
    ]
    profile = Polygon(outer[0], root, *outer[1:], align=None)
    profile = rounded(rounded(profile, LEG_ROOT_ROUND_MM, [root]), EDGE_ROUND_MM, outer)
    return extrude(yz_plane(X0_MM) * profile, amount=CLAMP_W_MM, dir=X_DIR)


def pad() -> Part:
    """The screw pad on the cleat, beside the leg, and its gusset up the leg face."""
    (y0, y1), z0, z1 = LEG_Y_MM, CLEAT_TOP_Z_MM, PAD_TOP_Z_MM
    profile = Polygon((y0, z0), (y1, z0), (y1, z1), (y0, z1), align=None)
    profile = rounded(profile, EDGE_ROUND_MM, [(y0, z0), (y1, z0)])
    profile = rounded(profile, SMALL_EDGE_ROUND_MM, [(y0, z1), (y1, z1)])
    plate = extrude(yz_plane(X1_MM) * profile, amount=PAD_END_X_MM - X1_MM, dir=X_DIR)
    wedge = Polygon((z1, X1_MM), (z1, X1_MM + PAD_GUSSET_MM), (z1 + PAD_GUSSET_MM, X1_MM), align=None)
    gusset = extrude(zx_plane(y0 + GUSSET_INSET_MM) * wedge, amount=y1 - y0 - 2 * GUSSET_INSET_MM, dir=Y_DIR)
    return plate + gusset


def screw_hole(xy: tuple[float, float], top_z: float, depth: float) -> Part:
    """Teardrop hole down from a top face (point towards +X, the print's up), with a lead-in at its mouth."""
    top = Plane(origin=(*xy, top_z), x_dir=(0, -1, 0), z_dir=(0, 0, 1))
    return bore(top, BOLT_HOLE_D_MM, depth + CUT_MARGIN_MM, SCREW_LEAD_IN_MM)


def clamp_bar() -> Part:
    body = bar_and_leg() + pad()
    bed_edges = [e for e in body.edges() if abs(e.bounding_box().max.X - X0_MM) < 1e-6]
    body = chamfer(bed_edges, length=BED_CHAMFER_MM)
    return body - screw_hole(BOLT_XY_MM, BAR_TOP_Z_MM, CLAMP_T_MM) - screw_hole(PAD_SCREW_XY_MM, PAD_TOP_Z_MM, PAD_T_MM)


def to_print(part: Part) -> Part:
    """Lay the part on its -X face: print (x, y, z) = (Y, Z, X) from the part's minimum corner."""
    corner = Plane(origin=(X0_MM, FRONT_Y_MM, CLEAT_TOP_Z_MM), x_dir=(0, 1, 0), z_dir=(1, 0, 0))
    return corner.to_local_coords(part)


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path, nargs="?", default=EXPORT_DIR)
    args = ap.parse_args()
    part = clamp_bar()
    if not part.is_valid or len(part.solids()) != 1:
        raise RuntimeError(f"P5c is not one valid solid ({len(part.solids())} solids)")
    write_stl(part, args.out_dir / f"{STEM}.stl")
    printed = to_print(part)
    write_stl(printed, args.out_dir / f"{STEM}_print.stl")
    export_step(labelled(printed, PART_NAME), str(args.out_dir / f"{STEM}_print.step"))

    bb = part.bounding_box()
    print(f"P5c: X {bb.min.X:.2f}..{bb.max.X:.2f}  Y {bb.min.Y:.2f}..{bb.max.Y:.2f}  Z {bb.min.Z:.2f}..{bb.max.Z:.2f}  "
          f"volume {part.volume / 1000:.2f} cm3")
    print(f"tower bolt at (X, Y) {BOLT_XY_MM}; bar Z {BAR_BOTTOM_Z_MM:.2f}..{BAR_TOP_Z_MM:.2f}")
    print(f"pad: X {X1_MM:.2f}..{PAD_END_X_MM:.2f}  Z {CLEAT_TOP_Z_MM:.2f}..{PAD_TOP_Z_MM:.2f}; "
          f"screw at (X, Y) {PAD_SCREW_XY_MM}")


if __name__ == "__main__":
    main()
