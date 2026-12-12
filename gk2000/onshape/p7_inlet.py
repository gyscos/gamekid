#!/usr/bin/env python3
"""P7, USB-C power inlet holder of GameKid 2000 (build B): a sleeve that the PD trigger board slides into.

Everything is modelled in the unit frame (X along the width, Y front to back, Z up, mm). The part is one prism
along Y: it prints standing on its nose face (print Z = -Y), so every cavity only widens going up.

The board slides in along +Y from inside the unit until its DIP switch meets the tunnel; a piece of 1.75 mm filament
pushed across the rear bay, behind the PCB rear edge, stops it going back; hot glue fills the rear bay.

Usage: uv run --with build123d python p7_inlet.py [OUT_DIR] [--aids-dir DIR]
Writes to OUT_DIR (default exports/build-b): P7_usbc_inlet.stl (installed) and P7_usbc_inlet_print.stl,
P7_usbc_inlet_print.step (print orientation), p7_inlet.step (P7 and the board envelopes, labelled, installed) and
ref/REF_PD_*.stl. --aids-dir also writes render aids: the pin, the cast glue and half bodies for sections.
"""

from __future__ import annotations

import argparse
import math
from dataclasses import dataclass
from pathlib import Path

from build123d import (
    Box,
    Circle,
    Compound,
    Cylinder,
    FontStyle,
    Part,
    Plane,
    Polygon,
    Pos,
    Rectangle,
    Rot,
    Sphere,
    Text,
    chamfer,
    export_step,
    export_stl,
    extrude,
    fillet,
    offset,
)

# ----------------------------------------------------------------------------- cabinet (given)

X_AXIS_MM = 435.0
"""X of the two floor holes and of the U7 hole's centre: the part's symmetry plane."""
FLOOR_TOP_Z_MM = 5.16
FLOOR_HOLES_Y_MM = (122.0, 132.0)
U7_INNER_Y_MM = 144.84
U7_OUTER_Y_MM = 150.0
U7_HOLE_W_MM = 19.0
U7_HOLE_Z_MM = (12.5, 29.5)

# ----------------------------------------------------------------------------- board (measured)

PCB_L_MM = 28.0
PCB_W_MM = 11.0
PCB_T_MM = 1.25
PCB_T_MAX_MM = 1.3
PCB_BARE_STRIP_MM = 0.8
"""Component-free strip along each long edge of the PCB underside, behind the socket."""
SOCKET_W_MM = 8.94
SOCKET_H_MM = 3.26
SOCKET_L_MM = 8.0
SOCKET_AXIS_ABOVE_PCB_MM = 1.63
SOCKET_SETBACK_MM = 0.4
"""The PCB front edge sticks out this far ahead of the socket mouth."""
SOCKET_LEG_X_MM = 4.32
SOCKET_LEGS_BEHIND_FRONT_MM = (1.6, 5.6)
SOCKET_LEG_PAD_MM = (1.1, 1.8, 0.2)
"""Solder pad of a shell leg under the PCB: width (X), length (Y), height."""
BOTTOM_PARTS_FRONT_MM = 1.2
"""First underside SMD, behind the PCB front edge."""
BOTTOM_PARTS_H_MM = 2.0
"""Budget under the PCB: SOIC-8, SMDs, DIP and terminal pins (the received board fits untrimmed, test fit
2026-12-08)."""
DIP_FRONT_MM = 8.8
DIP_REAR_MM = 18.2
DIP_W_MM = 10.6
DIP_BODY_H_MM = 5.45
DIP_SLIDER_H_MM = 7.0
DIP_SLIDER_W_MM = 3.4
TERMINAL_DEPTH_MM = 7.7
TERMINAL_H_MM = 10.25

# ----------------------------------------------------------------------------- process

LAYER_H_MM = 0.2
FIT_CLR_MM = 0.15
"""Sliding clearance per side around the PCB edges."""
BED_CHAMFER_MM = 0.4
EDGE_FILLET_MM = 0.6
"""On the outer edges that run along Y (vertical in the print). Kept small so the nose still fills the square
laser-cut hole."""
INSERT_D_MM = 4.7
INSERT_DEPTH_MM = 5.0
INSERT_CHAMFER_MM = 0.4
SCREW_RELIEF_D_MM = 3.4
SCREW_RELIEF_DEPTH_MM = 7.0
"""Clearance bore above the insert, so that the M3 x 10 tip (4.84 into the part) never bottoms out."""

# ----------------------------------------------------------------------------- design choices

HOLE_CLR_MM = 0.3
"""Nose to U7 hole, per side."""
SOCKET_AXIS_Z_MM = 21.0
"""Centre of the U7 hole, so the socket sits in the middle of the visible rectangle."""
PCB_FRONT_Y_MM = U7_OUTER_Y_MM
"""The plug's face stops on the PCB front edge, flush with U7's outer face."""
NOSE_RECESS_MM = LAYER_H_MM
"""The nose face stays this far inside U7's outer face, so the PCB edge is always the foremost thing."""
SLOPE_GAP_MM = 0.34
"""The 45 deg foot slope starts this far inside U7's inner face."""
PCB_LEDGE_MM = 0.5
"""Width of PCB resting on each side ledge. Less than the bare strip: the socket's leg pads reach to about 0.6
from the PCB edge."""
SILL_T_MM = 3 * LAYER_H_MM
"""Skin on the nose face that hides the trough under the PCB."""
SILL_GAP_MM = 0.25
"""Sill top below the PCB underside (the PCB rests on the side ledges, not on the sill)."""
TROUGH_DEPTH_MM = BOTTOM_PARTS_H_MM + 0.3
SOCKET_CLR_MM = 0.23
"""Tunnel to socket shell, per side."""
SOCKET_TOP_CLR_MM = 0.2
DIP_STOP_GAP_MM = 0.2
"""Forward play of the board between the backstop pin and the DIP stop face."""
DIP_TOP_CLR_MM = 0.25
"""Hold-down rails above the DIP switch body."""
SLIDER_GROOVE_W_MM = 5.0
SLIDER_TOP_CLR_MM = 0.4
TERMINAL_BAY_W_MM = 12.0
"""Open-top bay around the terminal block (its side dovetail rib may stand proud of the PCB edge)."""
TERMINAL_BAY_GAP_MM = 2.5
"""Bay start ahead of the terminal block's front face: the front glue well, which also takes in the DIP's rear."""
PIN_D_MM = 1.75
"""Backstop cross pin: a piece of printer filament."""
PIN_BORE_D_MM = 2.0
PIN_GAP_MM = 0.1
"""Pin surface behind the PCB rear edge."""
PIN_LEAD_IN_MM = 0.5
PIN_WALL_MM = 4.6
"""Material behind the pin axis; it also keeps 2.8 of plastic behind the rear insert pocket."""
GLUE_ABOVE_PCB_TOP_MM = 1.0
"""Fill level behind the terminal block: under the wire entries."""
TUNNEL_LEAD_IN_MM = 0.4
LABEL = "P7"
LABEL_SIZE_MM = 6.0
LABEL_DEPTH_MM = 0.4

# ----------------------------------------------------------------------------- derived

PCB_BOTTOM_Z_MM = SOCKET_AXIS_Z_MM - SOCKET_AXIS_ABOVE_PCB_MM - PCB_T_MM
PCB_TOP_Z_MM = PCB_BOTTOM_Z_MM + PCB_T_MM
PCB_REAR_Y_MM = PCB_FRONT_Y_MM - PCB_L_MM
FACE_Y_MM = U7_OUTER_Y_MM - NOSE_RECESS_MM
NOSE_W_MM = U7_HOLE_W_MM - 2 * HOLE_CLR_MM
NOSE_BOTTOM_Z_MM = U7_HOLE_Z_MM[0] + HOLE_CLR_MM
TOP_Z_MM = U7_HOLE_Z_MM[1] - HOLE_CLR_MM
SLOPE_START_Y_MM = U7_INNER_Y_MM - SLOPE_GAP_MM
PIN_Y_MM = PCB_REAR_Y_MM - PIN_GAP_MM - PIN_D_MM / 2
PIN_Z_MM = PCB_BOTTOM_Z_MM + PCB_T_MM / 2
"""PCB mid-thickness: the pin bears on the PCB rear edge and tops out 0.25 above the PCB top."""
REAR_Y_MM = PIN_Y_MM - PIN_WALL_MM
GLUE_TOP_Z_MM = PCB_TOP_Z_MM + GLUE_ABOVE_PCB_TOP_MM
SLOT_W_MM = PCB_W_MM + 2 * FIT_CLR_MM
SLOT_TOP_Z_MM = PCB_BOTTOM_Z_MM + PCB_T_MAX_MM + 0.2
TROUGH_W_MM = PCB_W_MM - 2 * PCB_LEDGE_MM
TUNNEL_W_MM = SOCKET_W_MM + 2 * SOCKET_CLR_MM
TUNNEL_TOP_Z_MM = PCB_BOTTOM_Z_MM + PCB_T_MAX_MM + SOCKET_H_MM + SOCKET_TOP_CLR_MM
DIP_STOP_Y_MM = PCB_FRONT_Y_MM - DIP_FRONT_MM + DIP_STOP_GAP_MM
DIP_RAIL_Z_MM = PCB_BOTTOM_Z_MM + PCB_T_MAX_MM + DIP_BODY_H_MM + DIP_TOP_CLR_MM
SLIDER_GROOVE_TOP_Z_MM = PCB_BOTTOM_Z_MM + PCB_T_MAX_MM + DIP_SLIDER_H_MM + SLIDER_TOP_CLR_MM
TERMINAL_BAY_Y_MM = PCB_REAR_Y_MM + TERMINAL_DEPTH_MM + TERMINAL_BAY_GAP_MM
TROUGH_BOTTOM_Z_MM = PCB_BOTTOM_Z_MM - TROUGH_DEPTH_MM
CUT_MARGIN_MM = 1.0


def box(x: tuple[float, float], y: tuple[float, float], z: tuple[float, float]) -> Part:
    """Axis-aligned box from its extents; `x` is relative to the symmetry plane."""
    size = (x[1] - x[0], y[1] - y[0], z[1] - z[0])
    centre = (X_AXIS_MM + (x[0] + x[1]) / 2, (y[0] + y[1]) / 2, (z[0] + z[1]) / 2)
    return Pos(*centre) * Box(*size)


def centred(width: float) -> tuple[float, float]:
    return (-width / 2, width / 2)


def teardrop(diameter: float):
    """Flat-topped teardrop sketch (fdm.md): the circle plus a 45 deg point towards +v, cut flat at the radius."""
    r = diameter / 2
    k = r / math.sqrt(2)
    point = Polygon((-k, k), (k, k), (0, r * math.sqrt(2)), align=None)
    return (Circle(r) + point) & (Pos(0, -r) * Rectangle(4 * r, 4 * r))


def bore(plane: Plane, diameter: float, depth: float, mouth_chamfer: float) -> Part:
    """Teardrop bore going `depth` into the part against `plane`'s normal, with a 45 deg chamfer at its mouth.

    `plane` lies on the part's face with its normal pointing out and its y axis towards the print's up (-Y)."""
    profile = teardrop(diameter)
    hole = extrude(plane * profile, amount=-depth)
    mouth = extrude(plane * offset(profile, amount=mouth_chamfer), amount=-mouth_chamfer, taper=45)
    return hole + mouth


def outer_body() -> Part:
    """Side profile (Y, Z) extruded across the width: nose, 45 deg foot slope, foot, flat top."""
    foot_toe_y = SLOPE_START_Y_MM - (NOSE_BOTTOM_Z_MM - FLOOR_TOP_Z_MM)
    profile = Polygon(
        (FACE_Y_MM, NOSE_BOTTOM_Z_MM),
        (SLOPE_START_Y_MM, NOSE_BOTTOM_Z_MM),
        (foot_toe_y, FLOOR_TOP_Z_MM),
        (REAR_Y_MM, FLOOR_TOP_Z_MM),
        (REAR_Y_MM, TOP_Z_MM),
        (FACE_Y_MM, TOP_Z_MM),
        align=None,
    )
    yz = Plane(origin=(X_AXIS_MM, 0, 0), x_dir=(0, 1, 0), z_dir=(1, 0, 0))
    body = extrude(yz * profile, amount=NOSE_W_MM / 2, both=True)
    side_edges = [
        e for e in body.edges()
        if abs(abs(e.center().X - X_AXIS_MM) - NOSE_W_MM / 2) < 1e-6
        and abs((e @ 1).X - (e @ 0).X) < 1e-6
        and abs((e @ 1).Y - (e @ 0).Y) > 1e-6
    ]
    body = fillet(side_edges, radius=EDGE_FILLET_MM)
    face_edges = [e for e in body.edges() if abs(e.bounding_box().min.Y - FACE_Y_MM) < 1e-6]
    return chamfer(face_edges, length=BED_CHAMFER_MM)


def board_cavity() -> Part:
    """Everything the board sweeps as it slides in along +Y. Each zone contains the one in front of it."""
    through = (REAR_Y_MM - CUT_MARGIN_MM, FACE_Y_MM + CUT_MARGIN_MM)
    behind_stop = (through[0], DIP_STOP_Y_MM)
    bay = (through[0], TERMINAL_BAY_Y_MM)
    pcb_slot = box(centred(SLOT_W_MM), through, (PCB_BOTTOM_Z_MM, SLOT_TOP_Z_MM))
    tunnel = box(centred(TUNNEL_W_MM), through, (PCB_BOTTOM_Z_MM, TUNNEL_TOP_Z_MM))
    sill_gap = box(centred(TROUGH_W_MM), through, (PCB_BOTTOM_Z_MM - SILL_GAP_MM, PCB_BOTTOM_Z_MM))
    trough = box(
        centred(TROUGH_W_MM),
        (through[0], FACE_Y_MM - SILL_T_MM),
        (TROUGH_BOTTOM_Z_MM, PCB_BOTTOM_Z_MM),
    )
    glue_bay = box(
        centred(TERMINAL_BAY_W_MM),
        (through[0], PCB_REAR_Y_MM),
        (TROUGH_BOTTOM_Z_MM, TOP_Z_MM + CUT_MARGIN_MM),
    )
    dip_bay = box(centred(SLOT_W_MM), behind_stop, (PCB_BOTTOM_Z_MM, DIP_RAIL_Z_MM))
    slider_groove = box(centred(SLIDER_GROOVE_W_MM), behind_stop, (PCB_BOTTOM_Z_MM, SLIDER_GROOVE_TOP_Z_MM))
    terminal_bay = box(centred(TERMINAL_BAY_W_MM), bay, (PCB_BOTTOM_Z_MM, TOP_Z_MM + CUT_MARGIN_MM))
    return pcb_slot + tunnel + sill_gap + trough + dip_bay + slider_groove + terminal_bay + glue_bay


def insert_pockets() -> Part:
    """Heat-set insert pockets on the floor face, with the screw-tip relief above."""
    pockets = Part()
    for y in FLOOR_HOLES_Y_MM:
        floor = Plane(origin=(X_AXIS_MM, y, FLOOR_TOP_Z_MM), x_dir=(1, 0, 0), z_dir=(0, 0, -1))
        pockets += bore(floor, INSERT_D_MM, INSERT_DEPTH_MM, INSERT_CHAMFER_MM)
        pockets += extrude(floor * teardrop(SCREW_RELIEF_D_MM), amount=-SCREW_RELIEF_DEPTH_MM)
    return pockets


def pin_bore() -> Part:
    """Teardrop bore for the filament cross pin: one straight hole through both bay walls, with a lead-in on each
    outer mouth."""
    holes = Part()
    for side in (-1, 1):
        wall = Plane(
            origin=(X_AXIS_MM + side * NOSE_W_MM / 2, PIN_Y_MM, PIN_Z_MM),
            x_dir=(0, 0, side),
            z_dir=(side, 0, 0),
        )
        holes += bore(wall, PIN_BORE_D_MM, NOSE_W_MM / 2, PIN_LEAD_IN_MM)
    return holes


def label() -> Part:
    """Part ID debossed in the rear face (the print's top face), under the trough; it reads upright from the front."""
    z = (FLOOR_TOP_Z_MM + TROUGH_BOTTOM_Z_MM) / 2
    rear = Plane(origin=(X_AXIS_MM, REAR_Y_MM, z), x_dir=(1, 0, 0), z_dir=(0, -1, 0))
    return extrude(rear * Text(LABEL, font_size=LABEL_SIZE_MM, font_style=FontStyle.BOLD), amount=-LABEL_DEPTH_MM)


def inlet() -> Part:
    body = outer_body() - board_cavity()
    mouth_edges = [
        e for e in body.edges()
        if abs(e.bounding_box().min.Y - FACE_Y_MM) < 1e-6
        and abs(e.bounding_box().max.Y - FACE_Y_MM) < 1e-6
        and abs(e.center().X - X_AXIS_MM) < SLOT_W_MM / 2 + 1e-6
        and PCB_BOTTOM_Z_MM - SILL_GAP_MM - 1e-6 < e.center().Z < TUNNEL_TOP_Z_MM + 1e-6
    ]
    body = chamfer(mouth_edges, length=BED_CHAMFER_MM)
    tunnel_entry = [
        e for e in body.edges()
        if abs(e.bounding_box().min.Y - DIP_STOP_Y_MM) < 1e-6
        and abs(e.bounding_box().max.Y - DIP_STOP_Y_MM) < 1e-6
        and abs(e.center().X - X_AXIS_MM) < TUNNEL_W_MM / 2 + 1e-6
        and SLOT_TOP_Z_MM - 1e-6 < e.center().Z < TUNNEL_TOP_Z_MM + 1e-6
    ]
    body = chamfer(tunnel_entry, length=TUNNEL_LEAD_IN_MM)
    return body - insert_pockets() - pin_bore() - label()


@dataclass(frozen=True)
class Board:
    """Envelopes of the PD trigger board at its installed position (pushed back against the backstop pin)."""

    pcb: Part
    bottom_components: Part
    dip_body: Part
    dip_sliders: Part
    terminal: Part
    socket: Part
    socket_legs: Part

    def named(self) -> dict[str, Part]:
        return {
            "REF_PD_PD_trigger_PCB": self.pcb,
            "REF_PD_bottom_components": self.bottom_components,
            "REF_PD_DIP_switch_body": self.dip_body,
            "REF_PD_DIP_switch_sliders": self.dip_sliders,
            "REF_PD_screw_terminal_block": self.terminal,
            "REF_PD_USB_C_receptacle": self.socket,
            "REF_PD_receptacle_legs": self.socket_legs,
        }


def board() -> Board:
    front, rear = PCB_FRONT_Y_MM, PCB_REAR_Y_MM
    top, bottom = PCB_TOP_Z_MM, PCB_BOTTOM_Z_MM
    mouth = front - SOCKET_SETBACK_MM
    dip_y = (front - DIP_REAR_MM, front - DIP_FRONT_MM)
    pad_w, pad_l, pad_h = SOCKET_LEG_PAD_MM
    legs_y = (front - max(SOCKET_LEGS_BEHIND_FRONT_MM) - pad_l / 2, front - min(SOCKET_LEGS_BEHIND_FRONT_MM) + pad_l / 2)
    # The four leg pads as one body: a pad strip along each side, joined by a web of the same height.
    legs = box(centred(pad_w), legs_y, (bottom - pad_h, bottom))
    leg_strips = Pos(-SOCKET_LEG_X_MM, 0, 0) * legs + Pos(SOCKET_LEG_X_MM, 0, 0) * legs
    leg_web = box(centred(2 * SOCKET_LEG_X_MM), (legs_y[0], legs_y[0] + pad_l), (bottom - pad_h, bottom))
    return Board(
        pcb=box(centred(PCB_W_MM), (rear, front), (bottom, top)),
        bottom_components=box(
            centred(PCB_W_MM - 2 * PCB_BARE_STRIP_MM),
            (rear + 1.0, front - BOTTOM_PARTS_FRONT_MM),
            (bottom - BOTTOM_PARTS_H_MM, bottom),
        ),
        dip_body=box(centred(DIP_W_MM), dip_y, (top, top + DIP_BODY_H_MM)),
        dip_sliders=box(
            centred(DIP_SLIDER_W_MM),
            (dip_y[0] + 1.0, dip_y[1] - 1.0),
            (top + DIP_BODY_H_MM, top + DIP_SLIDER_H_MM),
        ),
        terminal=box(centred(PCB_W_MM), (rear, rear + TERMINAL_DEPTH_MM), (top, top + TERMINAL_H_MM)),
        socket=box(centred(SOCKET_W_MM), (mouth - SOCKET_L_MM, mouth), (top, top + SOCKET_H_MM)),
        socket_legs=leg_strips + leg_web,
    )


def backstop_pin() -> Part:
    """The filament pin, cut flush with both walls."""
    return Pos(X_AXIS_MM, PIN_Y_MM, PIN_Z_MM) * Rot(0, 90, 0) * Cylinder(PIN_D_MM / 2, NOSE_W_MM)


def glue(part: Part, pd: Board) -> Part:
    """Hot glue as cast: the rear bay behind the PCB up to under the wire entries (over the pin), the trough end
    under the terminal pins, the gaps beside the terminal block, the front well between the terminal block and
    the DIP bay, and a dab on each end of the pin."""
    rear = box(centred(TERMINAL_BAY_W_MM), (REAR_Y_MM + 0.6, PCB_REAR_Y_MM), (TROUGH_BOTTOM_Z_MM, GLUE_TOP_Z_MM))
    under_pcb = box(
        centred(TROUGH_W_MM),
        (PCB_REAR_Y_MM, PCB_REAR_Y_MM + TERMINAL_DEPTH_MM),
        (TROUGH_BOTTOM_Z_MM, PCB_BOTTOM_Z_MM),
    )
    around_terminal = box(
        centred(TERMINAL_BAY_W_MM),
        (PCB_REAR_Y_MM, TERMINAL_BAY_Y_MM),
        (PCB_BOTTOM_Z_MM, TOP_Z_MM - 1.0),
    )
    dabs = Part()
    for side in (-1, 1):
        dabs += Pos(X_AXIS_MM + side * NOSE_W_MM / 2, PIN_Y_MM, PIN_Z_MM) * Sphere(1.8)
    body = rear + under_pcb + around_terminal + dabs - part - backstop_pin()
    for solid in pd.named().values():
        body -= solid
    return body


def to_print(part: Part) -> Part:
    """Stand the part on its nose face: print Z = -Y, bed at z = 0, centred in XY."""
    turned = Pos(0, 0, FACE_Y_MM) * Rot(-90, 0, 0) * Pos(-X_AXIS_MM, 0, -(FLOOR_TOP_Z_MM + TOP_Z_MM) / 2) * part
    return turned


EXPORT_DIR = Path(__file__).resolve().parent.parent / "exports" / "build-b"
PART_NAME = "P7 USB-C inlet"
STEM = "P7_usbc_inlet"


def write_stl(shape, path: Path) -> None:
    export_stl(shape, str(path), tolerance=0.01, angular_tolerance=0.1)


def half(shape: Part) -> Part:
    """The X <= axis half, for the section render."""
    return shape & box((-50, 0), (REAR_Y_MM - 50, U7_OUTER_Y_MM + 50), (0, 60))


def labelled(shape: Part, name: str) -> Part:
    shape.label = name
    return shape


def write_render_aids(part: Part, pd: Board, aids: Path) -> None:
    aids.mkdir(parents=True, exist_ok=True)
    cast = glue(part, pd)
    write_stl(backstop_pin(), aids / "backstop_pin.stl")
    write_stl(half(backstop_pin()), aids / "half_backstop_pin.stl")
    write_stl(cast, aids / "glue.stl")
    write_stl(half(part), aids / "P7_half.stl")
    write_stl(half(cast), aids / "half_glue.stl")
    for name, body in pd.named().items():
        write_stl(half(body), aids / f"half_{name}.stl")
    print(f"glue {cast.volume / 1000:.2f} cm3 in {len(cast.solids())} solid(s)")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path, nargs="?", default=EXPORT_DIR)
    ap.add_argument("--aids-dir", type=Path, help="also write render aids (pin, glue, half bodies) here")
    args = ap.parse_args()
    part = inlet()
    pd = board()
    if not part.is_valid or len(part.solids()) != 1:
        raise RuntimeError(f"P7 is not one valid solid ({len(part.solids())} solids)")
    ref_dir = args.out_dir / "ref"
    ref_dir.mkdir(parents=True, exist_ok=True)
    write_stl(part, args.out_dir / f"{STEM}.stl")
    printed = to_print(part)
    write_stl(printed, args.out_dir / f"{STEM}_print.stl")
    export_step(labelled(printed, PART_NAME), str(args.out_dir / f"{STEM}_print.step"))
    for name, body in pd.named().items():
        write_stl(body, ref_dir / f"{name}.stl")
    bodies = [labelled(part, PART_NAME)] + [labelled(body, name) for name, body in pd.named().items()]
    export_step(Compound(children=bodies), str(args.out_dir / "p7_inlet.step"))
    if args.aids_dir:
        write_render_aids(part, pd, args.aids_dir)

    bb = part.bounding_box()
    print(f"P7: X {bb.min.X:.2f}..{bb.max.X:.2f}  Y {bb.min.Y:.2f}..{bb.max.Y:.2f}  Z {bb.min.Z:.2f}..{bb.max.Z:.2f}  "
          f"volume {part.volume / 1000:.2f} cm3")
    print(f"PCB: Y {PCB_REAR_Y_MM:.2f}..{PCB_FRONT_Y_MM:.2f}  Z {PCB_BOTTOM_Z_MM:.2f}..{PCB_TOP_Z_MM:.2f}  "
          f"socket axis Z {SOCKET_AXIS_Z_MM:.2f}")
    print(f"pin axis: Y {PIN_Y_MM:.3f}  Z {PIN_Z_MM:.3f}; glue top Z {GLUE_TOP_Z_MM:.2f}; "
          f"DIP stop face Y {DIP_STOP_Y_MM:.2f}; rails Z {DIP_RAIL_Z_MM:.2f}")


if __name__ == "__main__":
    main()
