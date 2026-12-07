#!/usr/bin/env python3
"""P12 volume knob for the PAM8403 amp's pot (6 mm, 18-tooth knurled shaft), GameKid 2000 build B.

Flower-shaped grip with a raised pointer on top, for a filament colour change at the pointer's base layer.
Modelled in print orientation: the knob's underside (open nut recess) on the bed, Z up = away from the panel.

Stack along the shaft, from P3's front face: nut 0..3.0 (thread end at 3.0), knob underside at KNOB_GAP_MM,
shaft tip at SHAFT_TIP_MM.

Usage: uv run --with build123d --with trimesh python knob.py OUT_DIR [--bore-mm 6.0]
(writes P12_volume_knob.stl/.step and P12_knob_bore_coupon.stl, rings with 1..5 notches for 5.6..6.0 bores)
"""

from __future__ import annotations

import argparse
import math
from pathlib import Path

import trimesh
from build123d import (
    Axis,
    Box,
    BuildPart,
    BuildSketch,
    Circle,
    Cone,
    Cylinder,
    Locations,
    Mode,
    Plane,
    PolarLocations,
    Polygon,
    Pos,
    insert,
    chamfer,
    export_step,
    export_stl,
    extrude,
    fillet,
)

LAYER_MM = 0.2
KNOB_GAP_MM = 1.0
"""Knob underside above P3's front face."""
NUT_TOP_MM = 3.0
"""Thread end above P3's front face (5 thread - 2.0 web); the nut ends flush with it at most."""
SHAFT_TIP_MM = 13.0
"""Shaft tip above P3's front face (~10 past the 3.0 of thread)."""
NUT_ACROSS_CORNERS_MM = 11.55
"""10 mm across flats."""
RECESS_CLEARANCE_MM = 0.4
"""Per side, over the nut's corners and above its top."""
BORE_END_CLEARANCE_MM = 0.6
TOP_CAP_MM = 1.8
"""Plastic above the bore's end."""
CORE_RADIUS_MM = 7.8
"""Valleys between the lobes: 7.8 - the nut recess radius 6.2 leaves a 1.6 skirt wall (4 lines)."""
LOBE_COUNT = 8
LOBE_RADIUS_MM = 2.2
LOBE_CENTRE_MM = 6.8
"""Lobe circles' centre radius: envelope 6.8 + 2.2 = 9.0, an 18 mm knob."""
TOP_FILLET_MM = 2.0
BED_CHAMFER_MM = 0.4
POINTER_HEIGHT_MM = 1.0
"""Raised pointer on top: change filament at its base layer."""
COUPON_BORES_MM = [5.6, 5.7, 5.8, 5.9, 6.0]
STL_WELD_DIGITS = 4
"""Vertices closer than 1e-4 mm are merged when writing an STL."""


def round_to_layer(value_mm: float) -> float:
    return round(value_mm / LAYER_MM) * LAYER_MM


def flower(radius_offset_mm: float = 0.0) -> BuildSketch:
    with BuildSketch() as sk:
        Circle(CORE_RADIUS_MM + radius_offset_mm)
        with PolarLocations(LOBE_CENTRE_MM, LOBE_COUNT):
            Circle(LOBE_RADIUS_MM + radius_offset_mm)
    return sk


def pointer_outline() -> list[tuple[float, float]]:
    """Teardrop from the centre towards the lobe at +X: round head 2.4 at the centre, tip on the flat top (0.5 inside
    the top fillet's start at the valleys)."""
    head_r = 2.4
    tip_x = CORE_RADIUS_MM - TOP_FILLET_MM - 0.5
    # Tangent points from the tip to the head circle.
    d = tip_x
    a = math.acos(head_r / d)
    pts = [(tip_x, 0.0)]
    for i in range(25):
        t = a + (2 * math.pi - 2 * a) * i / 24
        pts.append((head_r * math.cos(t), head_r * math.sin(t)))
    return pts


def knob(bore_mm: float):
    height = round_to_layer(SHAFT_TIP_MM - KNOB_GAP_MM + BORE_END_CLEARANCE_MM + TOP_CAP_MM)
    recess_r = NUT_ACROSS_CORNERS_MM / 2 + RECESS_CLEARANCE_MM
    recess_h = round_to_layer(NUT_TOP_MM - KNOB_GAP_MM + RECESS_CLEARANCE_MM)
    bore_r = bore_mm / 2
    bore_top = round_to_layer(SHAFT_TIP_MM - KNOB_GAP_MM + BORE_END_CLEARANCE_MM)
    with BuildPart() as part:
        insert(flower().sketch)
        extrude(amount=height)
        fillet(part.edges().group_by(Axis.Z)[-1], radius=TOP_FILLET_MM)
        chamfer(part.edges().group_by(Axis.Z)[0], length=BED_CHAMFER_MM)
        # Nut recess open on the bed, its roof a 45 deg cone down to the bore (no bridge).
        with Locations(Pos(0, 0, recess_h / 2)):
            Cylinder(recess_r, recess_h, mode=Mode.SUBTRACT)
        cone_h = recess_r - bore_r
        with Locations(Pos(0, 0, recess_h + cone_h / 2)):
            Cone(recess_r, bore_r, cone_h, mode=Mode.SUBTRACT)
        # Blind bore up to past the shaft tip; its flat end is a short (bore-wide) hidden bridge.
        with Locations(Pos(0, 0, bore_top / 2)):
            Cylinder(bore_r, bore_top, mode=Mode.SUBTRACT)
        # Recess mouth on the bed: elephant's foot chamfer.
        with Locations(Pos(0, 0, BED_CHAMFER_MM / 2)):
            Cone(recess_r + BED_CHAMFER_MM, recess_r, BED_CHAMFER_MM, mode=Mode.SUBTRACT)
        # Raised pointer on the flat top (inside the fillet).
        with BuildSketch(Plane.XY.offset(height)):
            Polygon(*pointer_outline(), align=None)
        extrude(amount=POINTER_HEIGHT_MM)
    return part.part, height


def coupon():
    """Rings 10 OD x 6 tall, one per bore size, joined by a strip; size marks are 1..5 notches."""
    with BuildPart() as part:
        for i, d in enumerate(COUPON_BORES_MM):
            with Locations(Pos(i * 12.0, 0, 3)):
                Cylinder(5, 6)
                Cylinder(d / 2, 6, mode=Mode.SUBTRACT)
        with Locations(Pos(24, -6, 1)):
            Box(58, 3, 2)
        # Size marks: ring i gets i + 1 notches in the strip's outer edge.
        for i in range(len(COUPON_BORES_MM)):
            for k in range(i + 1):
                with Locations(Pos(i * 12.0 - 2 + k * 1.2, -7.2, 1)):
                    Box(0.6, 1.0, 3, mode=Mode.SUBTRACT)
    return part.part


def write_stl(shape, path: Path) -> None:
    """STL with the tessellation seams welded: OCCT leaves 1e-4 mm gaps where the top fillet meets the lobes."""
    export_stl(shape, str(path))
    mesh = trimesh.load(str(path), process=False)
    mesh.merge_vertices(digits_vertex=STL_WELD_DIGITS)
    mesh.update_faces(mesh.nondegenerate_faces())
    mesh.remove_unreferenced_vertices()
    if not mesh.is_watertight:
        raise RuntimeError(f"{path.name}: mesh still open after welding")
    mesh.export(str(path))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path)
    ap.add_argument("--bore-mm", type=float, default=6.0)
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    body, height = knob(args.bore_mm)
    bb = body.bounding_box()
    print(f"knob {bb.size.X:.2f} x {bb.size.Y:.2f} x {bb.size.Z:.2f}, volume {body.volume:.0f} mm3; "
          f"colour change at Z {height:.2f} (layer {round(height / LAYER_MM) + 1})")
    write_stl(body, args.out_dir / "P12_volume_knob.stl")
    export_step(body, str(args.out_dir / "P12_volume_knob.step"))
    write_stl(coupon(), args.out_dir / "P12_knob_bore_coupon.stl")


if __name__ == "__main__":
    main()
