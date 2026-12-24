"""What the renders show of the inside besides the modelled parts: cables, plugs, connectors, small boards and screws,
in cabinet coordinates (mm). scene.py draws them.

The connectors are where the user's photos and the parts list put them; the cable routes between them are
illustrative. The two PinSim cables (button encoder, stick sensor) use the PC's two stacked USB ports at the back; the
NFC reader and P3's front socket use the ports at the front.

Check that no cable runs through a part (needs the meshes from meshes.py):
    uv run -q --with trimesh --with numpy --with scipy --with rtree --with embreex python wiring.py MESH_DIR
"""
import json
import math
import sys
from dataclasses import dataclass
from pathlib import Path

T20 = math.radians(20)
X, Y, Z = (1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)
UP_FACE = (0.0, math.sin(T20), math.cos(T20))  # up along the screen face U4
IN_FACE = (0.0, math.cos(T20), -math.sin(T20))  # from U4 into the cabinet
WORLD, FACE, WALL_L = (X, Y, Z), (X, UP_FACE, IN_FACE), (Y, Z, X)  # axes of a box: width, height, depth


def add(p, *steps):
    """p moved by (distance, direction) steps."""
    for d, axis in steps:
        p = tuple(a + d * b for a, b in zip(p, axis))
    return p


def face(u, v, n):
    """u along X, v up the screen face from its bottom edge, n inwards from U4's outer surface."""
    return add((u, 0.0, 98.3), (v, UP_FACE), (n, IN_FACE))


@dataclass(frozen=True)
class Box:
    centre: tuple
    size: tuple  # along `axes`
    material: str
    axes: tuple = WORLD
    bevel: float = 0.4


@dataclass(frozen=True)
class Rod:
    base: tuple
    axis: tuple
    length: float
    radius: float
    material: str


@dataclass(frozen=True)
class Cable:
    name: str
    points: tuple  # the cable passes through each, smoothly
    radius: float
    material: str


@dataclass(frozen=True)
class ButtonHead:
    """M3 button head screw (ISO 7380), hex socket."""

    base: tuple
    axis: tuple


# ----------------------------------------------------------------------------- connectors
PC_BACK_X, PC_FRONT_X = 212.5, 110.0  # the Beelink's port faces: "back" looks right, "front" looks left
PC_USB_Y, PC_USB_LOWER_Z, PC_USB_UPPER_Z = 31.0, 19.5, 28.2
PC_HDMI = (PC_BACK_X, 72.0, 29.6)
PC_DC = (PC_BACK_X, 115.0, 30.0)
PC_FRONT_USB = (PC_FRONT_X, 68.8, 30.0)
PC_FRONT_USB_2 = (PC_FRONT_X, 91.0, 30.0)
PC_AUDIO = (PC_FRONT_X, 48.6, 31.5)
LEFT, RIGHT = (-1.0, 0.0, 0.0), X
USB_A_PLUG, HDMI_PLUG = (35.0, 16.0, 7.6), (36.0, 20.0, 11.0)  # length, width, thickness
DC_PLUG_LEN, AUDIO_PLUG_LEN = 22.0, 28.0

BOARD_N = 34.9  # the driver board's component side
BOARD_U, BOARD_V = 186.5, 96.4  # its top edge, left end seen from the front
DRIVER_DC = face(193.0, BOARD_V, BOARD_N + 5.5)
DRIVER_HDMI = face(216.5, BOARD_V, BOARD_N + 3.5)
DRIVER_HDMI_PLUG = (26.0, 20.0, 10.0)

READER_PORT = (273.8, 126.8, 242.4)  # end of its USB-C receptacle, facing right
USB_C_PLUG = (22.0, 11.0, 6.5)

WAGO = (322.0, 100.0, 13.1)
BUCK5 = (140.0, 11.5, 75.0)  # the amp's 5 V converter, on a tie mount on U3
U3_MOUNT = (302.0, 6.7, 55.0)
W1_MOUNT_UV = (210.0, 118.0)
W1_BACK_N = 19.32

ISOLATOR = (5.16, 77.0, 128.0)  # P18's centre on U1's inner face, above the left handhold cup, beside the amp
ISOLATOR_BOARD_X = 5.16 + 3.0 + 5.0  # P18: 3 base, 5 standoffs
AMP_PADS = face(50.0, 25.0, 22.0)
JACK_LUGS = face(68.5, 27.5, 24.0)


def plug(at, axis, size, material="black", axes=None):
    """A plug's body, from the port face outwards."""
    length, width, thickness = size
    side, flat = axes or ((Y, Z) if abs(axis[0]) > 0.9 else (X, IN_FACE))
    return Box(add(at, (length / 2, axis)), (width, thickness, length), material, (side, flat, axis), 1.5)


def on_board(u_mm, v_mm, w, h, t, material, lift=0.0):
    """A component of the driver board: u from its left end seen from the front, v down from its top edge."""
    return Box(face(BOARD_U + u_mm, BOARD_V - v_mm, BOARD_N + lift + t / 2), (w, h, t), material, FACE, 0.3)


def fittings():
    out = [
        plug((PC_BACK_X, PC_USB_Y, PC_USB_LOWER_Z), RIGHT, USB_A_PLUG),
        plug((PC_BACK_X, PC_USB_Y, PC_USB_UPPER_Z), RIGHT, USB_A_PLUG),
        plug(PC_HDMI, RIGHT, HDMI_PLUG),
        plug(PC_FRONT_USB, LEFT, USB_A_PLUG),
        plug(PC_FRONT_USB_2, LEFT, USB_A_PLUG),
        plug(DRIVER_HDMI, UP_FACE, DRIVER_HDMI_PLUG),
        plug(READER_PORT, RIGHT, USB_C_PLUG, axes=(Z, Y)),
        Rod(PC_DC, RIGHT, DC_PLUG_LEN, 5.0, "black"),
        Rod(DRIVER_DC, UP_FACE, DC_PLUG_LEN, 5.0, "black"),
        Rod(PC_AUDIO, LEFT, AUDIO_PLUG_LEN, 3.5, "black"),
        # the driver board's parts, from its photo
        on_board(6.8, 5.5, 9.0, 13.0, 11.0, "black"),  # DC jack
        on_board(30.0, 5.0, 15.0, 12.0, 6.0, "steel"),  # HDMI
        on_board(57.0, 5.0, 31.0, 10.0, 12.5, "vga blue"),
        on_board(57.0, 14.0, 26.0, 4.5, 8.0, "white plastic"),
        on_board(81.0, 4.0, 9.0, 11.0, 10.0, "steel"),  # AV
        on_board(55.0, 33.0, 20.0, 18.0, 2.0, "black"),  # scaler
        on_board(16.0, 23.0, 7.0, 10.0, 2.5, "black"),
        on_board(22.0, 38.0, 8.0, 8.0, 6.0, "black"),
        on_board(52.0, 61.0, 30.0, 5.0, 3.0, "white plastic"),  # the panel's ribbon socket
        on_board(8.0, 56.0, 11.0, 8.0, 6.0, "white plastic"),  # backlight
        on_board(84.0, 50.0, 6.0, 20.0, 5.0, "white plastic"),  # keypad
        # amp and headphone jack behind P3
        Box(face(46.2, 26.7, 11.7), (29.5, 18.6, 20.0), "black", FACE, 0.8),
        Box(face(48.0, 17.6, 18.0), (34.0, 1.6, 24.0), "pcb green", FACE, 0.2),
        Box(face(68.5, 27.5, 8.1), (10.5, 9.0, 13.0), "black", FACE, 0.4),
        # power: two 3-way lever connectors, the amp's converter on its mount, tie mounts for the screen's lead
        Box(add(BUCK5, (-3.5, Y)), (20.0, 3.0, 20.0), "white plastic"),
        Box(BUCK5, (22.0, 4.0, 17.0), "buck blue"),
        Box(add(BUCK5, (0.2, Y)), (23.0, 5.0, 2.5), "black"),
        Box(U3_MOUNT, (20.0, 3.0, 20.0), "white plastic"),
        Box(face(*W1_MOUNT_UV, W1_BACK_N + 1.5), (20.0, 20.0, 3.0), "white plastic", FACE),
        # the NFC reader's receptacle and chips (its front looks to the back of the unit)
        Box((269.5, 126.8, 242.4), (8.0, 3.4, 9.0), "steel"),
        Box((254.0, 125.6, 247.0), (5.0, 1.2, 5.0), "black chip"),
        Box((254.0, 125.6, 238.0), (5.0, 1.2, 5.0), "black chip"),
        Box((260.5, 125.7, 247.0), (3.0, 1.4, 3.5), "steel"),
        Box((260.5, 125.7, 238.0), (3.0, 1.4, 3.5), "steel"),
    ]
    for dy in (-7.0, 7.0):
        body = add(WAGO, (dy, Y))
        out.append(Box(body, (20.4, 13.1, 15.7), "white plastic", bevel=1.0))
        out += [Box(add(body, (dx, X), (9.0, Z)), (4.5, 11.0, 3.0), "lever orange") for dx in (-6.0, 0.0, 6.0)]
    return out + isolator()


def isolator():
    """P18 on U1's inner face with the stereo 600:600 transformer board (45 x 30): two transformers, a screw terminal
    at each end."""
    def at(along, up, x):
        return (x, ISOLATOR[1] + along, ISOLATOR[2] + up)

    top = ISOLATOR_BOARD_X + 1.6  # the board's component side
    out = [Box(at(0, 0, 5.16 + 1.5), (49.0, 34.0, 3.0), "print", WALL_L, 0.8),
           Box(at(0, 0, ISOLATOR_BOARD_X + 0.8), (45.0, 30.0, 1.6), "pcb yellow", WALL_L, 0.2)]
    for a in (-18.0, 18.0):
        for b in (-11.5, 11.5):
            out.append(Rod(at(a, b, 5.16 + 3.0), X, 5.0, 3.5, "print"))
            out.append(ButtonHead(at(a, b, top), X))
    for b in (-7.0, 7.0):
        out.append(Box(at(0, b, top + 5.5), (13.0, 11.0, 9.0), "coil red", WALL_L, 1.0))
        out.append(Box(at(0, b, top + 7.0), (6.0, 13.5, 13.0), "white plastic", WALL_L, 0.4))
    for a in (-18.5, 18.5):
        out.append(Box(at(a, 0, top + 5.0), (7.6, 15.5, 10.0), "terminal blue", WALL_L, 0.6))
        out += [Rod(at(a, b, top + 9.9), X, 0.3, 1.7, "steel") for b in (-5.0, 0.0, 5.0)]
    return out


def terminal(end, wire):
    """Where a wire enters the isolator's terminal: end -1 (towards the screen) or 1, wire -1, 0 or 1."""
    return (ISOLATOR_BOARD_X + 1.6 + 3.5, ISOLATOR[1] + end * 22.5, ISOLATOR[2] + 5.0 * wire)


def screws():
    """The visible button heads into heat-set inserts: speakers, carrier plate W1, driver board and keypad."""
    at = [(u + du, 101.8 + dv, 31.16) for u in (67.4, 415.2) for du in (-12, 12) for dv in (-32, 32)]
    at += [(u, v, W1_BACK_N) for u in (106.5, 376.1) for v in (70.4, 126.4)]
    at += [(u, v, W1_BACK_N) for u in (119.55, 363.05) for v in (45.0, 145.0)]
    at += [(u, v, BOARD_N) for u, v in ((197.2, 31.9), (274.0, 31.9), (273.4, 92.4), (188.3, 92.4), (298.5, 45.2),
                                        (298.5, 91.0))]
    return [ButtonHead(face(*p), IN_FACE) for p in at]


# ----------------------------------------------------------------------------- cables
def pair(name, points, gap, radius, materials=("wire red", "black")):
    """Two wires side by side: offset across the route, horizontally."""
    out = []
    for sign, material in zip((1, -1), materials):
        shifted = []
        for i, p in enumerate(points):
            a, b = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
            sx, sy = b[1] - a[1], a[0] - b[0]
            length = math.hypot(sx, sy) or 1.0
            shifted.append((p[0] + sign * gap / 2 * sx / length, p[1] + sign * gap / 2 * sy / length, p[2]))
        out.append(Cable(f"{name} {material}", tuple(shifted), radius, material))
    return out


def cables():
    usb_end = PC_BACK_X + USB_A_PLUG[0]
    hdmi_end = add(DRIVER_HDMI, (DRIVER_HDMI_PLUG[0], UP_FACE))
    dc_end = add(DRIVER_DC, (DC_PLUG_LEN, UP_FACE))
    out = [
        # through P6, round, and over both plugs to the opening in U3
        Cable("PinSim encoder USB", ((usb_end - 2, 31, 19.5), (268, 31, 19.5), (284, 35, 20), (291, 46, 23), (285, 57, 29),
                                     (268, 58, 37), (251, 48, 41), (241, 33, 39), (237.5, 18, 31), (237.5, 5, 21.5),
                                     (237.5, -20, 20)), 2.25, "black"),
        Cable("PinSim stick sensor USB", ((usb_end - 2, 31, 28.2), (262, 31, 29), (275, 25, 29), (274, 13, 26),
                                          (261, 9, 22.5), (249, 5.5, 21), (246, -4, 21), (246, -20, 21)), 2.0, "white cable"),
        Cable("HDMI", (add(hdmi_end, (-2, UP_FACE)), add(hdmi_end, (4, UP_FACE)), (224, 93, 203), (246, 102, 194), (280, 104, 172),
                       (308, 100, 130), (318, 92, 80), (312, 82, 34), (290, 74, 17), (266, 72, 23), (PC_BACK_X + HDMI_PLUG[0] - 2, 72, 29.6)),
              3.2, "black"),
        Cable("NFC reader USB", ((READER_PORT[0] + USB_C_PLUG[0] - 2, 126.8, 242.4), (311, 126, 236), (312, 126, 218), (294, 126, 205),
                                 (240, 126, 200), (180, 124, 192), (140, 116, 166), (112, 106, 120), (84, 98, 76),
                                 (63, 93, 46), (62, 91, 32), (PC_FRONT_X - USB_A_PLUG[0] + 2, 91, 30)),
              1.75, "white cable"),
        Cable("front USB socket", ((PC_FRONT_X - USB_A_PLUG[0] + 2, 68.8, 30), (62, 68, 34), (52, 55, 62), (66, 38, 98),
                                   (86, 36, 112), face(90.5, 27.5, 24)), 2.0, "grey"),
        Cable("PC audio", ((PC_FRONT_X - AUDIO_PLUG_LEN + 2, 48.6, 31.5), (66, 47, 38), (55, 40, 66), (60, 34, 100), JACK_LUGS),
              1.6, "black"),
        # 12 V
        Cable("12 V to the lever connectors", ((394, 75, 13), (382, 80, 11), (360, 88, 10), (345, 94, 11), (333, 100, 12)),
              2.0, "black"),
        Cable("12 V to the PC", ((311, 100, 12), (290, 112, 9), (262, 118, 12), (244, 116, 24),
                                 (PC_BACK_X + DC_PLUG_LEN - 2, 115, 30)), 2.0, "black"),
        Cable("12 V to the screen", ((322, 86, 18), (314, 50, 12), (303, 14, 36), add(U3_MOUNT, (4, Y)), (306, 16, 80),
                                     face(312, 30, W1_BACK_N + 5), face(309, 106, W1_BACK_N + 5),
                                     face(280, 120, W1_BACK_N + 5), face(*W1_MOUNT_UV, W1_BACK_N + 6),
                                     face(196, 126, W1_BACK_N + 12), add(dc_end, (-2, UP_FACE))), 2.0, "black"),
        Cable("12 V to the amp's converter", ((317, 114, 21), (300, 126, 19), (262, 129, 19), (236, 130, 36), (215, 129, 57), (172, 124, 64), (143, 100, 64),
                                              (138, 50, 62), (139, 20, 58), add(BUCK5, (-8, Z))), 1.2, "black"),
    ]
    out += pair("20 V", ((435, 123.5, 24), (440, 112, 20), (452, 98, 16), (455, 84, 14), (447, 76, 13)), 2.4, 1.0)
    out += pair("5 V", (add(BUCK5, (8, Z)), (138, 22, 92), (116, 34, 108), (86, 44, 106), (62, 46, 106), AMP_PADS), 1.8, 0.75)
    # speakers: leads at their lower ends; the right one passes under the screen stack
    out += pair("left speaker", (face(67.4, 72, 32.5), face(68, 52, 34), face(60, 36, 32), AMP_PADS), 1.8, 0.75)
    out += pair("right speaker", (face(415.2, 72, 32.5), face(402, 40, 30), (385, 27, 97), (300, 26, 95), (200, 26, 95),
                                  (120, 27, 97), (84, 34, 104), AMP_PADS), 1.8, 0.75)
    # sound: jack -> isolator -> amp (yellow ground, green left, red right)
    for wire, material in zip((-1, 0, 1), ("wire yellow", "wire green", "wire red")):
        shift = 1.7 * wire
        a, b = terminal(-1, wire), terminal(1, wire)
        out.append(Cable(f"jack to isolator {material}", (add(JACK_LUGS, (shift, X)), (52 + shift, 48, 118 + shift),
                                                          (32, 50, 122 + shift), add(a, (-6, Y)), add(a, (2, Y))), 0.7, material))
        out.append(Cable(f"isolator to amp {material}", (add(b, (-2, Y)), add(b, (7, Y)), (24, 108 - shift, 121 + shift),
                                                         (36, 100, 112 + shift), (42 + shift, 70, 110), add(AMP_PADS, (shift, X))),
                         0.7, material))
    return out


def smooth(points, per_segment=12):
    """Catmull-Rom spline through the points, as a polyline."""
    p = [tuple(2 * a - b for a, b in zip(points[0], points[1])), *points,
         tuple(2 * a - b for a, b in zip(points[-1], points[-2]))]
    out = []
    for p0, p1, p2, p3 in zip(p, p[1:], p[2:], p[3:]):
        for i in range(per_segment):
            t = i / per_segment
            out.append(tuple(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
                             for a, b, c, d in zip(p0, p1, p2, p3)))
    return [*out, tuple(points[-1])]


# ----------------------------------------------------------------------------- check
def check(mesh_dir: Path) -> int:
    """Prints where a cable enters a part or another cable. Its two ends are left out: they are in a connector."""
    import numpy as np
    import trimesh

    build = Path(__file__).resolve().parent.parent / "exports/build-b"
    entries = json.loads((mesh_dir / "manifest.json").read_text())["meshes"]
    parts = {e["name"]: trimesh.load(mesh_dir / e["file"]) for e in entries if e["role"] in ("part", "cart_seated")}
    for path in [*build.glob("P[34567]*.stl"), *build.glob("P1[034]_*.stl"), *(build / "ref").glob("*.stl")]:
        if "_print" not in path.stem and "test" not in path.stem and "coupon" not in path.stem:
            parts[path.stem] = trimesh.load(path)
    problems = 0
    lines = {c.name: (np.array(smooth(c.points)), c.radius) for c in cables()}
    for name, (line, radius) in lines.items():
        along = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        middle = line[(along > 8) & (along < along[-1] - 8)]
        for part, mesh in parts.items():
            low, high = mesh.bounds
            near = middle[((middle > low - radius) & (middle < high + radius)).all(axis=1)]
            if len(near) == 0 or part.startswith("P6"):  # P6 is a clip: it holds the cable
                continue
            depth = trimesh.proximity.signed_distance(mesh, near) + radius
            if depth.max() > 0.3:
                problems += 1
                print(f"{name}: {depth.max():.1f} mm into {part} at {near[depth.argmax()].round(0).tolist()}")
        for other, (line2, radius2) in lines.items():
            if other <= name or name.rsplit(" ", 2)[0] == other.rsplit(" ", 2)[0]:
                continue
            gap = np.linalg.norm(middle[:, None] - line2[None, 12:-12], axis=2) - radius - radius2
            if gap.size and gap.min() < -0.8:
                problems += 1
                print(f"{name}: {-gap.min():.1f} mm into cable {other} at {middle[gap.min(axis=1).argmin()].round(0).tolist()}")
    print(f"{len(lines)} cables, {len(parts)} parts, {problems} problems")
    return problems


if __name__ == "__main__":
    sys.exit(1 if check(Path(sys.argv[1])) else 0)
