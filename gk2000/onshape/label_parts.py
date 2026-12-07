#!/usr/bin/env python3
"""Debosses each printed part's number (P4, P7b...) into a hidden flat face, so loose parts can be told apart.

Works on the print-orientation STEPs written by orient.py (bed at Z 0). By default the label goes on the bed face: on
almost every part it is hidden once assembled (against U6 or a panel, inside the unit, or a glue face). Parts with a
small bed face (under ~700 mm2), which needs all its adhesion, use another hidden flat face listed in
`INSTALLED_FACES` when one fits a label of at least 4.5 (P7b has none and keeps it on the bed). The
text reads correctly seen from outside the face. It goes where it fits largest, at the best of a few angles, with a
margin to every edge and hole. Parts too small for the smallest size are left unlabelled.

Usage: uv run --with build123d --with trimesh --with shapely --with numpy python label_parts.py STEP_DIR OUT_DIR
(STEP_DIR holds <stem>.step; the matching <stem>_print.stl files in exports/build-b give the bed outline.)
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import trimesh
from build123d import Align, BuildPart, BuildSketch, Locations, Mode, Plane, Rot, Text, export_step, extrude, import_step
from shapely import affinity
from shapely.geometry import Point, Polygon, box
from shapely.ops import polylabel, unary_union

STL_DIR = Path(__file__).resolve().parent.parent / "exports" / "build-b"
FONT_PATH = "/usr/share/fonts/rounded-mplus-1c/MPLUSRounded1c-ExtraBold.ttf"
CAP_PER_FONT_SIZE = 0.75
DEPTH_MM = 0.4
"""Two 0.2 layers."""
SECTION_INSET_MM = 0.05
"""The face outline is taken this far inside the face."""
INSTALLED_FACES = {
    "P2BL_corner_back": (0.0, 0.0, 1.0),
    "P2BR_corner_back": (0.0, 0.0, 1.0),
    "P2FL_corner_front": (-1.0, 0.0, 0.0),
    "P2FR_corner_front": (1.0, 0.0, 0.0),
    "P6_cable_anchor": (0.0, 1.0, 0.0),
    "P7a_usbc_inlet_insert": (0.0, 0.0, -1.0),
    "P8C_seam_block": (0.0, 0.0, -1.0),
    "P8L_bolt_block": (0.0, 0.0, -1.0),
    "P8R_bolt_block": (0.0, 0.0, -1.0),
}
"""Labelled on another face than the bed: that face's outward normal in the installed frame. P2B: ledge top; P2F:
side-wall glue face (their only other face that fits); P6: back face; P7a: its U6 face; P8: lower end of the U3 leg."""
MARGIN_MM = 1.2
"""Kept between the text and any edge or hole of the face."""
CAPS_MM = [8.0, 7.0, 6.0, 5.0, 4.5, 4.0, 3.5, 3.0]
"""Cap heights tried, largest first; 3.5 keeps the strokes ~0.65 wide, enough for holes in the first layers."""
ANGLES_DEG = [0, 90] + [a for a in range(-75, 90, 15) if a not in (0,)]
GRID_MM = 1.0
"""Candidate label centres are sampled on this grid inside the bed face, most inland first."""


@dataclass(frozen=True)
class Placement:
    x_mm: float
    y_mm: float
    angle_deg: float
    cap_mm: float


def label_of(stem: str) -> str:
    """Part number from a file stem: P7b_inlet_clamp -> P7b."""
    return stem.split("_")[0]


@dataclass(frozen=True)
class Face:
    """A flat outer face in the print frame: points p with p . normal = offset_mm; (x_dir, y_dir) span it, seen from
    outside (normal = x_dir x y_dir)."""

    normal: np.ndarray
    offset_mm: float
    x_dir: np.ndarray
    y_dir: np.ndarray


def print_rotation(stem: str) -> np.ndarray:
    """Rotation from the installed to the print frame, from the STL pair (same vertex order)."""
    a = np.asarray(trimesh.load(str(STL_DIR / f"{stem}.stl"), process=False).vertices)
    b = np.asarray(trimesh.load(str(STL_DIR / f"{stem}_print.stl"), process=False).vertices)
    u, _, vt = np.linalg.svd((a - a.mean(0)).T @ (b - b.mean(0)))
    d = np.sign(np.linalg.det(vt.T @ u.T))
    return vt.T @ np.diag([1, 1, d]) @ u.T


def label_face(stem: str, mesh: trimesh.Trimesh) -> Face:
    normal = np.array([0.0, 0.0, -1.0])
    if stem in INSTALLED_FACES:
        normal = print_rotation(stem) @ np.array(INSTALLED_FACES[stem])
    offset = float((np.asarray(mesh.vertices) @ normal).max())
    axis = np.eye(3)[np.argmin(np.abs(normal))]
    x_dir = axis - normal * (axis @ normal)
    x_dir /= np.linalg.norm(x_dir)
    return Face(normal, offset, x_dir, np.cross(normal, x_dir))


def face_region(mesh: trimesh.Trimesh, face: Face) -> Polygon:
    """Outline of the face (holes included) in its (x_dir, y_dir) coordinates."""
    section = mesh.section(plane_origin=face.normal * (face.offset_mm - SECTION_INSET_MM), plane_normal=face.normal)
    if section is None:
        raise ValueError("nothing at the label face")
    planar, to_3d = section.to_2D()
    x, y, t0, t1, tt = face.x_dir, face.y_dir, to_3d[:3, 0], to_3d[:3, 1], to_3d[:3, 3]
    matrix = [x @ t0, x @ t1, y @ t0, y @ t1, x @ tt, y @ tt]
    return unary_union([affinity.affine_transform(p, matrix) for p in planar.polygons_full])


def text_footprint(text: str, cap_mm: float) -> Polygon:
    """Text outline at the origin, as a shapely box with the glyphs' extents."""
    with BuildSketch() as sk:
        Text(text, font_size=cap_mm / CAP_PER_FONT_SIZE, font_path=FONT_PATH, align=(Align.CENTER, Align.CENTER))
    bb = sk.sketch.bounding_box()
    return box(bb.min.X, bb.min.Y, bb.max.X, bb.max.Y)


def place(text: str, region: Polygon) -> Placement | None:
    """Largest cap height / angle whose text box (plus margin) fits in the face region."""
    inner = region.buffer(-MARGIN_MM)
    if inner.is_empty:
        return None
    parts = [inner] if inner.geom_type == "Polygon" else list(inner.geoms)
    centres = []
    for part in parts:
        centres.append(polylabel(part, tolerance=0.1))
        x0, y0, x1, y1 = part.bounds
        centres += [pt for pt in (Point(x, y) for x in np.arange(x0, x1, GRID_MM) for y in np.arange(y0, y1, GRID_MM))
                    if part.contains(pt)]
    centres.sort(key=lambda c: -inner.exterior.distance(c) if inner.geom_type == "Polygon" else 0)
    for cap in CAPS_MM:
        footprint = text_footprint(text, cap)
        for centre in centres:
            for angle in ANGLES_DEG:
                shape = affinity.translate(affinity.rotate(footprint, angle, origin=(0, 0)), centre.x, centre.y)
                if inner.contains(shape):
                    return Placement(centre.x, centre.y, angle, cap)
    return None


def deboss(step: Path, text: str, face: Face, p: Placement):
    """The part with `text` cut DEPTH_MM into `face`, reading correctly from outside it."""
    solid = import_step(str(step))
    plane = Plane(origin=tuple(face.normal * face.offset_mm), x_dir=tuple(face.x_dir), z_dir=tuple(face.normal))
    with BuildPart() as cutter:
        with BuildSketch(plane.offset(0.1)):
            with Locations((p.x_mm, p.y_mm)):
                with Locations(Rot(0, 0, p.angle_deg)):
                    Text(text, font_size=p.cap_mm / CAP_PER_FONT_SIZE, font_path=FONT_PATH,
                         align=(Align.CENTER, Align.CENTER), mode=Mode.ADD)
        extrude(amount=-(DEPTH_MM + 0.1))
    return solid - cutter.part


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("step_dir", type=Path)
    ap.add_argument("out_dir", type=Path)
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    for step in sorted(args.step_dir.glob("*.step")):
        stem = step.stem
        text = label_of(stem)
        mesh = trimesh.load(str(STL_DIR / f"{stem}_print.stl"))
        face = label_face(stem, mesh)
        placement = place(text, face_region(mesh, face))
        out = args.out_dir / step.name
        if placement is None:
            out.write_bytes(step.read_bytes())
            print(f"{stem}: too small, no label")
            continue
        export_step(deboss(step, text, face, placement), str(out))
        print(f"{stem}: '{text}' cap {placement.cap_mm} at ({placement.x_mm:.1f}, {placement.y_mm:.1f}), "
              f"{placement.angle_deg} deg")


if __name__ == "__main__":
    main()
