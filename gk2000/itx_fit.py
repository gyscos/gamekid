"""Side section + rear elevation of a mini-ITX + riser GPU layout in the wide cabinet."""
import math
import sys
from pathlib import Path

import matplotlib
matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import Polygon, Rectangle

sys.path.insert(0, str(Path(__file__).resolve().parent))
import concept_render as cr

p = dict(cr.P, **cr.CLICKS_FRONT, depth=320.0)
BACK_SHIFT_MM = p["depth"] - 300.0  # parts against the back wall were placed for a 300 mm deep box
pts, _ = cr.profile(p)
t = p["t"]
s = math.radians(p["screen_tilt"])
back_in = p["depth"] - t
W = p["W"]
SANDWICH_MM = 30.0  # face board + LCD + carrier, perpendicular to the face
C = pts[4]


def screen_back_y(z):
    nin = (math.cos(s), -math.sin(s))
    y0, z0 = C[0] + nin[0] * SANDWICH_MM, C[1] + nin[1] * SANDWICH_MM
    return y0 + (z - z0) * math.tan(s)


# name: (x0, x1, y0, y1, z0, z1, color)
PARTS = {
    "ITX board rotated 180 deg\n(I/O edge on the right)": (16, 186, 234, 288, 12, 182, (0.15, 0.45, 0.25)),
    "low-profile GPU 182x69\nupside down, fans -> rear grille": (236, 418, 240, 280, 78, 147, (0.25, 0.25, 0.3)),
    "riser socket\n(facing down)": (244, 300, 250, 270, 147, 167, (0.85, 0.55, 0.1)),
    "SFX PSU (under CP rear-left)": (12, 137, 128, 228, 6, 70, (0.55, 0.35, 0.2)),
    "amp / screen driver": (260, 440, 140, 225, 6, 40, (0.45, 0.45, 0.55)),
}
PARTS = {
    name: (x0, x1, y0 + BACK_SHIFT_MM, y1 + BACK_SHIFT_MM, z0, z1, col) if y0 >= 230 else (x0, x1, y0, y1, z0, z1, col)
    for name, (x0, x1, y0, y1, z0, z1, col) in PARTS.items()
}
FAN_MM = 92
FANS = [(75, 167, 205, 297), (315, 407, 205, 297)]
SEAM_Z = 200.0  # fixed lower back panel (board, GPU) below, removable door (fans) above  # exhaust on the rear door (x0, x1, z0, z1)

fig, (a1, a2) = plt.subplots(1, 2, figsize=(15, 7), gridspec_kw=dict(width_ratios=[1, 1.45]))
a1.add_patch(Polygon(pts, closed=True, fc=(0.93, 0.86, 0.74), ec="k", lw=1.5))
zs = [C[1] + 20, 345]
a1.add_patch(Polygon([(C[0], C[1]), (pts[3][0], pts[3][1]),
                      (screen_back_y(pts[3][1] - 8), pts[3][1] - 8), (screen_back_y(C[1] - 10), C[1] - 10)],
                     fc=(0.2, 0.2, 0.2), alpha=0.35, ec="none"))
a1.text(222, 200, f"screen sandwich\n({SANDWICH_MM:.0f} mm)", rotation=70, fontsize=8)
a = math.radians(p["panel_angle"])
for v, depth, lab in ((88, 60, "stick"), (112, 88, "trackball"), (100, 50, "btns")):
    y = v * math.cos(a)
    z = p["front_h"] + v * math.sin(a) - t
    a1.plot([y, y], [z, z - depth], lw=7, alpha=0.45, color="b")
    a1.text(y + 4, z - depth - 8, lab, fontsize=7, color="b")
for name, (x0, x1, y0, y1, z0, z1, col) in PARTS.items():
    a1.add_patch(Rectangle((y0, z0), y1 - y0, z1 - z0, fc=col, alpha=0.75, ec="k"))
for z in (50, 100, 150, 200, 250):
    a1.annotate("", xy=(screen_back_y(z), z), xytext=(back_in, z), arrowprops=dict(arrowstyle="<->", color="r", lw=0.8))
    a1.text(back_in + 4, z - 3, f"{back_in - screen_back_y(z):.0f}", color="r", fontsize=8)
a1.add_patch(Rectangle((back_in, 205), t, FAN_MM, fc="0.3"))
a1.plot([back_in - 4, p["depth"] + 4], [SEAM_Z, SEAM_Z], color="m", lw=2)
a1.text(back_in + 9, 300, "exhaust\nfans", fontsize=7)
a1.add_patch(Rectangle((back_in, 15), t, 115, fc="none", ec="g", hatch="///"))
a1.text(back_in + 9, 60, "intake\ngrille", fontsize=7, color="g")
a1.set_aspect("equal")
a1.set_xlim(-10, p["depth"] + 45)
a1.set_ylim(-10, 370)
a1.set_title("Side section (player on the left)\nred = free depth behind the screen, mm")
a1.grid(alpha=0.3)

a2.add_patch(Rectangle((0, 0), W, pts[2][1], fc=(0.93, 0.86, 0.74), ec="k"))
a2.add_patch(Rectangle((t, t), W - 2 * t, pts[2][1] - 2 * t, fc="w", ec="0.6"))
for name, (x0, x1, y0, y1, z0, z1, col) in PARTS.items():
    a2.add_patch(Rectangle((x0, z0), x1 - x0, z1 - z0, fc=col, alpha=0.75, ec="k"))
    a2.text((x0 + x1) / 2, (z0 + z1) / 2, name, ha="center", va="center",
            fontsize=7.5, color="w")
for x0, x1, z0, z1 in FANS:
    a2.add_patch(plt.Circle(((x0 + x1) / 2, (z0 + z1) / 2), FAN_MM / 2 - 2, fc="none", ec="0.3", lw=2))
    a2.text((x0 + x1) / 2, (z0 + z1) / 2, f"{FAN_MM} mm\nexhaust", ha="center", va="center", fontsize=7)
SLOT = (72, 161, 160, 168)  # approx. x16 slot of a standard ITX board rotated 180 deg (x0, x1, z0, z1)
a2.add_patch(Rectangle((SLOT[0], SLOT[2]), SLOT[1] - SLOT[0], SLOT[3] - SLOT[2], fc="orange", ec="k"))
a2.text(116, 150, "x16 slot", ha="center", fontsize=7, color="w")
a2.plot([161, 175, 232, 244], [164, 176, 176, 164], color="orange", lw=3)
a2.text(205, 182, "riser ~15 cm", ha="center", fontsize=7, color="darkorange")
a2.plot([236, 236], [78, 147], color="silver", lw=4)
a2.text(232, 112, "bracket", rotation=90, ha="right", va="center", fontsize=7)
a2.add_patch(plt.Circle((105, 80), 22, fc="none", ec="w", lw=1.5))
a2.text(105, 80, "CPU", ha="center", va="center", fontsize=7, color="w")
a2.annotate("I/O ports: ~50 mm gap\nfor plugs", xy=(188, 110), xytext=(150, 215), fontsize=7,
            arrowprops=dict(arrowstyle="->"))
a2.plot([t, W - t], [SEAM_Z, SEAM_Z], color="m", lw=2, ls="--")
a2.text(W - 12, SEAM_Z + 4, "back seam: door above, fixed panel (board + GPU screwed to it) below",
        ha="right", fontsize=7, color="m")
a2.set_aspect("equal")
a2.set_xlim(-10, W + 10)
a2.set_ylim(-10, 370)
a2.set_title(f"Seen from the front, looking at the back wall (inner width {W - 2 * t:.0f} mm)")
a2.grid(alpha=0.3)
fig.tight_layout()
fig.savefig(sys.argv[1], dpi=110)
