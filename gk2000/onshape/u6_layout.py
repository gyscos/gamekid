#!/usr/bin/env python3
"""Assembly map of U6's inside face (GameKid 2000 build B): what sits on the floor, seen from above.

Each body's footprint is its silhouette projected on the floor (XY), from the studio STEPs of one export. Printed
parts and wood are solid, components hatched, things hanging above the floor (handhold cups) dashed. Labels give
the part and its install step (build-b-parts.md). The Wago pair is not modelled: its box is the suggested spot.

Usage: uv run --with build123d --with shapely --with matplotlib python u6_layout.py STEP_DIR OUT.png
"""
import argparse
from dataclasses import dataclass
from enum import Enum
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from build123d import import_step
from matplotlib.patches import PathPatch
from matplotlib.path import Path as MplPath
from shapely.geometry import MultiPolygon, Point, Polygon, box
from shapely.ops import unary_union
from step_labels import step_label

TESSELLATION_MM = 0.1

FLOOR_TOP_MM = 5.16
UNIT_W_MM = 482.6
UNIT_D_MM = 150.0
WAGO_BOX_MM = (355.0, 66.0, 385.0, 86.0)
LOCAL_STEPS = {"p7_inlet": Path(__file__).resolve().parent.parent / "exports" / "build-b" / "p7_inlet.step"}
"""Studios modelled locally rather than in Onshape: their STEP in the exports, not in STEP_DIR."""
"""Suggested spot for the 2 Wago 221-413 (side by side, ~2 x 13 x 18), left of the 12 V buck's output end."""


class Kind(Enum):
    PRINTED = "printed part"
    WOOD = "wood"
    COMPONENT = "component"
    ABOVE = "above the floor"
    SUGGESTED = "place by hand"


STYLE = {
    Kind.PRINTED: dict(facecolor="#f2a541", edgecolor="#8a5a12", linewidth=1.0),
    Kind.WOOD: dict(facecolor="#d9bf8c", edgecolor="#8a6d3b", linewidth=1.0),
    Kind.COMPONENT: dict(facecolor="#c9d3de", edgecolor="#4a5a6a", linewidth=1.0, hatch="///", alpha=0.85),
    Kind.ABOVE: dict(facecolor="none", edgecolor="#555555", linewidth=1.0, linestyle="--"),
    Kind.SUGGESTED: dict(facecolor="#e8f4e0", edgecolor="#3c8a2e", linewidth=1.2, linestyle="--"),
}


@dataclass
class Item:
    file: str
    label_prefix: str
    text: str
    kind: Kind
    label_xy: tuple[float, float] | None = None
    """Label position (mm) with a leader to the part; None puts it on the part."""
    rotation_deg: float = 0.0
    target_xy: tuple[float, float] | None = None
    """Where the leader points (mm); None points at the footprint's centroid."""


ITEMS = [
    Item("holders", "REF_Beelink", "Beelink PC (14)", Kind.COMPONENT, label_xy=(161, 95)),
    Item("holders", "P5a_", "P5a cradle front (6)", Kind.PRINTED),
    Item("holders", "P5b_", "P5b cradle back (6)", Kind.PRINTED),
    Item("holders", "P5c_", "P5c clamp bar (14)", Kind.ABOVE, label_xy=(161, 55)),
    Item("holders", "P6_", "P6 cable anchor (6)", Kind.PRINTED),
    Item("holders", "REF_12V_buck", "12 V buck (6)", Kind.COMPONENT),
    Item("p7_inlet", "P7_", "P7 USB-C inlet (6)", Kind.PRINTED, label_xy=(375, 112), target_xy=(444, 124)),
    Item("p7_inlet", "REF_PD_PD_trigger", "PD board, pin + glue (6)", Kind.COMPONENT, label_xy=(370, 125)),
    Item("holders", "P10_Handhold_cup_L", "P10 cup, above (10)", Kind.ABOVE, rotation_deg=90),
    Item("holders", "P10_Handhold_cup_R", "P10 cup, above (10)", Kind.ABOVE, rotation_deg=90),
    Item("shell", "W2_Cleat_back_bottom_1", "back cleat (8)", Kind.WOOD, label_xy=(60, 138.8)),
    Item("shell", "W2_Cleat_back_bottom_2", "back cleat (8)", Kind.WOOD, label_xy=(300, 138.8)),
    Item("shell", "W2_Cleat_back_bottom_3", "back cleat (8)", Kind.WOOD, label_xy=(462, 158)),
]


def footprint(shape) -> Polygon | MultiPolygon:
    """Silhouette of a body projected on XY, from its faces' triangles. BRepMesh fails on the odd small face of a
    whole body; meshing face by face loses only those faces, which the silhouette does not need."""
    triangles = []
    for face in shape.faces():
        try:
            vertices, tris = face.tessellate(TESSELLATION_MM)
        except AttributeError:
            continue
        triangles += [Polygon([(vertices[i].X, vertices[i].Y) for i in tri]) for tri in tris]
    if not triangles:
        raise RuntimeError("no face could be meshed")
    return unary_union([tri for tri in triangles if tri.area > 1e-6]).buffer(0.01).buffer(-0.01)


def draw(ax, geom, style: dict, zorder: int) -> None:
    for poly in getattr(geom, "geoms", [geom]):
        rings = [poly.exterior, *poly.interiors]
        verts, codes = [], []
        for ring in rings:
            pts = list(ring.coords)
            verts += pts
            codes += [MplPath.MOVETO] + [MplPath.LINETO] * (len(pts) - 2) + [MplPath.CLOSEPOLY]
        ax.add_patch(PathPatch(MplPath(verts, codes), zorder=zorder, **style))


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("step_dir", type=Path)
    ap.add_argument("out", type=Path)
    args = ap.parse_args()

    bodies = {}
    for name in {item.file for item in ITEMS} | {"shell"}:
        path = LOCAL_STEPS.get(name, args.step_dir / f"{name}.step")
        for ch in import_step(str(path)).children:
            bodies[(name, step_label(ch))] = ch

    def find(file: str, prefix: str):
        hits = [s for (f, label), s in bodies.items() if f == file and label.startswith(prefix)]
        if len(hits) != 1:
            raise RuntimeError(f"{file}: {len(hits)} bodies labelled {prefix}*")
        return hits[0]

    fig, ax = plt.subplots(figsize=(16, 6.2))
    floor = footprint(find("shell", "U6_Bottom"))
    draw(ax, floor, dict(facecolor="#f6ecd9", edgecolor="#6b5530", linewidth=1.4), zorder=1)
    for x, w in ((0, 5.16), (UNIT_W_MM - 5.16, 5.16)):
        draw(ax, box(x, 0, x + w, UNIT_D_MM), dict(facecolor="#b89a66", edgecolor="#6b5530", linewidth=0.8), zorder=2)

    zorders = {Kind.WOOD: 3, Kind.PRINTED: 4, Kind.COMPONENT: 5, Kind.ABOVE: 6, Kind.SUGGESTED: 6}
    for item in ITEMS:
        geom = footprint(find(item.file, item.label_prefix))
        draw(ax, geom, STYLE[item.kind], zorders[item.kind])
        label = dict(ha="center", va="center", fontsize=8.5, zorder=10, rotation=item.rotation_deg,
                     bbox=dict(boxstyle="round,pad=0.2", facecolor="white", edgecolor="none", alpha=0.8))
        centre = item.target_xy or (geom.centroid.x, geom.centroid.y)
        if item.label_xy is None:
            ax.text(*centre, item.text, **label)
        elif geom.contains(Point(item.label_xy)):
            ax.text(*item.label_xy, item.text, **label)
        else:
            ax.annotate(item.text, xy=centre, xytext=item.label_xy, arrowprops=dict(arrowstyle="->", color="#444"), **label)

    wago = box(*WAGO_BOX_MM)
    draw(ax, wago, STYLE[Kind.SUGGESTED], zorders[Kind.SUGGESTED])
    ax.text(wago.centroid.x, wago.centroid.y, "2 Wago\n(15)", ha="center", va="center", fontsize=8, zorder=10)

    ax.annotate("PinSim cable in through U3 (25 mm hole, x 241),\nover the plug, loop, P6 holds it", xy=(241.3, 2),
                xytext=(300, -24), fontsize=8, ha="left", arrowprops=dict(arrowstyle="->", color="#444"), zorder=10)
    ax.text(UNIT_W_MM / 2, UNIT_D_MM + 14, "BACK (U7, removable)", ha="center", fontsize=10, weight="bold")
    ax.text(UNIT_W_MM / 2, -14, "FRONT (U3, against the PinSim)", ha="center", fontsize=10, weight="bold")
    ax.text(-8, UNIT_D_MM / 2, "left (U1)", rotation=90, ha="center", va="center", fontsize=9)
    ax.text(UNIT_W_MM + 8, UNIT_D_MM / 2, "right (U2)", rotation=90, ha="center", va="center", fontsize=9)

    handles = [plt.Rectangle((0, 0), 1, 1, **STYLE[k]) for k in Kind]
    ax.legend(handles, [k.value for k in Kind], loc="upper center", bbox_to_anchor=(0.5, -0.1), ncol=5, fontsize=9, frameon=False)
    ax.set_title("U6 floor, inside face seen from above: what goes where (install step in brackets); "
                 "screws into the printed parts come up from below", fontsize=11)
    ax.set_xlim(-20, UNIT_W_MM + 20)
    ax.set_ylim(-34, UNIT_D_MM + 22)
    ax.set_aspect("equal")
    ax.axis("off")
    fig.tight_layout()
    fig.savefig(args.out, dpi=150)
    print("wrote", args.out)


if __name__ == "__main__":
    main()
