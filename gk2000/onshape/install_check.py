#!/usr/bin/env python3
"""Assembly-order check for GameKid 2000 (build B): can every part be put in at its assembly step?

Replays the assembly sequence of `build-b-parts.md` ("Assembly sequence") on the installed-position meshes:
- each placed part (or group) is swept backwards along its removal path, from its installed position out to free
  space, against everything already in its sub-assembly at that step;
- each fastener reached from inside gets a tool (driver shaft + handle, or an L-key) along its axis from the head,
  tried from the most to the least convenient until one fits.
Collisions are intersection volumes (manifold3d): parts may touch and slide along each other (glued faces, finger
joints), but not overlap more than at their installed position.

Meshes (all in the unit frame, installed position): `exports/build-b/shell.step`, `docking.step`, the installed
`P*.stl` there (not `*_print.stl`) and `exports/build-b/ref/*.stl`. Amp board and jack are boxes built here.

Usage: uv run --with build123d --with trimesh --with scipy --with manifold3d python install_check.py [EXPORT_DIR]
Exit code 1 if any step is blocked.
"""

from __future__ import annotations

import argparse
import math
import sys
from dataclasses import dataclass, field
from enum import Enum
from pathlib import Path

import numpy as np
import trimesh
from manifold3d import Manifold, Mesh, OpType

DEFAULT_EXPORT_DIR = Path(__file__).resolve().parent.parent / "exports" / "build-b"
SWEEP_STEP_MM = 1.5
PART_OVERLAP_MM3 = 1.0
"""A moving part is blocked when its overlap with a static one grows by more than this over the installed position."""
TOOL_OVERLAP_MM3 = 0.3
TOOL_GAP_MM = 0.5
"""Tools start this far off the screw head."""
STEP_TOLERANCE_MM = 0.05
WELD_DIGITS = 3
TILT_DEG = 20.0
SPEAKER_BACK_N_MM = 5.16 + 9.0 + 17.0
"""Speaker ear screw heads: U4 sheet + P4 plate (speakers.fs plateThickness) + speaker depth."""
U4_C_Z_MM = 98.3
SPEAKER_HOLES_V_MM = 101.8
"""Speaker hole-pattern centre v (speakers `centreV`; wires down, so 3.4 above the cone centre v 98.4)."""

Vec = tuple[float, float, float]


# ----------------------------------------------------------------------------- frames


def uvn(u: float, v: float, n: float) -> np.ndarray:
    """Screen-face coordinates (u = X, v up the face from its lower edge, n inwards) to the unit frame."""
    s, c = math.sin(math.radians(TILT_DEG)), math.cos(math.radians(TILT_DEG))
    return np.array([u, s * v + c * n, U4_C_Z_MM + c * v - s * n])


N_IN: Vec = tuple(uvn(0, 0, 1) - uvn(0, 0, 0))
"""Unit vector into the unit, normal to U4."""
N_OUT: Vec = tuple(-x for x in N_IN)
X_POS: Vec = (1.0, 0.0, 0.0)
X_NEG: Vec = (-1.0, 0.0, 0.0)
Y_POS: Vec = (0.0, 1.0, 0.0)
Y_NEG: Vec = (0.0, -1.0, 0.0)
Z_POS: Vec = (0.0, 0.0, 1.0)
Z_NEG: Vec = (0.0, 0.0, -1.0)


# ----------------------------------------------------------------------------- shapes


def to_manifold(vertices: np.ndarray, faces: np.ndarray, name: str) -> Manifold:
    mesh = trimesh.Trimesh(vertices=vertices, faces=faces, process=False)
    mesh.merge_vertices(digits_vertex=WELD_DIGITS)
    mesh.update_faces(mesh.nondegenerate_faces())
    mesh.remove_unreferenced_vertices()
    if not mesh.is_watertight:
        raise RuntimeError(f"{name}: mesh is not watertight")
    if mesh.volume < 0:
        mesh.invert()
    m = Manifold(Mesh(vert_properties=np.asarray(mesh.vertices, dtype=np.float32),
                      tri_verts=np.asarray(mesh.faces, dtype=np.uint32)))
    if m.is_empty():
        raise RuntimeError(f"{name}: manifold3d rejected the mesh ({m.status()})")
    return m


def hull(points: np.ndarray) -> Manifold:
    return Manifold.hull_points(np.asarray(points, dtype=np.float64))


def rod(start: np.ndarray, end: np.ndarray, diameter: float) -> Manifold:
    """Cylinder between two points."""
    axis = (end - start) / np.linalg.norm(end - start)
    a = np.cross(axis, [1.0, 0.0, 0.0] if abs(axis[0]) < 0.9 else [0.0, 1.0, 0.0])
    a /= np.linalg.norm(a)
    b = np.cross(axis, a)
    angles = np.linspace(0, 2 * math.pi, 24, endpoint=False)
    ring = [diameter / 2 * (math.cos(t) * a + math.sin(t) * b) for t in angles]
    return hull(np.array([start + r for r in ring] + [end + r for r in ring]))


def uvn_box(u0: float, u1: float, v0: float, v1: float, n0: float, n1: float) -> Manifold:
    return hull(np.array([uvn(u, v, n) for u in (u0, u1) for v in (v0, v1) for n in (n0, n1)]))


def amp_board() -> Manifold:
    """PAM8403 board on the pot (P3 v2: board running right, PCB below the shaft; pocket envelope) plus the pot
    bushing and shaft through P3 and the P11 spacer ring between the pot shoulder (n 2.2) and P3's web (n 0..1.4).
    The board edge and pot-frame tab stand 0.5 proud of the shoulder (n 1.7)."""
    pot = (38.0, 27.5)
    body = uvn_box(31.5, 61.0, 17.4, 36.0, 1.7, 21.7)
    spacer = rod(uvn(*pot, 2.2), uvn(*pot, 1.4), 11.0)
    bushing = rod(uvn(*pot, 2.2), uvn(*pot, -2.8), 7.0)
    shaft = rod(uvn(*pot, -2.8), uvn(*pot, -12.8), 6.0)
    return body + spacer + bushing + shaft


JACK_WEB_MM = 1.6
"""P3's jack web (io_plates jackWebT)."""


def headphone_jack() -> Manifold:
    """Headphone jack (measured 2026-12-08): 10.5 x 9 body, 13 long, behind P3's jack web, its lugs and solder
    joints ~10 more; M8 bushing 4 long through the web."""
    jack = (68.5, 27.5)
    body = uvn_box(jack[0] - 5.25, jack[0] + 5.25, jack[1] - 4.5, jack[1] + 4.5, JACK_WEB_MM, JACK_WEB_MM + 23.0)
    return body + rod(uvn(*jack, JACK_WEB_MM), uvn(*jack, JACK_WEB_MM - 4.0), 8.0)


# ----------------------------------------------------------------------------- loading


def step_solids(path: Path) -> dict[str, Manifold]:
    """Labelled solids of a STEP file; repeated labels get _0, _1... in increasing X."""
    from build123d import import_step
    from step_labels import step_label

    shapes = import_step(str(path)).children
    labels = [step_label(s) for s in shapes]
    order = sorted(range(len(shapes)), key=lambda i: shapes[i].bounding_box().min.X)
    seen: dict[str, int] = {}
    out = {}
    for i in order:
        label = labels[i]
        if labels.count(label) > 1:
            label = f"{label}_{seen.setdefault(label, 0)}"
            seen[labels[i]] += 1
        vertices, triangles = shapes[i].tessellate(tolerance=0.05, angular_tolerance=0.2)
        out[label] = to_manifold(np.array([(v.X, v.Y, v.Z) for v in vertices]), np.array(triangles), label)
    return out


def stl_solid(path: Path) -> Manifold:
    mesh = trimesh.load(str(path), process=False)
    return to_manifold(np.asarray(mesh.vertices), np.asarray(mesh.faces), path.name)


UNIT_WIDTH_MM = 482.6
PRINTED_TWICE = ("P10_handhold_cup",)
"""Exports holding the left copy of a part printed twice (the right copy is the same model turned 180 deg)."""


def load_parts(export_dir: Path) -> dict[str, Manifold]:
    parts = step_solids(export_dir / "shell.step")
    docking = step_solids(export_dir / "docking.step")
    parts |= {k: v for k, v in docking.items() if k != "REF_U3_front"}
    stls = [p for p in export_dir.glob("P*.stl") if not p.stem.endswith("_print")]
    stls += list((export_dir / "ref").glob("*.stl"))
    parts |= {p.stem: stl_solid(p) for p in stls}
    # One print model, used twice: the exported copy sits on the left; the right one is its mirror about the unit
    # centre, which for these symmetric parts is the same model turned 180 deg.
    for stem in PRINTED_TWICE:
        left = parts.pop(stem)
        parts[f"{stem}_L"] = left
        parts[f"{stem}_R"] = left.mirror((1, 0, 0)).translate((UNIT_WIDTH_MM, 0, 0))
    parts["REF_amp_board"] = amp_board()
    parts["REF_headphone_jack"] = headphone_jack()
    return parts


# ----------------------------------------------------------------------------- sequence model


@dataclass(frozen=True)
class Move:
    """One straight segment of a removal path (from the installed position outwards)."""

    direction: Vec
    distance_mm: float


@dataclass(frozen=True)
class Place:
    """Parts put into a sub-assembly together; `paths` are alternative removal paths, tried in order."""

    assembly: str
    parts: list[str]
    paths: list[list[Move]]
    what: str
    snap_mm3: float = 0.0
    """Designed interference allowed along the path (a part that flexes or tilts over a bump)."""


@dataclass(frozen=True)
class Remove:
    """Parts taken out again (dry-fit jigs), back into their own sub-assembly, checked along `paths`."""

    assembly: str
    parts: list[str]
    paths: list[list[Move]]
    to_assembly: str
    what: str


class ToolKind(Enum):
    DRIVER = "driver"
    L_KEY = "L-key"


@dataclass(frozen=True)
class Tool:
    name: str
    kind: ToolKind
    shaft_diameter_mm: float
    shaft_length_mm: float
    handle_diameter_mm: float = 0.0
    handle_length_mm: float = 0.0


LONG_DRIVER = Tool("150 mm driver", ToolKind.DRIVER, 7.0, 150.0, 35.0, 110.0)
DRIVER = Tool("100 mm driver", ToolKind.DRIVER, 7.0, 100.0, 35.0, 100.0)
STUBBY = Tool("stubby driver", ToolKind.DRIVER, 7.0, 25.0, 30.0, 45.0)
L_KEY = Tool("L-key", ToolKind.L_KEY, 3.0, 20.0, 3.0, 70.0)
HEX_964_LONG = Tool("9/64 hex driver, 150 mm blade", ToolKind.DRIVER, 5.0, 150.0, 32.0, 100.0)
WOOD_SCREW_TOOLS = [DRIVER, LONG_DRIVER, STUBBY]
HEX_TOOLS = [DRIVER, LONG_DRIVER, STUBBY, L_KEY]


@dataclass(frozen=True)
class Fasten:
    """A screw driven from inside: `head` is its driving face, `axis` points from the head towards the tool."""

    assembly: str
    what: str
    head: Vec
    axis: Vec
    tools: list[Tool]
    own_parts: list[str] = field(default_factory=list)
    """Parts the tool may enter (the counterbore the head sits in)."""


@dataclass(frozen=True)
class Start:
    assembly: str
    parts: list[str]
    what: str


@dataclass(frozen=True)
class Merge:
    """Sub-assembly `source` becomes part of `target` (after a Place of all its parts)."""

    target: str
    source: str


Action = Start | Place | Remove | Fasten | Merge


@dataclass(frozen=True)
class Step:
    number: int
    title: str
    actions: list[Action]


def out_y(distance_mm: float = 170.0) -> Move:
    return Move(Y_POS, distance_mm)


def lift_out(lift_mm: float) -> list[Move]:
    """Back cleat path with the box on its back and the front open: off U6 first, then out through the front."""
    return [Move(Z_POS, lift_mm), Move(Y_NEG, 170)]


def sequence() -> list[Step]:
    pinsim_out = [Move(Y_NEG, 14), Move(Z_NEG, 120)]
    from_back = [Move(N_IN, 40)]
    u6_parts = ["P5a_pc_cradle_front", "P5b_pc_cradle_back", "P6_cable_anchor",
                "REF_buck_12V"]
    pd_board = ["REF_PD_PD_trigger_PCB", "REF_PD_bottom_components", "REF_PD_DIP_switch_body",
                "REF_PD_DIP_switch_sliders", "REF_PD_screw_terminal_block", "REF_PD_USB_C_receptacle",
                "REF_PD_receptacle_legs"]
    screen_module = ["REF_LCD", "P13_screen_retainer_frame", "W1_carrier_plate", "P14_driver_board_mount",
                     "REF_driver_board"]
    speaker_screws = [
        Fasten("box", f"speaker {side} screw ({du:+.0f}, {dv:+.0f})", tuple(uvn(u + du, SPEAKER_HOLES_V_MM + dv, SPEAKER_BACK_N_MM)), N_IN,
               HEX_TOOLS)
        for side, u in (("L", 67.4), ("R", 415.2)) for du in (-12, 12) for dv in (-32, 32)
    ]
    w1_screws = [
        Fasten("box", f"W1 bolt into P4's carrier arm (u {u}, v {v})", tuple(uvn(u, v, 21.0)), N_IN, HEX_TOOLS)
        for u in (106.5, 376.1) for v in (70.4, 126.4)
    ]
    p4_bolts = [
        Fasten("box", f"P13 bolt (u {u}, v {v})", tuple(uvn(u, v, 21.0)), N_IN, HEX_TOOLS)
        for u in (119.55, 363.05) for v in (45, 145)
    ]
    joint_bolts = [
        Fasten("pair", f"joint bolt {name}", (x, y, z), Y_POS, [HEX_964_LONG])
        for name, x, y, z in (("low L", 26.3, 10.96, 25.0), ("low R", 456.3, 10.96, 25.0),
                              ("high L", 100.0, 18.96, 69.25), ("high R", 382.6, 18.96, 69.25))
    ]
    return [
        Step(3, "PinSim: T-nuts", [
            Start("pinsim", ["REF_PinSim_back_panel", "REF_PinSim_front_panel", "REF_PinSim_side_L",
                             "REF_PinSim_side_R", "REF_flipper_button_L", "REF_flipper_button_R"],
                  "PinSim box, upside down, bottom open"),
            *[Place("pinsim", [f"REF_#8-32_T-nut_{k}"], [pinsim_out], f"T-nut {k}")
              for k in ("low_L", "low_R", "high_L", "high_R")],
        ]),
        Step(4, "PinSim: P1 + encoder, P2 corners, S1", [
            Place("pinsim", ["P1_Encoder_tray", "REF_CY-822B_encoder_board"], [[Move(Y_POS, 14), Move(Z_NEG, 120)]],
                  "P1 with the encoder board screwed on (bench), onto the front panel"),
            *[Place("pinsim", [f"P2_Corner_piece_{k}"], [[Move(Z_NEG, 60)]], f"P2 {k}")
              for k in ("front_L", "front_R", "back_L", "back_R")],
            Place("pinsim", ["S1_PinSim_bottom"], [[Move(Z_NEG, 40)]], "S1"),
        ]),
        Step(5, "U4 bench work", [
            Start("u4", ["U4_Screen_face"], "U4 face down"),
            Place("u4", ["P3_front_io_plate"], [from_back], "P3"),
            Place("u4", ["P4L_speaker_mount"], [from_back], "P4L (grille, W1 carrier arms; ridge into the U4 cutout)"),
            Place("u4", ["P4R_speaker_mount"], [from_back], "P4R (grille, W1 carrier arms; ridge into the U4 cutout)"),
        ]),
        Step(6, "U6 bench work", [
            Start("u6", ["U6_Bottom"], "U6"),
            Place("u6", ["P7_usbc_inlet"], [[Move(Z_POS, 60)]], "P7"),
            Place("u6", pd_board, [[Move(Y_NEG, 40)]],
                  "PD trigger board, slid straight into P7's sleeve from the rear, then the filament pin and glue"),
            *[Place("u6", [p], [[Move(Z_POS, 60)]], p) for p in u6_parts],
        ]),
        Step(7, "Ring glue-up (U1 flat), U3 + U4 dry", [
            Start("box", ["U1_Side_L"], "U1 lying outer face down"),
            Place("box", ["@u6", "U5_Top", "U3_Front", "@u4"],
                  [[Move(X_POS, 30)]], "U6 (with its parts) + U5 + U3 + U4 into U1"),
            Merge("box", "u6"),
            Merge("box", "u4"),
            Place("box", ["U2_Side_R"], [[Move(X_POS, 30)]], "U2 on top"),
            Remove("box", ["U3_Front"], [[Move(Y_NEG, 30)]], "u3", "U3 out (dry)"),
            Remove("box", ["@u4"], [[Move(N_OUT, 80)]], "u4", "U4 out (dry)"),
        ]),
        Step(8, "Back cleats, U7 as the spacer (box on its back, front open)", [
            Start("u7", ["U7_Back"], "U7 on the bench"),
            Place("box", ["@u7"], [[Move(Y_POS, 30)]], "box lowered over U7"),
            Merge("box", "u7"),
            Place("box", ["W2_Cleat_back_bottom_1"], [lift_out(46), lift_out(30)], "bottom cleat 1"),
            Place("box", ["W2_Cleat_back_bottom_2"], [lift_out(30), lift_out(45)], "bottom cleat 2"),
            Place("box", ["W2_Cleat_back_bottom_3"], [lift_out(0), lift_out(30)], "bottom cleat 3"),
            Place("box", ["W2_Cleat_back_L"], [[Move(Y_NEG, 170)]], "side cleat L"),
            Place("box", ["W2_Cleat_back_R"], [[Move(Y_NEG, 170)]], "side cleat R"),
            Place("box", ["W2_Cleat_back_top"], [[Move(Y_NEG, 170)]], "top cleat"),
            Remove("box", ["U7_Back"], [[Move(Y_POS, 30)]], "u7", "U7 off"),
        ]),
        Step(9, "U3 and U4, then the P8 / P9 blocks", [
            Place("box", ["@u3"], [[Move(Y_NEG, 30)]], "U3 from the front"),
            Merge("box", "u3"),
            Place("box", ["@u4"], [[Move(N_OUT, 80)]], "U4 (with P3, P4)"),
            Merge("box", "u4"),
            # Once the joints are set, each block is pressed into its corner from inside, through the back (one at a
            # time, 5-min epoxy).
            *[Place("box", [p], [[Move(Y_POS, 40), out_y()], [Move(Y_POS, 10), Move(Z_NEG, 30), out_y()]], f"{p} (after U4)")
              for p in ("P8_Bolt_block_L", "P8_Bolt_block_R", "P8_Seam_block_centre")],
            *[Place("box", [f"P9_Mitre_block_{i}"], [[Move(Z_NEG, 25), out_y()]], f"P9 #{i} (after U4)")
              for i in range(1, 5)],
        ]),
        Step(10, "P10 cups", [
            Place("box", ["P10_handhold_cup_L"], [[Move(X_POS, 35), out_y()],
                                                 [Move(X_POS, 8), Move(Z_POS, 6), Move(X_POS, 27), out_y()]],
                  "P10 L"),
            Place("box", ["P10_handhold_cup_R"], [[Move(X_NEG, 35), out_y()],
                                                 [Move(X_NEG, 8), Move(Z_POS, 6), Move(X_NEG, 27), out_y()]],
                  "P10 R"),
        ]),
        Step(11, "Speakers", [
            Place("box", ["REF_speaker_L"], [[Move(N_IN, 25), out_y()]], "speaker L"),
            Place("box", ["REF_speaker_R"], [[Move(N_IN, 25), out_y()]], "speaker R"),
            *speaker_screws,
        ]),
        Step(12, "Front I/O: jack, amp", [
            Place("box", ["REF_headphone_jack"], [[Move(N_IN, 25), out_y()]], "headphone jack"),
            Place("box", ["REF_amp_board"], [[Move(N_IN, 25), out_y()]], "amp board on the pot"),
        ]),
        Step(13, "Screen module", [
            Place("box", screen_module, [[Move(N_IN, 35), out_y()], [Move(N_IN, 50), out_y()]],
                  "LCD + P13 + W1 (+ P14, driver board) as one"),
            *w1_screws,
            *p4_bolts,
        ]),
        Step(14, "PC", [
            Place("box", ["REF_Beelink"], [[Move(Z_POS, 15), out_y()], [Move(Z_POS, 25), out_y()]], "Beelink"),
            Place("box", ["P5c_pc_clamp_bar"], [[Move(Z_POS, 3), out_y()]], "P5 clamp bar"),
            Fasten("box", "clamp bar front bolt (M3)", (161.0, 10.5, 57.7), Z_POS, HEX_TOOLS, ["P5c_pc_clamp_bar"]),
            Fasten("box", "clamp bar pad screw (#4)", (180.25, 138.84, 22.7), Z_POS, WOOD_SCREW_TOOLS,
                   ["P5c_pc_clamp_bar"]),
        ]),
        Step(17, "Join to the PinSim", [
            *[Place("pinsim", [f"P15_Docking_spacer_{k}"], [[Move(Y_POS, 20)]], f"P15 {k}")
              for k in ("low_L", "low_R", "high_L", "high_R")],
            Start("pair", [], "the PinSim and the unit"),
            Place("pair", ["@pinsim"], [[Move(Y_NEG, 1)]], "PinSim"),
            Merge("pair", "pinsim"),
            Place("pair", ["@box"], [[Move(Y_POS, 30)]], "unit pushed onto the T-nut barrels"),
            Merge("pair", "box"),
            *joint_bolts,
        ]),
        Step(18, "U7", [
            Place("pair", ["@u7"], [[Move(Y_POS, 30)]], "U7 over the P7 nose"),
            Merge("pair", "u7"),
        ]),
    ]


# ----------------------------------------------------------------------------- checking


@dataclass
class Scene:
    parts: dict[str, Manifold]
    assemblies: dict[str, list[str]] = field(default_factory=dict)
    merged: dict[str, list[str]] = field(default_factory=dict)
    """Parts of sub-assemblies merged into another one, so `@name` still names them."""

    def resolve(self, name: str) -> str:
        """A part name, or a unique prefix of one (labels carry lengths that change with the sheet thickness)."""
        if name in self.parts:
            return name
        matches = [k for k in self.parts if k.startswith(name)]
        if len(matches) != 1:
            raise KeyError(f"{name!r} matches {matches}")
        return matches[0]

    def expand(self, names: list[str]) -> list[str]:
        out = []
        for name in names:
            if not name.startswith("@"):
                out.append(self.resolve(name))
                continue
            key = name[1:]
            out += self.assemblies[key] if key in self.assemblies else self.merged[key]
        return out


def union(parts: list[Manifold]) -> Manifold:
    return Manifold.batch_boolean(parts, OpType.Add) if len(parts) > 1 else parts[0]


def boxes_overlap(a: tuple, b: tuple) -> bool:
    return all(a[i] < b[i + 3] and b[i] < a[i + 3] for i in range(3))


@dataclass(frozen=True)
class Blocked:
    obstacle: str
    segment: int
    distance_mm: float
    overlap_mm3: float


def sweep(moving: Manifold, path: list[Move], statics: dict[str, Manifold], snap_mm3: float) -> Blocked | None:
    """First collision along the removal path (overlap beyond the installed one + `snap_mm3`), or None."""
    baseline = {k: (moving ^ m).volume() for k, m in statics.items()
                if boxes_overlap(moving.bounding_box(), m.bounding_box())}
    offset = np.zeros(3)
    for index, move in enumerate(path):
        direction = np.array(move.direction)
        count = max(1, math.ceil(move.distance_mm / SWEEP_STEP_MM))
        for i in range(1, count + 1):
            d = move.distance_mm * i / count
            moved = moving.translate(offset + direction * d)
            box = moved.bounding_box()
            for name, m in statics.items():
                if not boxes_overlap(box, m.bounding_box()):
                    continue
                overlap = (moved ^ m).volume() - baseline.get(name, 0.0)
                if overlap > PART_OVERLAP_MM3 + snap_mm3:
                    return Blocked(name, index + 1, d, overlap)
        offset = offset + direction * move.distance_mm
    return None


def tool_shapes(tool: Tool, head: np.ndarray, axis: np.ndarray) -> list[Manifold]:
    """Tool positions to try: one for a driver, 8 swing directions for an L-key."""
    start = head + axis * TOOL_GAP_MM
    bend = start + axis * tool.shaft_length_mm
    shaft = rod(start, bend, tool.shaft_diameter_mm)
    if tool.kind == ToolKind.DRIVER:
        return [shaft + rod(bend, bend + axis * tool.handle_length_mm, tool.handle_diameter_mm)]
    a = np.cross(axis, [1.0, 0.0, 0.0] if abs(axis[0]) < 0.9 else [0.0, 1.0, 0.0])
    a /= np.linalg.norm(a)
    b = np.cross(axis, a)
    swings = [math.cos(t) * a + math.sin(t) * b for t in np.linspace(0, 2 * math.pi, 8, endpoint=False)]
    return [shaft + rod(bend, bend + s * tool.handle_length_mm, tool.handle_diameter_mm) for s in swings]


@dataclass(frozen=True)
class Reach:
    tool: Tool | None
    obstacles: list[str]


def reach(fasten: Fasten, statics: dict[str, Manifold]) -> Reach:
    head, axis = np.array(fasten.head), np.array(fasten.axis) / np.linalg.norm(fasten.axis)
    hits: set[str] = set()
    for tool in fasten.tools:
        for shape in tool_shapes(tool, head, axis):
            box = shape.bounding_box()
            blocked = {name for name, m in statics.items()
                       if name not in fasten.own_parts and boxes_overlap(box, m.bounding_box())
                       and (shape ^ m).volume() > TOOL_OVERLAP_MM3}
            if not blocked:
                return Reach(tool, [])
            hits |= blocked
    return Reach(None, sorted(hits))


def statics_of(scene: Scene, assembly: str) -> dict[str, Manifold]:
    return {name: scene.parts[name] for name in scene.assemblies[assembly]}


def try_paths(moving: Manifold, paths: list[list[Move]], statics: dict[str, Manifold], snap_mm3: float) -> str | None:
    """Report line for the first clear path, or None with the failure lines printed."""
    failures = []
    for index, path in enumerate(paths):
        blocked = sweep(moving, path, statics, snap_mm3)
        if blocked is None:
            return f"path {index + 1} clear" if len(paths) > 1 else "clear"
        failures.append(f"path {index + 1}: {blocked.obstacle} at segment {blocked.segment}, "
                        f"{blocked.distance_mm:.1f} mm ({blocked.overlap_mm3:.0f} mm3)")
    print("      BLOCKED: " + "; ".join(failures))
    return None


def run(scene: Scene, steps: list[Step]) -> int:
    problems = 0
    for step in steps:
        print(f"Step {step.number}: {step.title}")
        for action in step.actions:
            match action:
                case Start(assembly, parts, what):
                    scene.assemblies[assembly] = scene.expand(list(parts))
                    print(f"  start {assembly}: {what}")
                case Merge(_, source):
                    scene.merged[source] = scene.assemblies.pop(source)
                case Place(assembly, parts, paths, what) | Remove(assembly, parts, paths, _, what):
                    names = scene.expand(parts)
                    if isinstance(action, Remove):
                        scene.assemblies[assembly] = [n for n in scene.assemblies[assembly] if n not in names]
                    moving = union([scene.parts[n] for n in names])
                    print(f"  {'remove' if isinstance(action, Remove) else 'place'} {what}")
                    snap_mm3 = action.snap_mm3 if isinstance(action, Place) else 0.0
                    result = try_paths(moving, paths, statics_of(scene, assembly), snap_mm3)
                    if result is None:
                        problems += 1
                    else:
                        print(f"      ok ({result})")
                    if isinstance(action, Remove):
                        scene.assemblies[action.to_assembly] = names
                    else:
                        scene.assemblies[assembly] += [n for n in names if n not in scene.assemblies[assembly]]
                case Fasten(assembly, what):
                    result = reach(action, statics_of(scene, assembly))
                    if result.tool is None:
                        problems += 1
                        print(f"  fasten {what}: NO TOOL FITS (hits {', '.join(result.obstacles)})")
                    else:
                        print(f"  fasten {what}: {result.tool.name}")
    return problems


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("export_dir", type=Path, nargs="?", default=DEFAULT_EXPORT_DIR)
    args = ap.parse_args()
    scene = Scene(parts=load_parts(args.export_dir))
    problems = run(scene, sequence())
    print(f"\n{problems} problem(s)")
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
