#!/usr/bin/env python3
"""Quick concept render of the compact arcade cabinet (no Blender).

Tiny painter's-algorithm renderer on PIL: flat-shaded polygons, perspective
camera, back-face culling, decals drawn right after their parent face.
All dims in mm. X = width (left->right), Y = depth (front=0 -> back), Z = up.

Usage: python3 concept_render.py OUT_DIR [--brass]
"""
import math
import sys
from dataclasses import dataclass
from pathlib import Path

import numpy as np

import panel_art
from PIL import Image, ImageDraw

# ---------------------------------------------------------------- parameters
P = dict(
    W=360.0,          # outer width
    t=6.0,            # sheet thickness
    front_h=90.0,     # front face height
    panel_depth=170.0,  # control panel horizontal depth
    panel_angle=10.0,   # control panel tilt (deg, rising toward the back)
    screen_face=205.0,  # length of the screen face along its slope
    screen_tilt=20.0,   # screen face tilt back from vertical (deg)
    depth=300.0,        # overall depth
    finger=35.0,        # target finger length
    scr_w=256.0, scr_h=144.0,  # 11.6" 16:9 active area
    bezel_w=264.0, bezel_h=152.0,  # bezel opening
    start_pos="between",  # front | side | panel_corner | between | behind
    side_buttons=True,   # one button per side panel (pinball flippers / L-R)
    grille="printed",    # wood | printed
    btn_shift=68.0,      # shift the 6-button cluster right (mm)
    stick_shift=23.0,    # shift the stick right (mm)
    between_u=152.0, between_v=(94.0, 138.0),
    trackball=False,     # 3" trackball between stick and buttons
    ball_u=215.0, ball_v=72.0,
    click_row_v=158.0,   # start_pos="click_row": row behind the ball, along the panel
    click_v=28.0, click_du=21.0,  # start_pos="clicks_front": L/R clicks in front of the ball (v, half-spacing)
    ss_du=80.0, ss_v=150.0,  # start_pos="clicks_front": start/select offset from ball_u, and v
    sq_du=80.0, sq_dv=60.0,  # start_pos="ball_square": half-spacing of the 4 buttons around the ball
    # side (flipper) button centre, copied from the Mini PinSim Mini box (Thingiverse 4396382):
    # measured horizontally from the front face and vertically down from the top surface above it
    flipper_from_front=95.3, flipper_below_top=45.6,
    hood=0.0,            # side panels + top stand proud of the screen face by this much (mm, along its normal)
    bumpers=False,       # TPU bumpers on the convex corners of both side panels
    bumper_mm=18.0,      # how far the bumpers stand proud of every face
    handholds=False,     # carry slots in both side panels
    handhold_y=175.0, handhold_z=90.0, handhold_len=80.0, handhold_h=28.0,
    stick_at=None,       # (u, v) of the stick; None = computed from stick_shift
    buttons_at=None,     # [(u, v)] of the 30 mm buttons; None = the 6-button arc from btn_shift
    show_front_details=True,  # USB port + coin badge on the front face
    front_docked=False,  # another box sits against the front face: no bumpers on the front corners
)

WOOD = (222, 190, 150)
WOOD_TOP = (228, 198, 160)
ENDGRAIN = (150, 105, 65)
KERF = (70, 45, 28)
BRASS = (196, 160, 80)
BTN_RING = (20, 50, 150)
BTN_CAP = (60, 140, 230)
START_CAP = (235, 235, 235)
BLACK = (18, 18, 22)
ENGRAVE = (138, 92, 55)
TPU = (66, 48, 36)  # dark brown TPU, close to the stained-walnut look
SLOT = (40, 32, 28)
BUMPER_ARM_MM = 30.0  # bumper length along each edge from the corner
BUMPER_WRAP_MM = 14.0  # how far a bumper wraps onto the perimeter panels
BUMPER_ARC_STEPS = 8  # facets of the rounded outer corner


def profile(p):
    """Side profile (y, z), CCW, plus the name of each edge's panel."""
    a = math.radians(p["panel_angle"])
    s = math.radians(p["screen_tilt"])
    B = (0.0, p["front_h"])
    C = (p["panel_depth"], p["front_h"] + p["panel_depth"] * math.tan(a))
    if p["screen_face"] <= 0:  # plain controller box: the back panel rises straight to the control panel
        if abs(p["depth"] - p["panel_depth"]) > 1e-6:
            raise ValueError("a box without a screen needs depth == panel_depth")
        return [(0.0, 0.0), (p["depth"], 0.0), C, B], ["bottom", "back", "panel", "front"]
    D = (C[0] + p["screen_face"] * math.sin(s), C[1] + p["screen_face"] * math.cos(s))
    if p["panel_depth"] <= 0:  # screen unit: the screen face starts at the top of the front face
        return [(0.0, 0.0), (p["depth"], 0.0), (p["depth"], D[1]), D, C], ["bottom", "back", "top", "screen", "front"]
    pts = [(0.0, 0.0), (p["depth"], 0.0), (p["depth"], D[1]), D, C, B]
    names = ["bottom", "back", "top", "screen", "panel", "front"]
    return pts, names


@dataclass
class Outline:
    side: list  # side-panel outline, (y, z) points, CCW
    panels: list  # perimeter-panel outline, (y, z) points, CCW
    names: list  # panel name of each `panels` edge (edge i goes from point i to point i+1)


def outline(p):
    """Side and perimeter outlines; with p["hood"] > 0 the sides and top stand proud of the screen face."""
    pts, names = profile(p)
    hood = p["hood"]
    if hood <= 0:
        return Outline(side=pts, panels=pts, names=names)
    s = math.radians(p["screen_tilt"])
    a = math.radians(p["panel_angle"])
    H, t = pts[2][1], p["t"]
    C = np.array(pts[4])
    has_panel = "panel" in names
    face_dir = np.array([math.sin(s), math.cos(s)])
    out_n = np.array([-math.cos(s), math.sin(s)])
    # cheek edge: the screen face line moved out by `hood`; C2 is where it meets the control panel,
    # or the front face plane (y = 0) when there is no control panel
    origin = C + out_n * hood
    if has_panel:
        B = np.array(pts[5])
        cp_dir = np.array([math.cos(a), math.sin(a)])
        k, _ = np.linalg.solve(np.column_stack([face_dir, -cp_dir]), B - origin)
    else:
        k = -origin[0] / face_dir[0]
    C2 = origin + k * face_dir
    D2 = origin + (H - origin[1]) / face_dir[1] * face_dir
    D_t = C + (H - t - C[1]) / face_dir[1] * face_dir  # screen face meets the underside of the visor
    lip_low = np.array([D2[0], H - t])
    corners = [pts[0], pts[1], pts[2]]
    tail = [tuple(B)] if has_panel else []
    return Outline(
        side=corners + [tuple(D2), tuple(C2)] + tail,
        panels=corners + [tuple(D2), tuple(lip_low), tuple(D_t), tuple(C)] + tail,
        names=["bottom", "back", "top", "lip", "lip_under", "screen"] + (["panel", "front"] if has_panel else ["front"]),
    )


# 482.6 mm (19") wide variant, same width as the PinSim mini controller box:
# 15.6" screen, 3" trackball centred between stick and buttons, start/select behind the ball.
WIDE = dict(
    W=482.6, screen_face=245.0,
    scr_w=344.0, scr_h=194.0, bezel_w=350.0, bezel_h=200.0,
    grille_w=24.0, grille_h=70.0,
    trackball=True, ball_u=228.0, ball_v=72.0, start_pos="behind_ball",
    stick_shift=33.0, btn_shift=200.0,
)


def flipper_yz(p):
    """(y, z) of the side button centre on the side panels."""
    y = p["flipper_from_front"]
    top_z = p["front_h"] + y * math.tan(math.radians(p["panel_angle"]))
    return y, top_z - p["flipper_below_top"]


# Chosen panel layout: L/R mouse clicks 60 mm apart in front of the ball, ball pushed back,
# start/select spread either side of it.
CLICKS_FRONT = dict(WIDE, start_pos="clicks_front", panel_depth=185.0, ball_v=112.0, click_du=30.0)


# 4 buttons around the ball: L/R clicks at the front corners, select/start at the back corners.
# Corner buttons must clear the ~120 mm square trackball housing under the panel (nut r 16-20 mm).
# Build A ("big"): 15.6" portable monitor, mini-ITX + RX 6600, trackball, rugged shell.
BUILD_BIG = dict(CLICKS_FRONT, depth=320.0, hood=20.0, bumpers=True, handholds=True)
# Build B ("small"): the user's 10.1" panel on a PCB800099 driver (1024x600 50-pin TTL module, outline
# ~235 x 143, active 222.7 x 125.3), no trackball, 360 mm concept-v2 layout (start/select between stick and
# buttons), Beelink S12 Pro, rugged shell.
BUILD_SMALL = dict(scr_w=222.7, scr_h=125.3, bezel_w=225.0, bezel_h=128.0, screen_face=195.0,
                   grille_w=30.0, grille_h=80.0, hood=15.0, bumpers=True, handholds=True)
# The user's existing Mini PinSim Mini controller box (Thingiverse 4396382), measured from its SVGs:
# 482.6 wide incl. tabs, 155.2 deep, front 60, back 98.3; all buttons 30 mm, stick centred.
PINSIM = dict(
    W=482.6, front_h=60.0, panel_depth=155.2, depth=155.2, panel_angle=math.degrees(math.atan2(38.3, 155.2)),
    screen_face=0.0, start_pos="none", show_front_details=False,
    stick_at=(241.3, 79.8),
    buttons_at=[(96.3, 79.8), (146.3, 79.8),  # two on the left of the stick
                (336.3, 61.8), (336.3, 97.8), (367.6, 79.8), (367.6, 115.8), (403.6, 79.8), (403.6, 115.8)],
)
PINSIM_GAP_MM = 2.0  # between the PinSim's back face and the screen unit's front face


def docked_scene(pinsim, unit):
    """The PinSim box with a screen unit docked behind it, centred, as one scene (for front-ish views)."""
    sc = build(pinsim)
    behind = build(unit)
    sc.merge(behind, ((pinsim["W"] - unit["W"]) / 2, pinsim["depth"] + PINSIM_GAP_MM, 0.0), layer_shift=-10)
    return sc
# Build B (revised): screen + PC unit that docks behind the PinSim. Its front face matches the PinSim's
# back height, so the PinSim's top runs straight into the screen face.
BUILD_B_UNIT = dict(
    W=482.6, front_h=98.3, panel_depth=0.0, depth=150.0, screen_face=180.0,
    scr_w=222.7, scr_h=125.3, bezel_w=225.0, bezel_h=128.0, grille_w=46.0, grille_h=90.0,
    start_pos="none", side_buttons=False, show_front_details=False, front_docked=True,
    handholds=True, handhold_y=80.0, handhold_z=62.0, handhold_len=90.0, handhold_h=36.0,
)
SQUARE_A = dict(WIDE, start_pos="ball_square", panel_depth=185.0, ball_v=96.0, sq_du=80.0, sq_dv=60.0)
SQUARE_B = dict(WIDE, start_pos="ball_square", panel_depth=200.0, ball_v=103.0, sq_du=75.0, sq_dv=75.0)


# ---------------------------------------------------------------- camera
class Cam:
    def __init__(self, eye, target, fov=32, size=(1600, 1200)):
        self.eye = np.array(eye, float)
        f = np.array(target, float) - self.eye
        self.f = f / np.linalg.norm(f)
        r = np.cross(self.f, [0, 0, 1.0])
        self.r = r / np.linalg.norm(r)
        self.u = np.cross(self.r, self.f)
        self.size = size
        self.k = (size[0] / 2) / math.tan(math.radians(fov) / 2)

    def proj(self, pt):
        d = np.asarray(pt, float) - self.eye
        z = d @ self.f
        return (self.size[0] / 2 + self.k * (d @ self.r) / z,
                self.size[1] / 2 - self.k * (d @ self.u) / z)

    def depth(self, pt):
        return (np.asarray(pt, float) - self.eye) @ self.f


LIGHT = np.array([-0.45, -0.7, 0.75])
LIGHT /= np.linalg.norm(LIGHT)


def shade(color, n, amb=0.5):
    k = amb + (1 - amb) * max(0.0, float(np.dot(n, LIGHT)))
    return tuple(int(min(255, c * k)) for c in color)


class Scene:
    def __init__(self):
        self.groups = []  # (layer, sort_anchor, [(poly3d, color, normal, outline, emissive)], cull, occludable)
        self.occluders = []  # each (eye, points (N, 3)) -> bool (N,): True where a box hides the point

    def add(self, polys, anchor=None, layer=0, cull=None, occludable=False):
        """`cull`: list of face normals; the group is skipped unless the camera is in front of one of them.

        `occludable`: drop each polygon whose centre one of `self.occluders` reports hidden (for parts drawn
        on a higher layer that can still sit behind a box).
        """
        if anchor is None:
            anchor = np.mean([np.mean(p[0], axis=0) for p in polys], axis=0)
        self.groups.append((layer, anchor, polys, cull, occludable))

    def merge(self, other, offset, layer_shift):
        """Add another scene's content, moved by `offset` (x, y, z) mm.

        `layer_shift` is added to its layers: a negative value draws all of it before this scene, which is
        right when it sits entirely behind this one as seen by the camera (e.g. a unit docked behind a box).
        """
        off = np.asarray(offset, float)
        for layer, anchor, polys, cull, occludable in other.groups:
            moved = [(pts + off, color, n, outline, emissive) for pts, color, n, outline, emissive in polys]
            self.groups.append((layer + layer_shift, anchor + off, moved, cull, occludable))
        for occ in other.occluders:
            self.occluders.append(lambda eye, pts, occ=occ: occ(eye - off, pts - off))

    def render(self, cam, ss=2):
        W, H = cam.size
        img = Image.new("RGB", (W * ss, H * ss), (245, 243, 238))
        dr = ImageDraw.Draw(img)
        order = sorted(self.groups, key=lambda g: (g[0], -cam.depth(g[1])))
        for _, anchor, polys, cull, occludable in order:
            if cull is not None and all(np.dot(c, cam.eye - anchor) <= 0 for c in cull):
                continue  # mounted on a face pointing away from the camera
            if occludable and self.occluders:
                centres = np.array([np.mean(q[0], axis=0) for q in polys])
                hidden = np.any([occ(cam.eye, centres) for occ in self.occluders], axis=0)
                polys = [q for q, h in zip(polys, hidden) if not h]
            for poly, color, n, outline, emissive in polys:
                c = np.mean(poly, axis=0)
                if n is not None and np.dot(n, cam.eye - c) <= 0:
                    continue  # back-face cull
                pts = [tuple(v * ss for v in cam.proj(q)) for q in poly]
                col = color if (emissive or n is None) else shade(color, n)
                dr.polygon(pts, fill=col)
                if outline:
                    dr.line(pts + [pts[0]], fill=outline, width=max(1, ss))
        return img.resize((W, H), Image.LANCZOS)


def inside_polygon(pts, outline):
    """Even-odd test of 2D points (N, 2) against a closed polygon (M, 2)."""
    x, y = pts[:, 0:1], pts[:, 1:2]
    a = np.asarray(outline, float)
    b = np.roll(a, -1, axis=0)
    crosses = (a[:, 1] > y) != (b[:, 1] > y)
    with np.errstate(divide="ignore", invalid="ignore"):
        xi = a[:, 0] + (y - a[:, 1]) * (b[:, 0] - a[:, 0]) / (b[:, 1] - a[:, 1])
    return np.count_nonzero(crosses & (x < xi), axis=1) % 2 == 1


OCCLUSION_SAMPLES = 90  # points tested along each eye -> point segment
OCCLUSION_MARGIN_MM = 2.0  # stop this short of the target so its own surface does not count


def box_occluder(W, side_outline):
    """Occluder for the solid shell: side outline extruded over 0..W in X."""
    def occluded(eye, targets):
        d = targets - eye
        dist = np.linalg.norm(d, axis=1, keepdims=True)
        t_max = 1.0 - OCCLUSION_MARGIN_MM / dist  # (N, 1)
        t = np.linspace(0.0, 1.0, OCCLUSION_SAMPLES)[None, :] * t_max  # (N, S)
        pts = eye + t[..., None] * d[:, None, :]  # (N, S, 3)
        flat = pts.reshape(-1, 3)
        inside = (flat[:, 0] > 0.5) & (flat[:, 0] < W - 0.5) & inside_polygon(flat[:, 1:], side_outline)
        return inside.reshape(pts.shape[:2]).any(axis=1)
    return occluded


def facets(polys, n=4):
    """Split polygons into small facets (no outlines) so occlusion can be decided piece by piece."""
    out = []
    for pts, color, nrm, _, emissive in polys:
        if len(pts) == 4:
            p00, p10, p11, p01 = pts
            for i in range(n):
                for j in range(n):
                    def at(u, v):
                        return (1 - u) * (1 - v) * p00 + u * (1 - v) * p10 + u * v * p11 + (1 - u) * v * p01
                    u0, u1, v0, v1 = i / n, (i + 1) / n, j / n, (j + 1) / n
                    out.append((np.array([at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)]), color, nrm, None, emissive))
            continue
        c = np.mean(pts, axis=0)
        tris = [np.array([c, pts[k], pts[(k + 1) % len(pts)]]) for k in range(len(pts))]
        for _ in range(2):  # midpoint subdivision
            tris = [sub for tr in tris for sub in (
                np.array([tr[0], (tr[0] + tr[1]) / 2, (tr[0] + tr[2]) / 2]),
                np.array([(tr[0] + tr[1]) / 2, tr[1], (tr[1] + tr[2]) / 2]),
                np.array([(tr[0] + tr[2]) / 2, (tr[1] + tr[2]) / 2, tr[2]]),
                np.array([(tr[0] + tr[1]) / 2, (tr[1] + tr[2]) / 2, (tr[0] + tr[2]) / 2]))]
        out += [(tr, color, nrm, None, emissive) for tr in tris]
    return out


def poly(pts, color, n, outline=None, emissive=False):
    return (np.array(pts, float), color, None if n is None else np.array(n, float), outline, emissive)


def circle_pts(center, ex, ey, r, n=40):
    return [center + r * (math.cos(2 * math.pi * i / n) * ex + math.sin(2 * math.pi * i / n) * ey)
            for i in range(n)]


def cylinder(scene, base, ex, ey, ez, r, h, side_col, top_col, n=40, layer=1, cull=None):
    """Upright cylinder in a local frame (ez = axis)."""
    bot = circle_pts(base, ex, ey, r, n)
    top = [q + h * ez for q in bot]
    polys = []
    for i in range(n):
        j = (i + 1) % n
        nn = (bot[i] + bot[j]) / 2 - base
        nn /= np.linalg.norm(nn)
        polys.append(poly([bot[i], bot[j], top[j], top[i]], side_col, nn))
    polys.append(poly(top, top_col, ez, outline=None))
    scene.add(polys, anchor=base + h * ez, layer=layer, cull=cull)


def sphere(scene, center, r, color, cam_dir_hint, rings=14, segs=28):
    polys = []
    for i in range(rings):
        t0, t1 = math.pi * i / rings, math.pi * (i + 1) / rings
        for j in range(segs):
            p0, p1 = 2 * math.pi * j / segs, 2 * math.pi * (j + 1) / segs
            def s(t, p):
                return np.array([math.sin(t) * math.cos(p), math.sin(t) * math.sin(p), math.cos(t)])
            q = [s(t0, p0), s(t0, p1), s(t1, p1), s(t1, p0)]
            nn = sum(q) / 4
            nn /= np.linalg.norm(nn)
            polys.append(poly([center + r * v for v in q], color, nn))
    # each facet its own group so they sort correctly
    for pl in polys:
        scene.add([pl], anchor=np.mean(pl[0], axis=0), layer=1)


def dome(scene, base, ex, ey, ez, r, sink, color, rings=10, segs=32):
    """Part of a sphere (radius r, center `sink` below the surface) that sticks out above it."""
    t_max = math.acos(sink / r)
    polys = []
    for i in range(rings):
        t0, t1 = t_max * i / rings, t_max * (i + 1) / rings
        for j in range(segs):
            p0, p1 = 2 * math.pi * j / segs, 2 * math.pi * (j + 1) / segs
            q = [math.sin(t) * (math.cos(ph) * ex + math.sin(ph) * ey) + math.cos(t) * ez
                 for t, ph in ((t0, p0), (t0, p1), (t1, p1), (t1, p0))]
            nn = sum(q) / 4
            nn /= np.linalg.norm(nn)
            polys.append(poly([base - sink * ez + r * v for v in q], color, nn))
    for pl in polys:
        scene.add([pl], anchor=np.mean(pl[0], axis=0), layer=2)


# ---------------------------------------------------------------- model
def build(p, brass=False):
    sc = Scene()
    W, t = p["W"], p["t"]
    ol = outline(p)
    pts, names = ol.panels, ol.names
    n_e = len(pts)
    hooded = p["hood"] > 0
    no_fingers = {"lip", "lip_under"} | ({"screen"} if hooded else set())

    def P3(x, yz):
        return np.array([x, yz[0], yz[1]])

    # per-edge frames
    edges = {}
    for i in range(n_e):
        a, b = np.array(pts[i]), np.array(pts[(i + 1) % n_e])
        d = b - a
        L = float(np.linalg.norm(d))
        u = d / L
        nrm = np.array([u[1], -u[0]])  # outward for CCW
        edges[names[i]] = (a, b, u, nrm, L)

    def nfingers(L):
        n = max(3, int(round(L / p["finger"])))
        return n if n % 2 else n + 1

    # side panels with finger decals
    for x, nx in ((0.0, -1.0), (W, 1.0)):
        side = [poly([P3(x, q) for q in ol.side], WOOD, (nx, 0, 0), outline=KERF)]
        for name, (a, b, u, nrm, L) in edges.items():
            if name == "bottom" or name in no_fingers:
                continue
            nf = nfingers(L)
            for k in range(1, nf, 2):  # odd segments: mating panel owns -> its end grain shows here
                s0, s1 = L * k / nf, L * (k + 1) / nf
                q0, q1 = a + u * s0, a + u * s1
                quad = [q0, q1, q1 - nrm * t, q0 - nrm * t]
                side.append(poly([P3(x + nx * 0.01, q) for q in quad], ENDGRAIN, (nx, 0, 0), outline=KERF))
        if p["handholds"]:
            side.append(poly([P3(x + nx * 0.05, q) for q in stadium(p["handhold_y"], p["handhold_z"],
                                                                   p["handhold_len"], p["handhold_h"])],
                             SLOT, (nx, 0, 0)))
        sc.add(side, anchor=np.array([x, 150, 150]))
        if p["side_buttons"]:
            small_button(sc, np.array([x, *flipper_yz(p)]), np.array([0, 1.0, 0]),
                         np.array([0, 0, 1.0]), np.array([nx, 0, 0]), cap=BTN_CAP, ring=BTN_RING, r=1.25)
        if p["start_pos"] == "side" and x == 0.0:
            for yy in (32, 66):
                small_button(sc, np.array([0.0, yy, 55.0]), np.array([0, 1.0, 0]),
                             np.array([0, 0, 1.0]), np.array([-1.0, 0, 0]))

    # perimeter panels
    for name, (a, b, u, nrm, L) in edges.items():
        n3 = np.array([0, nrm[0], nrm[1]])
        col = WOOD_TOP if name in ("panel", "top") else WOOD
        x0, x1 = (t, W - t) if hooded and name in ("screen", "lip_under") else (0.0, W)
        face = [poly([P3(x0, a), P3(x1, a), P3(x1, b), P3(x0, b)], col, n3, outline=KERF)]
        if name != "bottom" and name not in no_fingers:
            nf = nfingers(L)
            for k in range(0, nf, 2):  # even segments: side owns -> side end grain on this face
                s0, s1 = L * k / nf, L * (k + 1) / nf
                q0, q1 = a + u * s0, a + u * s1
                for x0, x1 in ((0, t), (W - t, W)):
                    face.append(poly([P3(x0, q0) + n3 * 0.01, P3(x1, q0) + n3 * 0.01,
                                      P3(x1, q1) + n3 * 0.01, P3(x0, q1) + n3 * 0.01],
                                     ENDGRAIN, n3, outline=KERF))
        # decal frame: v measured from the lower / front end of the panel
        frame = (b, -u, nrm, n3, L) if name in ("screen", "panel", "front") else (a, u, nrm, n3, L)
        # decals per panel
        if name == "screen":
            face += screen_decals(p, frame, brass)
        if name == "front" and p["show_front_details"]:
            face += front_decals(p, frame, brass)
            if p["start_pos"] == "front":
                for uu in (35, 70):
                    small_button(sc, panel_pt(p, frame, uu, 48), np.array([1.0, 0, 0]),
                                 np.array([0, -u[0], -u[1]]), n3)
        if name == "panel" and p.get("panel_art"):
            ext = panel_art.Extent(u0=t, u1=W - t, v0=0.0, v1=L)
            face += art_polys(p, frame, panel_art.artwork(p["panel_art"], art_controls(p), ext))
        if name == "panel" and brass:
            ex = np.array([1.0, 0, 0])
            ev = np.array([0, -u[0], -u[1]])
            o = P3(0, b) + n3 * 0.3
            face.append(poly([o + ex * t, o + ex * (W - t), o + ex * (W - t) + ev * 12, o + ex * t + ev * 12],
                             BRASS, n3, outline=(120, 95, 40)))
        mid = (a + b) / 2
        sc.add(face, anchor=P3(W / 2, mid))
        if name == "panel":
            controls(sc, p, frame)

    if hooded:
        cheeks(sc, p, ol)
    if p["bumpers"]:
        sc.occluders.append(box_occluder(W, ol.side))
        bumpers(sc, p, ol.side)
    if brass:  # little brass feet
        for x in (25, W - 25):
            for y in (25, p["depth"] - 25):
                cylinder(sc, np.array([x, y, -10.0]), np.array([1.0, 0, 0]), np.array([0, 1.0, 0]),
                         np.array([0, 0, 1.0]), 14, 10, BRASS, BRASS, layer=-1)
    return sc


def cheeks(sc, p, ol):
    """Inner faces and front edges of the side-panel cheeks that frame a hooded screen."""
    W, t = p["W"], p["t"]
    D2, C2 = np.array(ol.side[3]), np.array(ol.side[4])
    lip_low, D_t, C = (np.array(q) for q in ol.panels[4:7])
    region = [D2, C2, C, D_t, lip_low]
    edge_dir = (C2 - D2) / np.linalg.norm(C2 - D2)
    edge_n = np.array([0, edge_dir[1], -edge_dir[0]])
    for x_in, x_out, nx in ((t, 0.0, 1.0), (W - t, W, -1.0)):
        sc.add([poly([np.array([x_in, *q]) for q in region], WOOD, (nx, 0, 0), outline=KERF)],
               anchor=np.array([x_in, *np.mean(region, axis=0)]))
        sc.add([poly([np.array([x_out, *D2]), np.array([x_in, *D2]), np.array([x_in, *C2]),
                      np.array([x_out, *C2])], ENDGRAIN, edge_n, outline=KERF)],
               anchor=np.array([(x_in + x_out) / 2, *(D2 + C2) / 2]))


def stadium(cy, cz, length, height, n=12):
    """Rounded slot outline (y, z) centred on (cy, cz), long axis along Y."""
    r = height / 2
    pts = []
    for end, sgn in ((cy + length / 2 - r, 1), (cy - length / 2 + r, -1)):
        for i in range(n + 1):
            ang = -math.pi / 2 + math.pi * i / n
            pts.append((end + sgn * r * math.cos(ang), cz + sgn * r * math.sin(ang)))
    return pts


def bumper_solid(cap, corner, x_out, x_face, x_wrap, color):
    """Outer faces of one corner bumper.

    `cap`: (y, z) outline of the bumper over the side face, closed by a chord from its last point back to its
    first one (both lie on the panel edges). The bumper spans X from x_out (outside the side panel) to x_wrap
    (on the perimeter panels); between x_face and x_wrap only the part outside the box exists. Faces lying
    against the panels are left out, so nothing shows through the box.
    """
    q = [np.array(v, float) for v in cap]
    if sum(a[0] * b[1] - b[0] * a[1] for a, b in zip(q, q[1:] + q[:1])) < 0:
        q = q[::-1]
    sgn = -1.0 if x_out < x_face else 1.0
    P3x = lambda x, v: np.array([x, *v])  # noqa: E731
    polys = [poly([P3x(x_out, v) for v in q], color, (sgn, 0, 0), outline=BLACK)]
    first, last = np.array(cap[0], float), np.array(cap[-1], float)
    for a, b in zip(q, q[1:] + q[:1]):
        u = (b - a) / np.linalg.norm(b - a)
        is_chord = {tuple(a), tuple(b)} == {tuple(first), tuple(last)}
        x_end = x_face if is_chord else x_wrap
        polys.append(poly([P3x(x_out, a), P3x(x_end, a), P3x(x_end, b), P3x(x_out, b)],
                          color, (0, u[1], -u[0]), outline=BLACK))
    shell = [np.array(v, float) for v in cap] + [np.array(corner, float)]
    polys.append(poly([P3x(x_wrap, v) for v in shell], color, (-sgn, 0, 0), outline=BLACK))
    return polys


def bumpers(sc, p, side_pts):
    """Corner caps on every convex corner of both side panels, standing p["bumper_mm"] proud."""
    g, W = p["bumper_mm"], p["W"]
    n = len(side_pts)
    for i in range(n):
        corner = np.array(side_pts[i], float)
        d1 = corner - np.array(side_pts[i - 1], float)
        d2 = np.array(side_pts[(i + 1) % n], float) - corner
        d1, d2 = d1 / np.linalg.norm(d1), d2 / np.linalg.norm(d2)
        if d1[0] * d2[1] - d1[1] * d2[0] <= 0:
            continue  # concave corner: never touches a flat floor
        if p["front_docked"] and corner[0] < 1.0:
            continue  # the front is covered by the docked box
        n1, n2 = np.array([d1[1], -d1[0]]), np.array([d2[1], -d2[0]])
        a0, a1 = corner - d1 * BUMPER_ARM_MM, corner + d2 * BUMPER_ARM_MM
        t0, t1 = math.atan2(n1[1], n1[0]), math.atan2(n2[1], n2[0])
        t1 = t1 + 2 * math.pi if t1 < t0 else t1
        arc = [corner + g * np.array([math.cos(a), math.sin(a)])
               for a in np.linspace(t0, t1, BUMPER_ARC_STEPS + 1)]  # rounded outer corner
        cap = [a0, a0 + n1 * g, *arc, a1 + n2 * g, a1]
        for x_out, x_face, x_wrap in ((-g, 0.0, BUMPER_WRAP_MM), (W + g, W, W - BUMPER_WRAP_MM)):
            visible_from = [np.array([np.sign(x_out - x_face), 0.0, 0.0]), np.array([0.0, *n1]), np.array([0.0, *n2])]
            sc.add(facets(bumper_solid(cap, corner, x_out, x_face, x_wrap, TPU)),
                   anchor=np.array([x_out, *corner]), layer=1, cull=visible_from, occludable=True)


def panel_pt(p, frame, uu, vv, lift=0.0):
    """Point on a panel: uu along X from left, vv along the edge from its start."""
    a, u, nrm, n3, L = frame
    return np.array([uu, a[0] + u[0] * vv, a[1] + u[1] * vv]) + n3 * lift


def rect_on(p, frame, u0, v0, u1, v1, color, lift=0.05, outline=None, emissive=False):
    n3 = frame[3]
    return poly([panel_pt(p, frame, u0, v0, lift), panel_pt(p, frame, u1, v0, lift),
                 panel_pt(p, frame, u1, v1, lift), panel_pt(p, frame, u0, v1, lift)],
                color, n3, outline=outline, emissive=emissive)


def screen_decals(p, frame, brass):
    W = p["W"]
    L = frame[4]
    out = []
    cu, cv = W / 2, L / 2 + 5
    bw, bh = p["bezel_w"], p["bezel_h"]
    if brass:
        m = 7
        out.append(rect_on(p, frame, cu - bw / 2 - m, cv - bh / 2 - m, cu + bw / 2 + m, cv + bh / 2 + m,
                           BRASS, outline=(120, 95, 40)))
    out.append(rect_on(p, frame, cu - bw / 2, cv - bh / 2, cu + bw / 2, cv + bh / 2, BLACK, lift=0.1))
    sw, sh = p["scr_w"], p["scr_h"]
    u0, v0 = cu - sw / 2, cv - sh / 2

    def R(a, b, c, d, col):  # rect in screen-normalized coords (0..1, v up)
        out.append(rect_on(p, frame, u0 + a * sw, v0 + b * sh, u0 + c * sw, v0 + d * sh, col,
                           lift=0.15, emissive=True))
    # tiny retro game scene
    for i in range(8):
        R(0, i / 8, 1, (i + 1) / 8, (40 + 10 * i, 60 + 14 * i, 150 + 12 * i))
    R(0, 0, 1, 0.16, (60, 170, 70))
    R(0, 0, 1, 0.04, (120, 80, 40))
    for k, (x, h) in enumerate([(0.08, 0.10), (0.42, 0.16), (0.78, 0.12)]):
        R(x, 0.16, x + 0.09, 0.16 + h, (40, 140, 60))
    for x in (0.30, 0.36, 0.42):
        R(x, 0.55, x + 0.055, 0.63, (200, 120, 50))
    R(0.18, 0.16, 0.23, 0.28, (230, 60, 60))   # hero
    R(0.62, 0.16, 0.67, 0.22, (120, 60, 160))  # enemy
    R(0.80, 0.78, 0.88, 0.90, (250, 230, 120))  # sun
    R(0.04, 0.90, 0.30, 0.95, (250, 250, 250))  # score bar
    # speaker grilles either side of the screen, centered in the wood strip
    if p.get("speaker_pos", "screen") == "screen":
        side_space = (W - 2 * p["t"] - bw) / 2
        for sgn in (-1, 1):
            gu = cu + sgn * (bw / 2 + side_space / 2)
            out += grille(p, frame, gu, cv, p.get("grille_w", side_space - 8), p.get("grille_h", 96))
    return out


def grille(p, frame, gu, cv, zone_w, zone_h):
    """Honeycomb grille in a stadium-shaped zone (zone_w x zone_h, outer size of the cutout)."""
    out = []
    pitch, hr = 6.4, 2.6   # hex center pitch, hex circumradius
    hole_col = (40, 28, 20)
    if p["grille"] == "printed":  # flush black printed grille plate filling the cutout
        hole_col = (62, 62, 68)
        ru0, rv0 = zone_w / 2, zone_h / 2
        stad = []
        for k in range(13):
            a0 = math.pi * k / 12
            stad.append((gu + ru0 * math.cos(a0), cv + rv0 - ru0 + ru0 * math.sin(a0)))
        for k in range(13):
            a0 = math.pi + math.pi * k / 12
            stad.append((gu + ru0 * math.cos(a0), cv - rv0 + ru0 + ru0 * math.sin(a0)))
        out.append(poly([panel_pt(p, frame, uu, vv, 0.08) for uu, vv in stad], (22, 22, 25), frame[3]))
        zone_w, zone_h = zone_w - 3, zone_h - 3  # solid rim
    ru = zone_w / 2 - hr
    rv = zone_h / 2 - hr
    for row in range(-30, 31):
        for col in range(-12, 13):
            du = col * pitch * math.sqrt(3) / 2
            dv = row * pitch + (pitch / 2 if col % 2 else 0)
            if abs(du) > ru:
                continue
            if abs(dv) > rv - ru + math.sqrt(max(0.0, ru * ru - du * du)):
                continue
            hexa = [(gu + du + hr * math.cos(math.pi / 3 * k), cv + dv + hr * math.sin(math.pi / 3 * k))
                    for k in range(6)]
            out.append(poly([panel_pt(p, frame, uu, vv, 0.1) for uu, vv in hexa], hole_col, frame[3]))
    return out


def front_decals(p, frame, brass):
    W = p["W"]
    out = []
    if p.get("speaker_pos") == "front":
        for gu in (W * 0.25, W * 0.75):
            out += grille(p, frame, gu, 45, 62, 62)
    # USB port, right
    ux = W - 60 if p.get("speaker_pos") != "front" else W - 34
    out.append(rect_on(p, frame, ux, 40, ux + 16, 47, (30, 30, 30)))
    out.append(rect_on(p, frame, ux + 2, 42, ux + 14, 45, (160, 160, 170), lift=0.1))
    # engraved coin badge, center
    cu = W / 2
    col = (120, 80, 45)
    out.append(rect_on(p, frame, cu - 22, 25, cu + 22, 65, col, outline=KERF))
    out.append(rect_on(p, frame, cu - 18, 29, cu + 18, 61, (205, 170, 125), lift=0.1))
    out.append(rect_on(p, frame, cu - 2, 35, cu + 2, 55, col, lift=0.15))  # coin slot
    if brass:
        out[-3] = rect_on(p, frame, cu - 22, 25, cu + 22, 65, BRASS, outline=(120, 95, 40))
    return out


BUTTON_OFFSETS = [(0, 0), (36, 9), (72, 9), (-4, 38), (32, 47), (68, 47)]  # 6-button arc, mm


def stick_uv(p):
    if p["stick_at"] is not None:
        return p["stick_at"]
    return 72 + p.get("stick_shift", 0.0), 88.0


def button_uvs(p):
    if p["buttons_at"] is not None:
        return list(p["buttons_at"])
    bu, bv = 142 + p["btn_shift"], 70
    return [(bu + du, bv + dv) for du, dv in BUTTON_OFFSETS]


def art_controls(p):
    """Control centres for the panel artwork (layout with clicks in front of the ball)."""
    bu, bv = p["ball_u"], p["ball_v"]
    return panel_art.Controls(
        stick=stick_uv(p), ball=(bu, bv),
        clicks=[(bu - p["click_du"], p["click_v"]), (bu + p["click_du"], p["click_v"])],
        start_select=[(bu - p["ss_du"], p["ss_v"]), (bu + p["ss_du"], p["ss_v"])],
        buttons=button_uvs(p),
    )


def art_polys(p, frame, paths, color=ENGRAVE):
    """Engraved artwork paths -> decal polygons on a panel."""
    out = []
    n3 = frame[3]
    for path in paths:
        if path.widths is None:
            out.append(poly([panel_pt(p, frame, q[0], q[1], 0.07) for q in path.points], color, n3))
            continue
        pts, ws = path.points, path.widths
        if path.closed:
            pts, ws = np.vstack([pts, pts[:1]]), np.append(ws, ws[0])
        for i in range(len(pts) - 1):
            a, b = pts[i], pts[i + 1]
            d = b - a
            seg = float(np.linalg.norm(d))
            if seg < 1e-9:
                continue
            nn = np.array([-d[1], d[0]]) / seg
            wa, wb = ws[i] / 2, ws[i + 1] / 2
            e = d / seg * min(wa, wb) * 0.6  # overlap segments a little to hide joint gaps
            quad = [a - e + nn * wa, b + e + nn * wb, b + e - nn * wb, a - e - nn * wa]
            out.append(poly([panel_pt(p, frame, q[0], q[1], 0.07) for q in quad], color, n3))
    return out


def controls(sc, p, frame):
    a, u, nrm, n3, L = frame
    ex = np.array([1.0, 0, 0])
    ev = np.array([0, u[0], u[1]])
    ez = n3

    def at(uu, vv):
        return panel_pt(p, frame, uu, vv)

    def button(uu, vv, d_ring, d_cap, cap_col, ring_col=BTN_RING):
        b = at(uu, vv)
        cylinder(sc, b, ex, ev, ez, d_ring / 2, 3.0, ring_col, ring_col)
        cylinder(sc, b + 3 * ez, ex, ev, ez, d_cap / 2, 4.0, cap_col, cap_col)

    # joystick
    js = at(*stick_uv(p))
    cylinder(sc, js, ex, ev, ez, 20, 0.6, BLACK, BLACK)
    cylinder(sc, js, ex, ev, ez, 4, 32, (190, 190, 195), (190, 190, 195), n=16)
    sphere(sc, js + 32 * ez + 15 * ez, 17.5, (215, 30, 35), None)
    # 6 buttons, Japanese-style arc
    bu = 142 + p["btn_shift"]
    for uu, vv in button_uvs(p):
        button(uu, vv, 33, 24, BTN_CAP)
    if p["start_pos"] == "between":  # stacked between stick and buttons, back half
        for vv in p.get("between_v", (100, 142)):
            small_button(sc, at(p.get("between_u", 114), vv), ex, ev, ez)
    if p["start_pos"] == "behind":  # behind the button cluster, back edge
        for uu in (bu + 14, bu + 54):
            small_button(sc, at(uu, L - 18), ex, ev, ez)
    if p["trackball"]:  # 3" (76 mm) ball, ~25 mm proud, in a black top bezel ring
        bb = at(p["ball_u"], p["ball_v"])
        cylinder(sc, bb, ex, ev, ez, 46, 2.0, BLACK, (35, 35, 40))
        dome(sc, bb + 2.0 * ez, ex, ev, ez, 38.0, 13.0, (200, 40, 45))
    if p["start_pos"] == "behind_ball":  # side by side behind the trackball
        for du in (-22, 22):
            small_button(sc, at(p["ball_u"] + du, 150), ex, ev, ez)
    if p["start_pos"] == "click_row":  # select, L click, R click, start in a row behind the ball
        row_v = p["click_row_v"]
        for du in (-21, 21):  # 30 mm mouse-click buttons
            small_button(sc, at(p["ball_u"] + du, row_v), ex, ev, ez, cap=(45, 45, 50), ring=BLACK, r=1.25)
        for du in (-60, 60):
            small_button(sc, at(p["ball_u"] + du, row_v), ex, ev, ez)
    if p["start_pos"] == "clicks_front":  # L/R clicks in front of the ball, start/select wide behind
        for du in (-p["click_du"], p["click_du"]):
            small_button(sc, at(p["ball_u"] + du, p["click_v"]), ex, ev, ez, cap=(45, 45, 50), ring=BLACK, r=1.25)
        for du in (-p["ss_du"], p["ss_du"]):
            small_button(sc, at(p["ball_u"] + du, p["ss_v"]), ex, ev, ez)
    if p["start_pos"] == "ball_square":  # L/R clicks at the front corners, select/start at the back
        du, dv = p["sq_du"], p["sq_dv"]
        for sgn in (-1, 1):
            small_button(sc, at(p["ball_u"] + sgn * du, p["ball_v"] - dv), ex, ev, ez,
                         cap=(45, 45, 50), ring=BLACK, r=1.25)
            small_button(sc, at(p["ball_u"] + sgn * du, p["ball_v"] + dv), ex, ev, ez)
    if p["start_pos"] == "panel_corner":  # front-left corner of the panel
        for vv in (26, 58):
            small_button(sc, at(22, vv), ex, ev, ez)


def small_button(sc, base, ex, ey, ez, cap=START_CAP, ring=(40, 40, 40), r=1.0):
    """24 mm start/select button (r scales it, 1.25 ~ 30 mm)."""
    cylinder(sc, base, ex, ey, ez, 13.5 * r, 2.5, ring, ring, cull=[ez])
    cylinder(sc, base + 2.5 * ez, ex, ey, ez, 9.5 * r, 3.5, cap, cap, cull=[ez])


def side_view(p, path):
    """2D side profile with component placeholders, for fit checking."""
    import matplotlib
    matplotlib.use("Agg")
    import matplotlib.pyplot as plt
    from matplotlib.patches import Polygon, Rectangle
    pts, names = profile(p)
    fig, ax = plt.subplots(figsize=(9, 8))
    ax.add_patch(Polygon(pts, closed=True, fc=(0.87, 0.75, 0.59), ec="k", lw=1.5))
    # inner outline (offset by t) for reference
    t = p["t"]
    ax.add_patch(Rectangle((0, -12), p["depth"], 12, fc="0.85", ec="0.6", hatch="//"))
    ax.text(p["depth"] / 2, -9, "table", ha="center", fontsize=8)
    # mini PC placeholder (M75q, lying flat, 183 deep x 35 high)
    ax.add_patch(Rectangle((90, t), 183, 35, fc=(0.3, 0.3, 0.35), ec="k"))
    ax.text(181, t + 17, "mini PC 183x35", color="w", ha="center", va="center", fontsize=8)
    # power brick
    ax.add_patch(Rectangle((200, t + 40), 110 - 20, 30, fc=(0.45, 0.45, 0.5), ec="k"))
    ax.text(245, t + 55, "PSU brick", color="w", ha="center", va="center", fontsize=8)
    # buttons / stick below panel
    a = math.radians(p["panel_angle"])
    for vv, depth, lab in ((88, 60, "stick body"), (115, 50, "btn")):
        y0 = vv * math.cos(a)
        z0 = p["front_h"] + vv * math.sin(a) - t
        ax.plot([y0, y0], [z0, z0 - depth], color="b", lw=6, alpha=0.5)
        ax.text(y0 + 5, z0 - depth, lab, fontsize=7, color="b")
    # screen module behind face
    s = math.radians(p["screen_tilt"])
    C = pts[4]
    L = p["screen_face"]
    v0 = L / 2 + 5 - 80
    v1 = L / 2 + 5 + 80
    u = np.array([math.sin(s), math.cos(s)])
    nin = np.array([math.cos(s), -math.sin(s)])
    q0 = np.array(C) + u * v0 + nin * t
    q1 = np.array(C) + u * v1 + nin * t
    ax.add_patch(Polygon([q0, q1, q1 + nin * 12, q0 + nin * 12], fc="k"))
    ax.text(*(q1 + nin * 20), "10.1\" panel", fontsize=8)
    for i, q in enumerate(pts):
        ax.plot(*q, "ko", ms=3)
    W = p["W"]
    H = max(q[1] for q in pts)
    ax.set_title(f"Side profile  -  W {W:.0f} x D {p['depth']:.0f} x H {H:.0f} mm  "
                 f"(panel {p['panel_angle']:.0f} deg, screen tilt {p['screen_tilt']:.0f} deg)")
    ax.annotate("", xy=(0, H + 15), xytext=(p["depth"], H + 15), arrowprops=dict(arrowstyle="<->"))
    ax.text(p["depth"] / 2, H + 18, f"{p['depth']:.0f}", ha="center")
    ax.annotate("", xy=(p["depth"] + 15, 0), xytext=(p["depth"] + 15, H), arrowprops=dict(arrowstyle="<->"))
    ax.text(p["depth"] + 18, H / 2, f"{H:.0f}", va="center")
    ax.text(-5, p["front_h"] / 2, "player\n<--", ha="right", va="center")
    ax.set_aspect("equal")
    ax.set_xlim(-60, p["depth"] + 50)
    ax.set_ylim(-20, H + 35)
    ax.grid(alpha=0.3)
    fig.tight_layout()
    fig.savefig(path, dpi=110)


def main():
    out = Path(sys.argv[1] if len(sys.argv) > 1 else ".")
    out.mkdir(parents=True, exist_ok=True)
    pts, _ = profile(P)
    H = max(q[1] for q in pts)
    tgt = (P["W"] / 2, P["depth"] * 0.4, H * 0.45)
    views = {
        "front34": Cam((-420, -760, 560), tgt),
        "front": Cam((P["W"] / 2 + 60, -900, 480), tgt),
    }
    cam = Cam((-300, -700, 800), tgt)  # higher angle: shows the panel layout better

    def strip(variants, name):
        imgs = []
        cams = {"top": Cam((P["W"] / 2, P["depth"] * 0.1, 2600), (P["W"] / 2, P["depth"] * 0.3, 0), fov=16),
                "front": Cam((P["W"] / 2, -900, 420), tgt)}
        for label, over in variants:
            q = dict(P, **over)
            qh = max(v[1] for v in profile(q)[0])
            qt = (q["W"] / 2, q["depth"] * 0.4, qh * 0.45)
            c = Cam((q["W"] / 2 - 480, -700 - q["depth"] * 0.3, 800), qt, fov=36)
            if over.get("_cam") == "top":  # looking straight down the control panel normal
                pa = math.radians(q["panel_angle"])
                mid = np.array([q["W"] / 2, q["panel_depth"] / 2, q["front_h"] + q["panel_depth"] / 2 * math.tan(pa)])
                c = Cam(mid + 1400 * np.array([0, -math.sin(pa), math.cos(pa)]), mid, fov=21)
            if over.get("_cam") == "right":  # low front-right three-quarter view, shows bumpers and cheeks
                c = Cam((q["W"] + 520, -620, 330), (q["W"] / 2, q["depth"] * 0.45, qh * 0.4), fov=38)
            img = build(q).render(c)
            imgs.append((label, img))
        return imgs

    import subprocess
    rugged = dict(CLICKS_FRONT, depth=320.0, panel_art=panel_art.Style.NOUVEAU)
    rugged_on = dict(rugged, hood=20.0, bumpers=True, handholds=True)
    for name, variants in {
        "rugged": [("current", rugged),
                   ("hood + bumpers + handholds", rugged_on),
                   ("from the front right", dict(rugged_on, _cam="right"))],
        "art_tron": [("sci-fi / circuit", dict(CLICKS_FRONT, panel_art=panel_art.Style.TRON)),
                     ("from above", dict(CLICKS_FRONT, panel_art=panel_art.Style.TRON, _cam="top"))],
        "art_nouveau": [("art nouveau", dict(CLICKS_FRONT, panel_art=panel_art.Style.NOUVEAU)),
                        ("from above", dict(CLICKS_FRONT, panel_art=panel_art.Style.NOUVEAU, _cam="top"))],
    }.items():
        files = []
        labels = {}
        for k, (label, img) in enumerate(strip(variants, name)):
            f = out / f"cab_{name}_{k}.png"
            img.save(f)
            files.append(f)
            labels[f] = label
        if name in ("start", "width", "v2", "spk", "spk2", "wide", "clicks", "clicks2", "squareA", "squareB", "clicks60", "clicks80", "clicks100", "art_tron", "art_nouveau", "rugged"):
            args = []
            for f in files:
                t = f.with_suffix(".t.png")
                subprocess.run(["magick", f, "-fuzz", "2%", "-trim", "+repage", "-bordercolor", "#f5f3ee",
                                "-border", "30", "-gravity", "south", "-splice", "0x60", "-font", "DejaVu-Sans", "-pointsize", "40",
                                "-annotate", "+0+15", labels[f], t], check=True)
                args.append(t)
            subprocess.run(["magick", *args, "-background", "#f5f3ee", "-gravity", "south", "+append", "-resize", "2000x",
                            out / f"{name}_options.png"], check=True)
        else:
            args = []
            for f in files:
                t = f.with_suffix(".t.png")
                subprocess.run(["magick", f, "-crop", "900x620+380+40", "+repage", "-gravity", "south",
                                "-splice", "0x60", "-font", "DejaVu-Sans", "-pointsize", "40", "-annotate", "+0+15",
                                labels[f], t], check=True)
                args.append(t)
            subprocess.run(["magick", *args, "+append", "-resize", "2000x", out / f"{name}_options.png"], check=True)
    side_view(P, out / "cab_side_profile.png")


if __name__ == "__main__":
    main()
