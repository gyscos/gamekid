#!/usr/bin/env python3
"""FDM printability report for STL files already in print orientation (bed = lowest Z, mm).

For each file it reports (default rules: no supports, overhangs <= 45 deg, bridges <= 20 mm, walls >= 2.4 mm;
--max-bridge-mm and --min-wall-mm change the limits):
- bounding box, print height and which printers it fits;
- first-layer contact area;
- downward-facing facets steeper than 45 deg (normal z < -0.7) above the bed, grouped into connected regions
  with their area, height and steepest angle;
- flat roofs inside those regions: how far they reach from anchored edges, the bridge span needed where that
  reach exceeds a short ledge, and whether anything holds them at all ("floating" = needs support);
- with --walls: walls thinner than 2.4 mm in horizontal sections;
- with --slicer: where PrusaSlicer prints over air without supports, and where it would generate support, as zones
  in the STL's own coordinates.

An edge of a flat roof is "anchored" when the face beyond it runs down from it (a wall or slope printed before
the roof), and "free" when that face runs up (e.g. a smaller hole continuing above a counterbore step).

The geometric checks give metrics (spans, reaches, angles) but miss what only a slicer sees: 45 deg slopes whose
lowest edge starts in mid-air, islands, and roofs that cannot be bridged in one direction (a roof with a hole).
--slicer slices each file twice with PrusaSlicer (--slicer-pass runs only one of them):
- supports off, as the part will be printed: zones of overhang perimeters (perimeters PrusaSlicer finds not resting
  enough on the layer below, so printed over air; plain 45 deg slopes stay quiet) with their Z range, XY box and
  extruded length, zones under MIN_ZONE_LENGTH_MM ignored. This is the "will it print as designed" list. Each zone
  says whether it borders a bridge (a perimeter across a bridged gap, fine; or around a hole in a bridged roof) or
  is free (a steep or free edge). Bridge infill zones are listed for information with their bridge direction
  (dominant line angle from the X axis), which tells whether a roof with a hole is bridged across or along the hole.
- supports on (automatic support, the conservative second opinion: PrusaSlicer supports some areas that print fine
  without it and judges bridge anchoring cautiously): every support zone (support extrusions connected in XY across
  nearby layers) with its Z range, its footprint, and its contacts (connected support interface: where the part
  rests on it, at what height). PrusaSlicer grows support beyond the overhang (first layer 3 mm wider, contacts up
  to ~3 mm past an overhang edge), so locate features by the contact's centre and height.
Heights are in the STL's Z: support zones from the top of their layers, supports-off zones from the bottom of their
lowest layer (the height of the surface printed over air) to the top of their highest. The supports-off pass uses
solid infill so that bridge infill is only bridges over air. XY positions are in the STL's own coordinates:
PrusaSlicer centres the mesh's XY bounding box on the bed, so the offset is the bed centre minus that box's centre (a
WARNING flags a part printed off centre).

PrusaSlicer notes (2.9.7): it runs on built-in defaults plus explicit options, because loading the Voron
printer/print profiles from ~/.config/PrusaSlicer segfaults (exit 139). The default 200 x 200 bed rejects
larger parts ("All objects are outside of the print volume", exit 0 and no G-code), so the bed is set to
400 x 400 with the part centred at (200, 200) and a 400 mm print height.

Usage: print_check.py [--walls] [--wall-step-mm 1.0] [--min-wall-mm 2.4] [--max-bridge-mm 20]
                      [--slicer] [--slicer-pass {both,supports,overhangs}] [--support-threshold-deg 40]
                      FILE.stl [...]

Needs numpy, trimesh, shapely and scipy (trimesh's graph engine), e.g.
`uv run --with numpy --with trimesh --with shapely --with scipy print_check.py ...`, and prusa-slicer on PATH for
--slicer.
"""

from __future__ import annotations

import argparse
import enum
import math
import shutil
import signal
import subprocess
import sys
import tempfile
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from pathlib import Path

import numpy as np
import shapely
import trimesh
from shapely.geometry import LineString, MultiLineString, Polygon
from shapely.ops import unary_union

BED_TOLERANCE_MM = 0.05
"""Facets whose vertices all lie this close to the lowest Z are first-layer (bed) facets."""
OVERHANG_NZ = -0.7
"""Facets with a normal Z below this are steeper than ~45 deg from vertical (45 deg itself is -0.707)."""
FLAT_ROOF_NZ = -0.985
"""Facets with a normal Z below this (within ~10 deg of horizontal) count as flat roofs (bridges)."""
MAX_OVERHANG_DEG = 45.0
ANGLE_TOLERANCE_DEG = 0.5
"""Slopes up to MAX_OVERHANG_DEG + this are reported as 45 deg slopes (tessellation rounding)."""
DEFAULT_MAX_BRIDGE_MM = 20.0
DEFAULT_MIN_WALL_MM = 2.4
EDGE_HEIGHT_TOLERANCE_MM = 1e-3
"""Height difference below which a neighbouring facet counts as level with a roof edge."""
SPAN_GRID_POINTS = 600
"""Approximate number of sample points used to measure one roof's span."""
SPAN_GRID_MIN_STEP_MM = 0.05
RAY_STEP_DEG = 10
"""Ray directions used to find each roof point's chords (must divide 180)."""
ANCHOR_HIT_TOLERANCE_MM = 0.02
"""A ray hit this close to an anchored edge counts as anchored."""
MAX_LEDGE_MM = 2.0
"""Roof points this close to an anchored edge count as held (short cantilever); farther ones need a bridge."""
WALL_TOLERANCE_MM = 0.05
"""Walls this much under the minimum wall still pass (tessellation)."""
THIN_MIN_AREA_MM2 = 1.0
"""Thin-wall pieces smaller than this in a section are ignored (corner rounding of the opening test)."""
THIN_MIN_THICKNESS_MM = 0.6
"""Thin-wall pieces thinner than this are ignored (sharp corners and chamfer tips, not walls)."""
THIN_GROUP_GRID_MM = 2.0
"""Thin-wall pieces whose centres round to the same cell of this size are merged across sections."""
DEFAULT_WALL_STEP_MM = 1.0
SECTION_DECIMALS = 6
"""Section segment ends are rounded to this many decimals (mm) so neighbouring segments join."""

PRUSA_SLICER = "prusa-slicer"
SLICER_LAYER_HEIGHT_MM = 0.2
SLICER_NOZZLE_MM = 0.4
SLICER_BED_SIZE_MM = 400.0
"""Square bed used for slicing, larger than the Voron's 350 (the 200 default rejects bigger parts)."""
SLICER_MAX_HEIGHT_MM = 400.0
SUPPORT_CONTACT_DISTANCE_MM = 0.2
"""Gap between the top support layer and the part surface resting on it."""
SUPPORT_INTERFACE_LAYERS = 3
"""Interface layers at the top of the support, so interface extrusions mark where the part rests."""
SUPPORT_BOTTOM_INTERFACE_LAYERS = 0
"""None where support stands on the part, so interface extrusions only mark contacts under it."""
DEFAULT_SUPPORT_THRESHOLD_DEG = 40
"""PrusaSlicer supports slopes shallower than this (from horizontal); 45 deg slopes tessellate to about 45."""
ZONE_JOIN_MM = 3.0
"""Extrusions of one role closer than this on one layer belong to one zone (support lines are 2.5 apart)."""
ZONE_MAX_LAYER_GAP_MM = 0.5
"""Pieces farther apart than this in Z belong to separate zones. Support layers are at most 0.3 apart (75 % of the
nozzle); support standing on the part starts >= 0.8 above the support under that part surface."""
MIN_ZONE_LENGTH_MM = 3.0
"""Overhang perimeter and bridge infill zones extruding less than this in total are ignored (corner blips)."""
SOLID_INFILL_OPTIONS = ("--fill-density", "100%", "--fill-pattern", "rectilinear")
"""Supports-off pass: solid infill, so that PrusaSlicer's "Bridge infill" only marks bridges over air, not internal
bridges over sparse infill (overhang perimeters do not depend on infill; the default gyroid rejects 100 %)."""
DIRECTION_TOLERANCE_DEG = 5.0
"""Bridge lines within this of the dominant angle count as running in the bridge direction."""
SLICER_LOG_TAIL_LINES = 15
"""Lines of PrusaSlicer output shown when slicing fails."""
CENTRE_TOLERANCE_MM = 0.5
"""Largest acceptable gap between the mesh's XY centre and the printed outer walls' centre in STL coordinates."""


@dataclass(frozen=True)
class Printer:
    name: str
    size_mm: tuple[float, float, float]
    """Build volume X, Y, Z."""


@dataclass(frozen=True)
class Limits:
    max_bridge_mm: float
    min_wall_mm: float


PRINTERS = (
    Printer(name="Voron 2.4 350", size_mm=(350.0, 350.0, 350.0)),
    Printer(name="Photon Mono X", size_mm=(192.0, 120.0, 245.0)),
)


class RegionKind(enum.Enum):
    SLOPE_45 = "45 deg slope"
    STEEP = "steep overhang"
    ROOF = "flat roof"


@dataclass(frozen=True)
class Roof:
    z_mm: float
    area_mm2: float
    centre_mm: tuple[float, float]
    size_mm: tuple[float, float]
    """XY bounding box of the roof."""
    width_mm: float
    """Diameter of the largest circle inside the roof."""
    reach_mm: float
    """Largest distance from a roof point to the nearest anchored edge, in a straight line over the roof."""
    span_mm: float
    """Longest bridge needed: shortest anchored chord of the points beyond MAX_LEDGE_MM (0 if none)."""
    ledge_mm: float
    """Largest reach of points beyond MAX_LEDGE_MM that no anchored chord crosses (0 if none)."""
    is_floating: bool
    """No edge runs down to printed material: needs support."""


@dataclass(frozen=True)
class Region:
    """Connected downward-facing facets steeper than 45 deg, above the bed."""

    kind: RegionKind
    area_mm2: float
    z_min_mm: float
    z_max_mm: float
    centre_mm: tuple[float, float]
    max_angle_deg: float
    """Steepest facet, measured from vertical (90 = flat roof)."""
    width_mm: float
    """Diameter of the largest circle inside the region's XY projection."""
    roofs: tuple[Roof, ...]


@dataclass(frozen=True)
class ThinWall:
    z_min_mm: float
    z_max_mm: float
    centre_mm: tuple[float, float]
    thickness_mm: float
    """Thinnest piece found (twice its largest distance to the section boundary)."""
    length_mm: float
    """Longest piece found (long side of its minimum rotated rectangle)."""


@dataclass(frozen=True)
class Report:
    path: str
    size_mm: tuple[float, float, float]
    is_watertight: bool
    volume_cm3: float
    contact_area_mm2: float
    printers_fitting: tuple[str, ...]
    regions: tuple[Region, ...]
    thin_walls: tuple[ThinWall, ...] | None
    """None when the wall check was not run."""
    slicer: SlicerReport | None
    """None when the slicer check was not run."""


def fits(size_mm: tuple[float, float, float], printer: Printer) -> bool:
    """Whether a part of this size fits the build volume, turned about Z if needed."""
    part_xy = sorted(size_mm[:2])
    bed_xy = sorted(printer.size_mm[:2])
    return part_xy[0] <= bed_xy[0] and part_xy[1] <= bed_xy[1] and size_mm[2] <= printer.size_mm[2]


def bed_faces(mesh: trimesh.Trimesh) -> np.ndarray:
    """Mask of facets lying on the bed plane (all vertices at the lowest Z)."""
    z0 = mesh.bounds[0][2]
    return np.all(mesh.triangles[:, :, 2] <= z0 + BED_TOLERANCE_MM, axis=1)


def contact_area(mesh: trimesh.Trimesh) -> float:
    """First-layer contact area (mm2): down-facing facets on the bed plane."""
    on_bed = bed_faces(mesh) & (mesh.face_normals[:, 2] < FLAT_ROOF_NZ)
    return float(mesh.area_faces[on_bed].sum())


def connected_groups(mesh: trimesh.Trimesh, faces: np.ndarray) -> Iterator[np.ndarray]:
    """Edge-connected components of the given face indices."""
    selected = np.zeros(len(mesh.faces), dtype=bool)
    selected[faces] = True
    pairs = mesh.face_adjacency
    inside = pairs[selected[pairs[:, 0]] & selected[pairs[:, 1]]]
    yield from trimesh.graph.connected_components(inside, nodes=faces, min_len=1)


def projection(mesh: trimesh.Trimesh, faces: np.ndarray) -> Polygon:
    """Union of the facets projected on XY."""
    triangles = [Polygon(t[:, :2]) for t in mesh.triangles[faces]]
    return unary_union([t for t in triangles if t.area > 0]).buffer(0)


def inscribed_diameter(shape: Polygon) -> float:
    if shape.is_empty or shape.area <= 0:
        return 0.0
    parts = getattr(shape, "geoms", [shape])
    return max(2 * shapely.maximum_inscribed_circle(p).length for p in parts)


def anchored_edges(mesh: trimesh.Trimesh, faces: np.ndarray) -> list[LineString]:
    """Boundary edges of a roof that are anchored (see the module docstring), projected on XY."""
    in_roof = np.zeros(len(mesh.faces), dtype=bool)
    in_roof[faces] = True
    pairs = mesh.face_adjacency
    edges = mesh.face_adjacency_edges
    unshared = mesh.face_adjacency_unshared
    anchored = []
    for side in (0, 1):
        crossing = in_roof[pairs[:, side]] & ~in_roof[pairs[:, 1 - side]]
        for edge, other_vertex in zip(edges[crossing], unshared[crossing][:, 1 - side]):
            ends = mesh.vertices[edge]
            if mesh.vertices[other_vertex][2] < ends[:, 2].min() - EDGE_HEIGHT_TOLERANCE_MM:
                anchored.append(LineString(ends[:, :2]))
    return anchored


def grid_points(shape: Polygon) -> np.ndarray:
    """Sample points inside a shape (n x 2), on a grid fine enough for its size."""
    x0, y0, x1, y1 = shape.bounds
    step = max(math.sqrt((x1 - x0) * (y1 - y0) / SPAN_GRID_POINTS), SPAN_GRID_MIN_STEP_MM)
    xs, ys = np.meshgrid(np.arange(x0, x1 + step, step), np.arange(y0, y1 + step, step))
    xs, ys = xs.ravel(), ys.ravel()
    inside = shapely.contains_xy(shape, xs, ys)
    points = np.column_stack([xs[inside], ys[inside]])
    if len(points):
        return points
    return np.array(shape.representative_point().coords)


@dataclass(frozen=True)
class Reach:
    reach_mm: float
    span_mm: float
    ledge_mm: float


def ray_hits(roof: Polygon, samples: np.ndarray, directions: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """First roof-boundary hit of a ray from each sample along each direction.

    Returns (distances, hit points): arrays of shape (samples, directions) and (samples, directions, 2).
    """
    x0, y0, x1, y1 = roof.bounds
    length = math.hypot(x1 - x0, y1 - y0) + 1
    starts = np.repeat(samples[:, None, :], len(directions), axis=1).reshape(-1, 2)
    ends = starts + length * np.tile(directions, (len(samples), 1))
    rays = shapely.linestrings(np.stack([starts, ends], axis=1))
    crossings = shapely.intersection(rays, roof.boundary)
    nearest = shapely.get_coordinates(shapely.shortest_line(shapely.points(starts), crossings)).reshape(-1, 2, 2)[:, 1]
    distances = np.linalg.norm(nearest - starts, axis=1)
    return distances.reshape(len(samples), -1), nearest.reshape(len(samples), -1, 2)


def reach(roof: Polygon, samples: np.ndarray, anchored: list[LineString]) -> Reach:
    """How a roof is held by its anchored edges.

    A sample point within MAX_LEDGE_MM of an anchored edge (straight line over the roof) is held as a short ledge.
    Farther points need a bridge: their span is their shortest straight chord over the roof that ends on anchored
    edges at both ends. Far points without such a chord are long one-sided ledges.
    """
    angles = np.radians(np.arange(0, 360, RAY_STEP_DEG))
    directions = np.column_stack([np.cos(angles), np.sin(angles)])
    distances, hits = ray_hits(roof, samples=samples, directions=directions)
    anchors = MultiLineString(anchored)
    on_anchor = shapely.distance(shapely.points(hits.reshape(-1, 2)), anchors).reshape(distances.shape)
    is_anchored = on_anchor < ANCHOR_HIT_TOLERANCE_MM
    half = len(angles) // 2
    both = is_anchored[:, :half] & is_anchored[:, half:]
    chords = np.where(both, distances[:, :half] + distances[:, half:], np.inf).min(axis=1)
    nearest = np.where(is_anchored, distances, np.inf).min(axis=1)
    is_far = nearest > MAX_LEDGE_MM
    bridged = is_far & np.isfinite(chords)
    unbridged = is_far & ~np.isfinite(chords)
    return Reach(
        reach_mm=float(nearest.max()),
        span_mm=float(chords[bridged].max()) if bridged.any() else 0.0,
        ledge_mm=float(nearest[unbridged].max()) if unbridged.any() else 0.0,
    )


NOT_HELD = Reach(reach_mm=math.inf, span_mm=0.0, ledge_mm=math.inf)


def analyse_roof(mesh: trimesh.Trimesh, faces: np.ndarray) -> Roof:
    shape = projection(mesh, faces)
    anchored = anchored_edges(mesh, faces)
    held = reach(shape, samples=grid_points(shape), anchored=anchored) if anchored else NOT_HELD
    x0, y0, x1, y1 = shape.bounds
    return Roof(
        z_mm=float(mesh.triangles[faces][:, :, 2].mean()),
        area_mm2=float(mesh.area_faces[faces].sum()),
        centre_mm=((x0 + x1) / 2, (y0 + y1) / 2),
        size_mm=(x1 - x0, y1 - y0),
        width_mm=inscribed_diameter(shape),
        reach_mm=held.reach_mm,
        span_mm=held.span_mm,
        ledge_mm=held.ledge_mm,
        is_floating=not anchored,
    )


def region_kind(max_angle_deg: float, has_roof: bool) -> RegionKind:
    if has_roof:
        return RegionKind.ROOF
    if max_angle_deg <= MAX_OVERHANG_DEG + ANGLE_TOLERANCE_DEG:
        return RegionKind.SLOPE_45
    return RegionKind.STEEP


def analyse_region(mesh: trimesh.Trimesh, faces: np.ndarray) -> Region:
    normals_z = mesh.face_normals[faces, 2]
    flat = faces[normals_z < FLAT_ROOF_NZ]
    roofs = tuple(analyse_roof(mesh, group) for group in connected_groups(mesh, flat))
    max_angle = math.degrees(math.asin(min(1.0, -float(normals_z.min()))))
    z = mesh.triangles[faces][:, :, 2]
    shape = projection(mesh, faces)
    x0, y0, x1, y1 = shape.bounds
    return Region(
        kind=region_kind(max_angle_deg=max_angle, has_roof=bool(roofs)),
        area_mm2=float(mesh.area_faces[faces].sum()),
        z_min_mm=float(z.min()),
        z_max_mm=float(z.max()),
        centre_mm=((x0 + x1) / 2, (y0 + y1) / 2),
        max_angle_deg=max_angle,
        width_mm=inscribed_diameter(shape),
        roofs=roofs,
    )


def overhang_regions(mesh: trimesh.Trimesh) -> Iterator[Region]:
    """Downward-facing regions steeper than 45 deg above the bed, lowest first."""
    steep = np.flatnonzero((mesh.face_normals[:, 2] < OVERHANG_NZ) & ~bed_faces(mesh))
    regions = (analyse_region(mesh, group) for group in connected_groups(mesh, steep))
    yield from sorted(regions, key=lambda r: (r.z_min_mm, r.centre_mm))


def section(mesh: trimesh.Trimesh, z_mm: float) -> Polygon | None:
    """Horizontal cross-section at a height, as polygons in XY (None if empty).

    Rings are combined with the even-odd rule, so holes and nested islands come out right.
    """
    segments = trimesh.intersections.mesh_plane(mesh, plane_normal=[0, 0, 1], plane_origin=[0, 0, z_mm])
    if len(segments) == 0:
        return None
    lines = MultiLineString([s[:, :2] for s in np.round(segments, SECTION_DECIMALS)])
    merged = shapely.line_merge(lines)
    rings = [Polygon(line.coords) for line in getattr(merged, "geoms", [merged]) if line.is_closed]
    if not rings:
        return None
    shape = rings[0].buffer(0)
    for ring in rings[1:]:
        shape = shape.symmetric_difference(ring.buffer(0))
    return shape


@dataclass(frozen=True)
class ThinPiece:
    shape: Polygon
    thickness_mm: float


def local_thickness(piece: Polygon, section_boundary: shapely.Geometry) -> float:
    """Wall thickness across a thin piece: twice its largest distance to the section's boundary."""
    points = shapely.points(grid_points(piece))
    return 2 * float(shapely.distance(points, section_boundary).max())


def thin_pieces(shape: Polygon, min_wall_mm: float) -> Iterator[ThinPiece]:
    """Parts of a section thinner than min_wall_mm (lost by a morphological opening)."""
    radius = (min_wall_mm - WALL_TOLERANCE_MM) / 2
    opened = shape.buffer(-radius).buffer(radius)
    thin = shape.difference(opened)
    for piece in getattr(thin, "geoms", [thin]):
        if piece.area < THIN_MIN_AREA_MM2:
            continue
        thickness = local_thickness(piece, section_boundary=shape.boundary)
        if THIN_MIN_THICKNESS_MM <= thickness < min_wall_mm - WALL_TOLERANCE_MM:
            yield ThinPiece(shape=piece, thickness_mm=thickness)


def rectangle_length(piece: Polygon) -> float:
    corners = np.array(piece.minimum_rotated_rectangle.exterior.coords)
    sides = np.linalg.norm(np.diff(corners, axis=0), axis=1)
    return float(sides.max())


def thin_walls(mesh: trimesh.Trimesh, step_mm: float, min_wall_mm: float) -> Iterator[ThinWall]:
    """Walls thinner than min_wall_mm in sections every step_mm, merged by location."""
    height = mesh.bounds[1][2] - mesh.bounds[0][2]
    groups: dict[tuple[int, int], list[tuple[float, ThinPiece]]] = {}
    for z in np.arange(mesh.bounds[0][2] + step_mm / 2, mesh.bounds[0][2] + height, step_mm):
        shape = section(mesh, float(z))
        if shape is None:
            continue
        for piece in thin_pieces(shape, min_wall_mm=min_wall_mm):
            c = piece.shape.centroid
            key = (round(c.x / THIN_GROUP_GRID_MM), round(c.y / THIN_GROUP_GRID_MM))
            groups.setdefault(key, []).append((float(z), piece))
    for pieces in groups.values():
        heights = [z for z, _ in pieces]
        found = [p for _, p in pieces]
        c = found[0].shape.centroid
        yield ThinWall(
            z_min_mm=min(heights),
            z_max_mm=max(heights),
            centre_mm=(c.x, c.y),
            thickness_mm=min(p.thickness_mm for p in found),
            length_mm=max(rectangle_length(p.shape) for p in found),
        )


class SlicerError(RuntimeError):
    """PrusaSlicer is missing or failed to slice a file."""


class Pass(enum.Enum):
    """One PrusaSlicer run of the slicer check."""

    SUPPORTS = "supports"
    """Automatic support on: where PrusaSlicer would generate support (conservative)."""
    OVERHANGS = "overhangs"
    """Supports off, as printed: where perimeters and bridges go over air."""


PASS_CHOICES = {
    "both": (Pass.SUPPORTS, Pass.OVERHANGS),
    Pass.SUPPORTS.value: (Pass.SUPPORTS,),
    Pass.OVERHANGS.value: (Pass.OVERHANGS,),
}
"""--slicer-pass choices and the passes they run."""
DEFAULT_SLICER_PASS = "both"


@dataclass(frozen=True)
class SlicerSettings:
    executable: str
    support_threshold_deg: int
    """PrusaSlicer's support_material_threshold: slopes shallower than this (from horizontal) get support."""
    passes: tuple[Pass, ...]


class Role(enum.Enum):
    """PrusaSlicer extrusion roles (`;TYPE:` comments) that the slicer check tells apart."""

    SUPPORT = "Support material"
    """Also any other role starting with "Support"."""
    SUPPORT_INTERFACE = "Support material interface"
    BRIDGE_INFILL = "Bridge infill"
    OVERHANG_PERIMETER = "Overhang perimeter"
    EXTERNAL_PERIMETER = "External perimeter"
    OTHER = "other"


SUPPORT_ROLE_PREFIX = "Support"
OUTER_WALL_ROLES = (Role.EXTERNAL_PERIMETER, Role.OVERHANG_PERIMETER)
TRACKED_ROLES = (Role.SUPPORT, Role.SUPPORT_INTERFACE, Role.BRIDGE_INFILL, Role.OVERHANG_PERIMETER)
"""Roles whose extrusions the slicer check keeps."""


def parse_role(name: str) -> Role:
    try:
        return Role(name)
    except ValueError:
        return Role.SUPPORT if name.startswith(SUPPORT_ROLE_PREFIX) else Role.OTHER


@dataclass(frozen=True)
class Extrusion:
    """One extruding G1 move, in bed coordinates (mm)."""

    role: Role
    z_mm: float
    """Top of the layer it belongs to."""
    start_mm: tuple[float, float]
    end_mm: tuple[float, float]


@dataclass(frozen=True)
class RoleUse:
    moves: int
    length_mm: float


Bounds = tuple[float, float, float, float]
"""XY box (x0, y0, x1, y1), mm."""
Layers = dict[float, np.ndarray]
"""Extrusion centrelines per layer Z, each an array of shape (segments, 2 ends, XY)."""


@dataclass(frozen=True)
class Gcode:
    """What the slicer check reads from a G-code file, in bed coordinates."""

    layers: dict[Role, Layers]
    """Extrusions of each of TRACKED_ROLES."""
    wall_bounds_mm: Bounds
    """XY box of the outer and overhang perimeters."""


@dataclass(frozen=True)
class Piece:
    """Extrusions of one layer closer than ZONE_JOIN_MM, grown by half of it."""

    z_mm: float
    shape: Polygon
    segments: np.ndarray
    """The extrusions' centrelines, shape (segments, 2 ends, XY)."""


@dataclass(frozen=True)
class Box:
    centre_mm: tuple[float, float]
    size_mm: tuple[float, float]


@dataclass(frozen=True)
class Contact:
    """Where the part rests on support: interface extrusions connected like a zone, in STL coordinates."""

    z_mm: float
    """Height of the highest part surface resting on it (top interface layer + SUPPORT_CONTACT_DISTANCE_MM)."""
    box: Box
    """XY box of the interface extrusions' centrelines."""


@dataclass(frozen=True)
class Zone:
    """Support extrusions connected in XY across nearby support layers, in STL coordinates."""

    z_min_mm: float
    z_max_mm: float
    """Top support layer."""
    footprint: Box
    """XY box of all its extrusions' centrelines, including PrusaSlicer's support expansion (wider first layer)."""
    contacts: tuple[Contact, ...]
    """Lowest first."""


@dataclass(frozen=True)
class Cluster:
    """Extrusions of one role connected in XY across nearby layers, in STL coordinates."""

    z_min_mm: float
    """Bottom of its lowest layer: where it starts over air."""
    z_max_mm: float
    """Top of its highest layer."""
    box: Box
    """XY box of the extrusions' centrelines."""
    length_mm: float
    """Total extruded path length."""


@dataclass(frozen=True)
class Direction:
    angle_deg: float
    """Dominant line angle from the STL's X axis, 0 to 180."""
    share: float
    """Fraction of the extruded length within DIRECTION_TOLERANCE_DEG of that angle."""


@dataclass(frozen=True)
class Bridge:
    cluster: Cluster
    direction: Direction


@dataclass(frozen=True)
class Overhang:
    cluster: Cluster
    bridge: Bridge | None
    """A bridge infill zone it touches (within ZONE_JOIN_MM and ZONE_MAX_LAYER_GAP_MM), None for a free overhang.
    An overhang perimeter beside a bridge is the bridge's edge: a perimeter across the bridged gap (anchored at both
    ends) or around a hole in the bridged roof."""


@dataclass(frozen=True)
class SupportFindings:
    """Supports-on pass."""

    support_threshold_deg: int
    zones: tuple[Zone, ...]
    bridge_infill: RoleUse
    overhang_perimeter: RoleUse


@dataclass(frozen=True)
class OverhangFindings:
    """Supports-off pass: zones of at least MIN_ZONE_LENGTH_MM, lowest first, and how many smaller ones were ignored."""

    overhangs: tuple[Overhang, ...]
    tiny_overhangs: int
    bridges: tuple[Bridge, ...]
    tiny_bridges: int


@dataclass(frozen=True)
class SlicerReport:
    supports: SupportFindings | None
    """None when the supports-on pass was not run."""
    overhangs: OverhangFindings | None
    """None when the supports-off pass was not run."""
    centre_error_mm: float
    """Largest distance from the bed centre to the printed outer walls' XY centre: the error of the STL mapping."""


def find_slicer() -> str:
    """Path of the PrusaSlicer executable."""
    path = shutil.which(PRUSA_SLICER)
    if path is None:
        raise SlicerError(f"{PRUSA_SLICER} not found on PATH: install PrusaSlicer or run without --slicer")
    return path


def support_options(support_threshold_deg: int) -> list[str]:
    """PrusaSlicer options for automatic support, contacts marked by top interface layers only."""
    return [
        "--support-material",
        "--support-material-auto",
        "--support-material-threshold", str(support_threshold_deg),
        "--support-material-contact-distance", f"{SUPPORT_CONTACT_DISTANCE_MM:g}",
        "--support-material-interface-layers", str(SUPPORT_INTERFACE_LAYERS),
        "--support-material-bottom-interface-layers", str(SUPPORT_BOTTOM_INTERFACE_LAYERS),
        "--dont-support-bridges",
    ]  # fmt: skip


def slicer_command(stl_path: str, gcode_path: Path, settings: SlicerSettings, slicer_pass: Pass) -> list[str]:
    """PrusaSlicer command line for one pass, on default settings (see the module docstring)."""
    bed = f"{SLICER_BED_SIZE_MM:g}"
    centre = f"{SLICER_BED_SIZE_MM / 2:g}"
    pass_options = {
        Pass.SUPPORTS: support_options(settings.support_threshold_deg),
        Pass.OVERHANGS: list(SOLID_INFILL_OPTIONS),
    }[slicer_pass]
    return [
        settings.executable,
        "--layer-height", f"{SLICER_LAYER_HEIGHT_MM:g}",
        "--first-layer-height", f"{SLICER_LAYER_HEIGHT_MM:g}",
        "--nozzle-diameter", f"{SLICER_NOZZLE_MM:g}",
        "--bed-shape", f"0x0,{bed}x0,{bed}x{bed},0x{bed}",
        "--center", f"{centre},{centre}",
        "--max-print-height", f"{SLICER_MAX_HEIGHT_MM:g}",
        "--use-relative-e-distances",
        *pass_options,
        "--export-gcode",
        "--output", str(gcode_path),
        stl_path,
    ]  # fmt: skip


def exit_description(returncode: int) -> str:
    if returncode < 0:
        return f"crashed ({signal.Signals(-returncode).name})"
    if returncode > 0:
        return f"exited with status {returncode}"
    return "wrote no G-code"


def slice_stl(stl_path: str, gcode_path: Path, settings: SlicerSettings, slicer_pass: Pass) -> None:
    """Slices an STL into gcode_path, raising SlicerError with the end of PrusaSlicer's output on failure."""
    command = slicer_command(stl_path, gcode_path=gcode_path, settings=settings, slicer_pass=slicer_pass)
    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, check=False)
    if result.returncode == 0 and gcode_path.exists():
        return
    tail = "\n".join(f"    {line}" for line in result.stdout.splitlines()[-SLICER_LOG_TAIL_LINES:])
    raise SlicerError(f"{PRUSA_SLICER} {exit_description(result.returncode)} slicing {stl_path}:\n{tail}")


def gcode_words(line: str) -> dict[str, float]:
    """Parameters of a G-code command without its comment, e.g. {"X": 1.0, "E": 0.02}."""
    words = line.split(";", 1)[0].split()[1:]
    return {word[0]: float(word[1:]) for word in words}


def extrusions(lines: Iterable[str]) -> Iterator[Extrusion]:
    """Extruding moves of PrusaSlicer G-code written with relative E distances."""
    role = Role.OTHER
    z = 0.0
    position = (0.0, 0.0)
    for line in lines:
        if line.startswith(";Z:"):
            z = float(line.removeprefix(";Z:"))
            continue
        if line.startswith(";TYPE:"):
            role = parse_role(line.removeprefix(";TYPE:").strip())
            continue
        if not line.startswith("G1 "):
            continue
        words = gcode_words(line)
        end = (words.get("X", position[0]), words.get("Y", position[1]))
        if words.get("E", 0.0) > 0 and end != position:
            yield Extrusion(role=role, z_mm=z, start_mm=position, end_mm=end)
        position = end


def summarize(moves: Iterable[Extrusion]) -> Gcode:
    tracked: dict[Role, dict[float, list[tuple[tuple[float, float], tuple[float, float]]]]] = {
        role: {} for role in TRACKED_ROLES
    }
    wall_points: list[tuple[float, float]] = []
    for move in moves:
        if move.role in tracked:
            tracked[move.role].setdefault(move.z_mm, []).append((move.start_mm, move.end_mm))
        if move.role in OUTER_WALL_ROLES:
            wall_points.extend((move.start_mm, move.end_mm))
    if not wall_points:
        raise SlicerError("the G-code has no outer perimeters")
    (x0, y0), (x1, y1) = np.min(wall_points, axis=0), np.max(wall_points, axis=0)
    return Gcode(
        layers={role: {z: np.array(segments) for z, segments in by_z.items()} for role, by_z in tracked.items()},
        wall_bounds_mm=(float(x0), float(y0), float(x1), float(y1)),
    )


def read_gcode(stl_path: str, settings: SlicerSettings, slicer_pass: Pass) -> Gcode:
    """Slices an STL for one pass and reads the resulting G-code."""
    with tempfile.TemporaryDirectory(prefix="print_check_") as tmp:
        gcode_path = Path(tmp) / "part.gcode"
        slice_stl(stl_path, gcode_path=gcode_path, settings=settings, slicer_pass=slicer_pass)
        with gcode_path.open() as lines:
            return summarize(extrusions(lines))


def to_stl(layers: Layers, shift_mm: np.ndarray, z0_mm: float) -> Layers:
    """Layers in STL coordinates: shift_mm (XY) subtracted, z0_mm (the STL's lowest Z) added to the heights."""
    return {z + z0_mm: segments - shift_mm for z, segments in layers.items()}


def merged(first: Layers, second: Layers) -> Layers:
    """Both layer sets' extrusions per layer Z."""
    empty = np.empty((0, 2, 2))
    return {z: np.concatenate([first.get(z, empty), second.get(z, empty)]) for z in first.keys() | second.keys()}


def lengths(segments: np.ndarray) -> np.ndarray:
    """Length of each segment (mm) of an array of shape (segments, 2 ends, XY)."""
    return np.linalg.norm(segments[:, 1] - segments[:, 0], axis=1)


def role_use(layers: Layers) -> RoleUse:
    return RoleUse(
        moves=sum(len(segments) for segments in layers.values()),
        length_mm=float(sum(lengths(segments).sum() for segments in layers.values())),
    )


def layer_pieces(z_mm: float, segments: np.ndarray) -> Iterator[Piece]:
    lines = shapely.linestrings(segments)
    union = shapely.union_all(shapely.buffer(lines, ZONE_JOIN_MM / 2))
    shapes = list(getattr(union, "geoms", [union]))
    line_index, shape_index = shapely.STRtree(shapes).query(lines, predicate="intersects")
    for index, shape in enumerate(shapes):
        yield Piece(z_mm=z_mm, shape=shape, segments=segments[line_index[shape_index == index]])


def piece_groups(layers: Layers) -> Iterator[list[Piece]]:
    """Extrusions per layer Z grouped into connected pieces.

    A piece joins every piece it overlaps in XY on the layers up to ZONE_MAX_LAYER_GAP_MM below it (not just the
    previous one: support under different overhangs can use interleaved layer heights).
    """
    pieces: list[Piece] = []
    links: list[tuple[int, int]] = []
    recent: dict[float, list[int]] = {}  # pieces of each layer within ZONE_MAX_LAYER_GAP_MM below the current one
    for z in sorted(layers):
        first = len(pieces)
        pieces.extend(layer_pieces(z, segments=layers[z]))
        layer = list(range(first, len(pieces)))
        recent = {lower_z: indices for lower_z, indices in recent.items() if z - lower_z <= ZONE_MAX_LAYER_GAP_MM}
        below = [i for indices in recent.values() for i in indices]
        if below:
            tree = shapely.STRtree([pieces[i].shape for i in below])
            hits = tree.query([pieces[i].shape for i in layer], predicate="intersects")
            links.extend((layer[upper], below[lower]) for upper, lower in hits.T)
        recent[z] = layer
    edges = np.array(links, dtype=int).reshape(-1, 2)
    for group in trimesh.graph.connected_components(edges, nodes=np.arange(len(pieces)), min_len=1):
        yield [pieces[i] for i in group]


def group_segments(pieces: list[Piece]) -> np.ndarray:
    return np.concatenate([p.segments for p in pieces])


def centreline_box(pieces: list[Piece]) -> Box:
    """Box of the extrusion centrelines in pieces."""
    points = group_segments(pieces).reshape(-1, 2)
    (x0, y0), (x1, y1) = points.min(axis=0), points.max(axis=0)
    return Box(centre_mm=((x0 + x1) / 2, (y0 + y1) / 2), size_mm=(x1 - x0, y1 - y0))


def owner(contact: list[Piece], zones: list[list[Piece]]) -> int:
    """Index of the zone holding a contact's interface extrusions."""
    probe = contact[0]
    for index, zone in enumerate(zones):
        if any(p.z_mm == probe.z_mm and p.shape.intersects(probe.shape) for p in zone):
            return index
    raise SlicerError(f"support interface at z {probe.z_mm:.2f} is outside every support zone")


def support_zones(body: Layers, interface: Layers) -> Iterator[Zone]:
    """Zones of support (body and interface layers) with their contacts, lowest first."""
    zones = list(piece_groups(merged(body, interface)))
    contacts: list[list[Contact]] = [[] for _ in zones]
    for group in piece_groups(interface):
        contact = Contact(z_mm=max(p.z_mm for p in group) + SUPPORT_CONTACT_DISTANCE_MM, box=centreline_box(group))
        contacts[owner(group, zones=zones)].append(contact)
    found = (
        Zone(
            z_min_mm=min(p.z_mm for p in pieces),
            z_max_mm=max(p.z_mm for p in pieces),
            footprint=centreline_box(pieces),
            contacts=tuple(sorted(zone_contacts, key=lambda c: (c.z_mm, c.box.centre_mm))),
        )
        for pieces, zone_contacts in zip(zones, contacts, strict=True)
    )
    yield from sorted(found, key=lambda zone: (zone.z_min_mm, zone.footprint.centre_mm))


def cluster(pieces: list[Piece]) -> Cluster:
    """The pieces' zone, from pieces of a pass sliced with uniform SLICER_LAYER_HEIGHT_MM layers."""
    return Cluster(
        z_min_mm=min(p.z_mm for p in pieces) - SLICER_LAYER_HEIGHT_MM,
        z_max_mm=max(p.z_mm for p in pieces),
        box=centreline_box(pieces),
        length_mm=float(lengths(group_segments(pieces)).sum()),
    )


def direction(segments: np.ndarray) -> Direction:
    """Length-weighted dominant angle of segments of shape (segments, 2 ends, XY)."""
    vectors = segments[:, 1] - segments[:, 0]
    weights = np.linalg.norm(vectors, axis=1)
    angles = np.degrees(np.arctan2(vectors[:, 1], vectors[:, 0])) % 180
    histogram = np.bincount(np.round(angles).astype(int) % 180, weights=weights, minlength=180)
    dominant = float(histogram.argmax())
    offsets = np.abs((angles - dominant + 90) % 180 - 90)
    return Direction(angle_deg=dominant, share=float(weights[offsets <= DIRECTION_TOLERANCE_DEG].sum() / weights.sum()))


def by_position(cluster: Cluster) -> tuple[float, tuple[float, float]]:
    return cluster.z_min_mm, cluster.box.centre_mm


@dataclass(frozen=True)
class BridgeGroup:
    pieces: list[Piece]
    bridge: Bridge


def touches(first: list[Piece], second: list[Piece]) -> bool:
    """Whether two piece groups overlap in XY on layers at most ZONE_MAX_LAYER_GAP_MM apart."""
    return any(
        abs(a.z_mm - b.z_mm) <= ZONE_MAX_LAYER_GAP_MM and a.shape.intersects(b.shape) for a in first for b in second
    )


def overhang(pieces: list[Piece], bridges: list[BridgeGroup]) -> Overhang:
    touched = next((group.bridge for group in bridges if touches(pieces, group.pieces)), None)
    return Overhang(cluster=cluster(pieces), bridge=touched)


def overhang_findings(overhangs: Layers, bridges: Layers) -> OverhangFindings:
    """Zones of overhang perimeters and bridge infill, keeping those of at least MIN_ZONE_LENGTH_MM."""
    bridge_groups = [
        BridgeGroup(pieces=g, bridge=Bridge(cluster=cluster(g), direction=direction(group_segments(g))))
        for g in piece_groups(bridges)
    ]
    overhang_zones = [overhang(group, bridges=bridge_groups) for group in piece_groups(overhangs)]
    bridge_zones = [group.bridge for group in bridge_groups]
    kept_overhangs = [o for o in overhang_zones if o.cluster.length_mm >= MIN_ZONE_LENGTH_MM]
    kept_bridges = [b for b in bridge_zones if b.cluster.length_mm >= MIN_ZONE_LENGTH_MM]
    return OverhangFindings(
        overhangs=tuple(sorted(kept_overhangs, key=lambda o: by_position(o.cluster))),
        tiny_overhangs=len(overhang_zones) - len(kept_overhangs),
        bridges=tuple(sorted(kept_bridges, key=lambda b: by_position(b.cluster))),
        tiny_bridges=len(bridge_zones) - len(kept_bridges),
    )


def support_findings(layers: dict[Role, Layers], support_threshold_deg: int) -> SupportFindings:
    return SupportFindings(
        support_threshold_deg=support_threshold_deg,
        zones=tuple(support_zones(body=layers[Role.SUPPORT], interface=layers[Role.SUPPORT_INTERFACE])),
        bridge_infill=role_use(layers[Role.BRIDGE_INFILL]),
        overhang_perimeter=role_use(layers[Role.OVERHANG_PERIMETER]),
    )


def bed_shift(mesh: trimesh.Trimesh) -> np.ndarray:
    """XY offset from STL to bed coordinates: PrusaSlicer centres the mesh's bounding box on the bed."""
    return SLICER_BED_SIZE_MM / 2 - mesh.bounds[:, :2].mean(axis=0)


def centre_error(wall_bounds_mm: Bounds) -> float:
    """Distance from the bed centre to the centre of the printed outer walls' box (bed coordinates)."""
    x0, y0, x1, y1 = wall_bounds_mm
    return math.dist(((x0 + x1) / 2, (y0 + y1) / 2), (SLICER_BED_SIZE_MM / 2, SLICER_BED_SIZE_MM / 2))


def slicer_check(path: str, mesh: trimesh.Trimesh, settings: SlicerSettings) -> SlicerReport:
    """Slicer passes of settings for the STL at path (loaded as mesh), in the STL's coordinates."""
    shift = bed_shift(mesh)
    z0 = float(mesh.bounds[0][2])
    gcodes = {p: read_gcode(path, settings=settings, slicer_pass=p) for p in settings.passes}
    layers = {
        p: {role: to_stl(role_layers, shift_mm=shift, z0_mm=z0) for role, role_layers in gcode.layers.items()}
        for p, gcode in gcodes.items()
    }
    supports = None
    if Pass.SUPPORTS in layers:
        supports = support_findings(layers[Pass.SUPPORTS], support_threshold_deg=settings.support_threshold_deg)
    overhangs = None
    if Pass.OVERHANGS in layers:
        unsupported = layers[Pass.OVERHANGS]
        overhangs = overhang_findings(
            overhangs=unsupported[Role.OVERHANG_PERIMETER],
            bridges=unsupported[Role.BRIDGE_INFILL],
        )
    return SlicerReport(
        supports=supports,
        overhangs=overhangs,
        centre_error_mm=max(centre_error(gcode.wall_bounds_mm) for gcode in gcodes.values()),
    )


def check(path: str, wall_step_mm: float | None, min_wall_mm: float, slicer: SlicerSettings | None) -> Report:
    """Full report for one STL; wall_step_mm None skips the thin-wall sections, slicer None the slicer check."""
    mesh = trimesh.load_mesh(path)
    size = tuple(float(s) for s in mesh.extents)
    walls = None
    if wall_step_mm is not None:
        walls = tuple(sorted(thin_walls(mesh, step_mm=wall_step_mm, min_wall_mm=min_wall_mm), key=lambda w: (w.z_min_mm, w.centre_mm)))
    return Report(
        path=path,
        size_mm=size,
        is_watertight=mesh.is_watertight,
        volume_cm3=float(mesh.volume) / 1000,
        contact_area_mm2=contact_area(mesh),
        printers_fitting=tuple(p.name for p in PRINTERS if fits(size, p)),
        regions=tuple(overhang_regions(mesh)),
        thin_walls=walls,
        slicer=slicer_check(path, mesh=mesh, settings=slicer) if slicer is not None else None,
    )


def roof_problems(roof: Roof, max_bridge_mm: float) -> Iterator[str]:
    if roof.is_floating:
        yield "NEEDS SUPPORT"
    if roof.span_mm > max_bridge_mm:
        yield f"BRIDGE > {max_bridge_mm:g}"
    if roof.ledge_mm > 0 and not roof.is_floating:
        yield f"UNBRIDGED LEDGE {roof.ledge_mm:.2f}"


def format_roof(roof: Roof, max_bridge_mm: float) -> str:
    if roof.is_floating:
        extent = "no anchored edge"
    else:
        extent = f"reach {roof.reach_mm:.1f}" + (f", bridge span {roof.span_mm:.1f}" if roof.span_mm else "")
    verdict = ", ".join(roof_problems(roof, max_bridge_mm=max_bridge_mm)) or "ok"
    return (
        f"      roof z {roof.z_mm:.1f}: {roof.size_mm[0]:.1f} x {roof.size_mm[1]:.1f} at "
        f"({roof.centre_mm[0]:.1f}, {roof.centre_mm[1]:.1f}), {roof.area_mm2:.1f} mm2, "
        f"width {roof.width_mm:.1f}, {extent} -> {verdict}"
    )


def format_region(region: Region, max_bridge_mm: float) -> Iterator[str]:
    yield (
        f"  - {region.kind.value}: {region.area_mm2:.1f} mm2, z {region.z_min_mm:.1f}..{region.z_max_mm:.1f}, "
        f"at ({region.centre_mm[0]:.1f}, {region.centre_mm[1]:.1f}), steepest {region.max_angle_deg:.1f} deg, "
        f"width {region.width_mm:.1f}"
    )
    for roof in region.roofs:
        yield format_roof(roof, max_bridge_mm=max_bridge_mm)


def format_box(box: Box) -> str:
    return f"{box.size_mm[0]:.1f} x {box.size_mm[1]:.1f} at ({box.centre_mm[0]:.1f}, {box.centre_mm[1]:.1f})"


def format_use(name: str, use: RoleUse) -> str:
    return f"{name} {use.moves} moves ({use.length_mm:.0f} mm)"


def format_cluster(cluster: Cluster) -> str:
    return f"z {cluster.z_min_mm:.1f}..{cluster.z_max_mm:.1f}, {format_box(cluster.box)}, {cluster.length_mm:.1f} mm"


def format_direction(direction: Direction) -> str:
    return f"lines at {direction.angle_deg:.0f} deg from X ({direction.share:.0%} of it)"


def format_overhang_kind(found: Overhang) -> str:
    if found.bridge is None:
        return "free (no bridge beside it)"
    return f"beside the z {found.bridge.cluster.z_min_mm:.1f} bridge, {format_direction(found.bridge.direction)}"


def format_tiny(count: int) -> str:
    return f" ({count} under {MIN_ZONE_LENGTH_MM:g} mm ignored)" if count else ""


def format_supports(findings: SupportFindings) -> Iterator[str]:
    if findings.zones:
        yield f"  slicer, supports on (conservative): NEEDS SUPPORT in {len(findings.zones)} zones"
    else:
        yield "  slicer, supports on (conservative): no support needed"
    for zone in findings.zones:
        yield f"  - support z {zone.z_min_mm:.1f}..{zone.z_max_mm:.1f}, footprint {format_box(zone.footprint)}"
        if not zone.contacts:
            yield "      no interface: nothing rests on it"
        for contact in zone.contacts:
            yield f"      part rests on it at z {contact.z_mm:.1f}: {format_box(contact.box)}"
    yield (
        f"  slicer info, supports on: support threshold {findings.support_threshold_deg} deg, "
        f"{format_use('bridge infill', findings.bridge_infill)}, "
        f"{format_use('overhang perimeter', findings.overhang_perimeter)}"
    )


def format_overhangs(findings: OverhangFindings) -> Iterator[str]:
    tiny = format_tiny(findings.tiny_overhangs)
    if findings.overhangs:
        yield f"  slicer, supports off: overhang perimeters in {len(findings.overhangs)} zones{tiny}"
    else:
        yield f"  slicer, supports off: no overhang perimeters{tiny}"
    for found in findings.overhangs:
        yield f"  - overhang {format_cluster(found.cluster)}, {format_overhang_kind(found)}"
    tiny = format_tiny(findings.tiny_bridges)
    yield f"  slicer info, supports off: bridge infill in {len(findings.bridges)} zones{tiny}"
    for bridge in findings.bridges:
        yield f"  - bridge {format_cluster(bridge.cluster)}, {format_direction(bridge.direction)}"


def format_slicer(report: SlicerReport) -> Iterator[str]:
    if report.supports is not None:
        yield from format_supports(report.supports)
    if report.overhangs is not None:
        yield from format_overhangs(report.overhangs)
    if report.centre_error_mm > CENTRE_TOLERANCE_MM:
        yield (
            f"  WARNING: PrusaSlicer placed the part {report.centre_error_mm:.2f} mm off the bed centre: "
            "zone positions are off by up to that much"
        )


def format_report(report: Report, limits: Limits) -> Iterator[str]:
    sx, sy, sz = report.size_mm
    yield f"== {report.path}"
    yield f"  size {sx:.1f} x {sy:.1f} x {sz:.1f} mm (height {sz:.1f}), volume {report.volume_cm3:.2f} cm3, " + (
        "watertight" if report.is_watertight else "NOT WATERTIGHT"
    )
    yield f"  fits: {', '.join(report.printers_fitting) or 'NO PRINTER'}"
    yield f"  first-layer contact {report.contact_area_mm2:.1f} mm2"
    steep = [r for r in report.regions if r.kind is not RegionKind.SLOPE_45]
    slopes = [r for r in report.regions if r.kind is RegionKind.SLOPE_45]
    yield (
        f"  down-facing > 45 deg above the bed: {len(report.regions)} regions "
        f"({len(slopes)} plain 45 deg slopes, {sum(r.area_mm2 for r in slopes):.1f} mm2)"
    )
    for region in steep:
        yield from format_region(region, max_bridge_mm=limits.max_bridge_mm)
    if report.thin_walls is not None:
        yield f"  walls < {limits.min_wall_mm:g} in horizontal sections: {len(report.thin_walls)}"
        for wall in report.thin_walls:
            yield (
                f"  - {wall.thickness_mm:.2f} thick, up to {wall.length_mm:.1f} long, z {wall.z_min_mm:.1f}.."
                f"{wall.z_max_mm:.1f}, at ({wall.centre_mm[0]:.1f}, {wall.centre_mm[1]:.1f})"
            )
    if report.slicer is not None:
        yield from format_slicer(report.slicer)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("files", nargs="+", help="STL files in print orientation")
    parser.add_argument("--walls", action="store_true", help="also look for walls thinner than --min-wall-mm")
    parser.add_argument("--wall-step-mm", type=float, default=DEFAULT_WALL_STEP_MM, help="section spacing")
    parser.add_argument("--min-wall-mm", type=float, default=DEFAULT_MIN_WALL_MM, help="thinnest acceptable wall")
    parser.add_argument("--max-bridge-mm", type=float, default=DEFAULT_MAX_BRIDGE_MM, help="longest acceptable bridge")
    parser.add_argument(
        "--slicer",
        action="store_true",
        help="also slice with PrusaSlicer: overhang perimeters with supports off, support zones with supports on",
    )
    parser.add_argument(
        "--slicer-pass",
        choices=list(PASS_CHOICES),
        help="with --slicer: run only the supports-on or the supports-off pass (default both)",
    )
    parser.add_argument(
        "--support-threshold-deg",
        type=int,
        default=DEFAULT_SUPPORT_THRESHOLD_DEG,
        help="with --slicer: support slopes shallower than this, from horizontal",
    )
    args = parser.parse_args()
    if args.slicer_pass is not None and not args.slicer:
        parser.error("--slicer-pass needs --slicer")
    limits = Limits(max_bridge_mm=args.max_bridge_mm, min_wall_mm=args.min_wall_mm)
    try:
        slicer = None
        if args.slicer:
            slicer = SlicerSettings(
                executable=find_slicer(),
                support_threshold_deg=args.support_threshold_deg,
                passes=PASS_CHOICES[args.slicer_pass or DEFAULT_SLICER_PASS],
            )
        for path in args.files:
            report = check(
                path,
                wall_step_mm=args.wall_step_mm if args.walls else None,
                min_wall_mm=limits.min_wall_mm,
                slicer=slicer,
            )
            print("\n".join(format_report(report, limits=limits)), flush=True)
    except SlicerError as error:
        sys.exit(f"error: {error}")


if __name__ == "__main__":
    main()
