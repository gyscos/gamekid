#!/usr/bin/env python3
"""Internal layout plan: side section + top plan with every component placed.

Same coordinates as concept_render.py: X width (left->right), Y depth (front=0),
Z up. All mm. Placeholder sizes; swap once parts are bought.
Usage: python3 layout_plan.py OUT.png
"""
import math
import sys

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Polygon, Rectangle

W, D, t = 360.0, 300.0, 6.0
FRONT_H, PANEL_D, PANEL_A = 90.0, 170.0, 10.0
FACE_L, TILT = 205.0, 20.0

a = math.radians(PANEL_A)
s = math.radians(TILT)
B = (0.0, FRONT_H)
C = (PANEL_D, FRONT_H + PANEL_D * math.tan(a))
Dp = (C[0] + FACE_L * math.sin(s), C[1] + FACE_L * math.cos(s))
H = Dp[1]
PROFILE = [(0, 0), (D, 0), (D, H), Dp, C, B]

# mounting categories -> colour
CAT = {
    "cp": ("#3b6fd8", "control-panel module (lifts out as one piece)"),
    "face": ("#2a9d8f", "screen sandwich (face board + carrier plate)"),
    "floor": ("#e07a2f", "printed holder bolted to floor / top panel"),
    "back": ("#8e5bc4", "rear panel (fixed lower strip / removable door)"),
    "front": ("#c0392b", "panel-mounted in front / side walls (plug into CP)"),
}

# name, cat, x0, x1, y0, y1, z0, z1   (axis-aligned boxes; tilted parts approximated)
def panel_z(y):  # underside of the control panel
    return FRONT_H + y * math.tan(a) - t / math.cos(a)

STICK_Y, STICK_X = 87.0, 95.0
COMPONENTS = [
    ("stick", "cp", STICK_X - 35, STICK_X + 35, STICK_Y - 30, STICK_Y + 30, panel_z(STICK_Y) - 62, panel_z(STICK_Y)),
    ("6 buttons", "cp", 185, 305, 52, 135, panel_z(52) - 45, panel_z(52)),
    ("start/select", "cp", 140, 165, 82, 146, panel_z(82) - 40, panel_z(82)),
    ("encoder", "cp", 312, 347, 18, 113, panel_z(18) - 18, panel_z(18)),
    ("front USB", "front", 270, 298, 6, 40, 38, 50),
    ("side btn L", "front", 6, 42, 80, 110, 47, 75),  # PinSim flipper spot: 95 mm from front, 46 below top
    ("side btn R", "front", 318, 354, 80, 110, 47, 75),
    ("mini PC (on edge)", "floor", 40, 219, 252, 287, 12, 195),
    ("PC PSU brick", "floor", 20, 128, 186, 232, 6, 35),
    ("12V screen PSU", "floor", 140, 230, 186, 232, 6, 36),
    ("HDMI driver bd", "floor", 230, 350, 145, 205, 12, 30),
    ("amp", "floor", 145, 180, 150, 172, 12, 22),
    ("power strip", "floor", 232, 350, 250, 290, 6, 46),
    ("IEC inlet+switch", "back", 300, 330, 294, 300, 14, 42),
    ("BT dongle", "floor", 160, 200, 270, 290, 285, 300),
]


def screen_sandwich(ax):
    """Side-section view of face board, screen, carrier plate, speakers."""
    u = (math.sin(s), math.cos(s))      # up the face
    n = (math.cos(s), -math.sin(s))     # into the cabinet
    def P(v, d):
        return (C[0] + u[0] * v + n[0] * d, C[1] + u[1] * v + n[1] * d)
    v0, v1 = FACE_L / 2 + 5 - 84, FACE_L / 2 + 5 + 84
    # LCD panel (4 mm) right behind the face board
    ax.add_patch(Polygon([P(v0, t), P(v1, t), P(v1, t + 4), P(v0, t + 4)], fc="k"))
    # carrier plate (6 mm) behind it, full width, tabs into the side panels
    ax.add_patch(Polygon([P(v0 - 12, t + 6), P(v1 + 12, t + 6), P(v1 + 12, t + 12), P(v0 - 12, t + 12)],
                         fc=CAT["face"][0], alpha=0.8))
    ax.text(*P(v0 - 10, t + 30), "carrier plate\n(clamps LCD +\nspeakers)", fontsize=7, color=CAT["face"][0])
    # speaker box behind the grille (beside the screen in X, drawn dashed here)
    ax.add_patch(Polygon([P(FACE_L / 2 + 5 - 35, t), P(FACE_L / 2 + 5 + 35, t),
                          P(FACE_L / 2 + 5 + 35, t + 17), P(FACE_L / 2 + 5 - 35, t + 17)],
                         fc="none", ec=CAT["face"][0], ls="--"))
    ax.text(*P(FACE_L / 2 + 5 + 40, t + 18), "speakers\n(beside LCD)", fontsize=7, color=CAT["face"][0])


def draw_side(ax):
    ax.add_patch(Polygon(PROFILE, closed=True, fc="#f3e6d3", ec="k", lw=1.5))
    # rear: fixed lower strip / removable door split
    ax.plot([D - 3, D - 3], [6, 60], color=CAT["back"][0], lw=5)
    ax.plot([D - 3, D - 3], [62, H - 6], color=CAT["back"][0], lw=5, alpha=0.4)
    ax.text(D + 4, 30, "fixed strip:\nIEC inlet\n+ intake vents", fontsize=7, va="center")
    ax.text(D + 4, 200, "removable\nrear door\n(exhaust vents\nup high)", fontsize=7, va="center")
    # control panel module outline (lifts out)
    ax.plot([B[0], C[0]], [B[1], C[1]], color=CAT["cp"][0], lw=4)
    screen_sandwich(ax)
    for name, cat, x0, x1, y0, y1, z0, z1 in COMPONENTS:
        if name.startswith("side btn R") or name == "IEC inlet+switch":
            continue
        ax.add_patch(Rectangle((y0, z0), y1 - y0, z1 - z0, fc=CAT[cat][0], alpha=0.55, ec="k", lw=0.6))
        if (y1 - y0) > 25 or name in ("mini PC (on edge)",):
            ax.text((y0 + y1) / 2, (z0 + z1) / 2, name, ha="center", va="center", fontsize=6.5,
                    rotation=90 if (z1 - z0) > 2 * (y1 - y0) else 0)
    # airflow
    ax.annotate("", xy=(D - 20, 230), xytext=(D - 20, 30),
                arrowprops=dict(arrowstyle="->", color="#d62828", lw=1.5, alpha=0.7))
    ax.text(D - 45, 215, "air", color="#d62828", fontsize=7)
    ax.set_title(f"Side section  (W {W:.0f} x D {D:.0f} x H {H:.0f} mm)")
    ax.set_xlabel("depth Y (front = 0)")
    ax.set_aspect("equal")
    ax.set_xlim(-15, D + 70)
    ax.set_ylim(-10, H + 15)
    ax.grid(alpha=0.25)


def draw_top(ax):
    ax.add_patch(Rectangle((0, 0), W, D, fc="#f3e6d3", ec="k", lw=1.5))
    ax.add_patch(Rectangle((t, t), W - 2 * t, D - 2 * t, fc="none", ec="0.6", ls=":"))
    # control panel extent
    ax.add_patch(Rectangle((t, t), W - 2 * t, C[0] * 1.0, fc=CAT["cp"][0], alpha=0.08, ec=CAT["cp"][0], ls="--"))
    ax.text(W / 2, 12, "control panel footprint", ha="center", fontsize=7, color=CAT["cp"][0])
    # floor bolt grid (20 mm) in the equipment zone
    for x in range(20, int(W) - 10, 20):
        for y in range(150, int(D) - 5, 20):
            ax.plot(x, y, ".", color="0.65", ms=2)
    ax.text(8, 296, "floor: M3 hole grid, 20 mm pitch, for holders", fontsize=6.5, va="top", color="0.4")
    # speakers + LCD (projected)
    yl0 = C[0] + 5
    ax.add_patch(Rectangle((W / 2 - 134, yl0), 268, 50, fc="k", alpha=0.15, ec="k", ls="--"))
    ax.text(W / 2, yl0 + 25, "LCD (tilted, above)", ha="center", fontsize=7)
    for xs in (t + 6, W - t - 36):
        ax.add_patch(Rectangle((xs, yl0), 30, 30, fc=CAT["face"][0], alpha=0.35, ec="k", ls="--"))
    ax.text(t + 21, yl0 + 38, "spk", ha="center", fontsize=6.5)
    ax.text(W - t - 21, yl0 + 38, "spk", ha="center", fontsize=6.5)
    for name, cat, x0, x1, y0, y1, z0, z1 in COMPONENTS:
        ax.add_patch(Rectangle((x0, y0), x1 - x0, y1 - y0, fc=CAT[cat][0], alpha=0.55, ec="k", lw=0.6))
        ax.text((x0 + x1) / 2, (y0 + y1) / 2, name, ha="center", va="center", fontsize=6.5,
                rotation=90 if (y1 - y0) > 1.8 * (x1 - x0) else 0)
    ax.set_title("Top plan (looking down, player at the bottom)")
    ax.set_xlabel("width X")
    ax.set_aspect("equal")
    ax.set_xlim(-10, W + 10)
    ax.set_ylim(-10, D + 10)
    ax.grid(alpha=0.25)


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else "layout_plan.png"
    fig, (a1, a2) = plt.subplots(1, 2, figsize=(16, 8), gridspec_kw=dict(width_ratios=[1, 1.05]))
    draw_side(a1)
    draw_top(a2)
    handles = [Rectangle((0, 0), 1, 1, fc=c, alpha=0.6) for c, _ in CAT.values()]
    fig.legend(handles, [lbl for _, lbl in CAT.values()], loc="lower center", ncol=3, fontsize=9)
    fig.tight_layout(rect=(0, 0.06, 1, 1))
    fig.savefig(out, dpi=110)


if __name__ == "__main__":
    main()
