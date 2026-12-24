"""Meshes for the Blender renders (scene.py), all in cabinet coordinates (mm): the screen unit from shell.step with
U5 replaced by the slotted panel and the top cleat in its two pieces, the PinSim box (pinsim_box.py) and its hardware from docking.step, P17 and the NFC
reader, the resin cartridge (P16a + P16b) seated in the slot and alone (model axes), and the laser marks (U1 / U2
triangles and frame line, U4 wordmark) as thin decals from onshape/laser_boards.py.

Writes OUT_DIR/*.stl and OUT_DIR/manifest.json. Run from this directory:
    uv run -q --python 3.12 --with build123d --with shapely --with fonttools --with pillow python meshes.py OUT_DIR
(the U4 wordmark also needs potrace).
"""
import argparse
import json
import re
import sys
from pathlib import Path

GK = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(GK / "cartridge"), str(GK / "onshape"), str(GK / "art")]

import numpy as np
from build123d import Box, Compound, Face, Pos, Vector, Wire, export_stl, extrude, import_step
from shapely import affinity
from shapely.geometry import MultiPolygon

import laser_boards as lb
import p16_resin
import pinsim_box
import slot_pocket as sp

EXPORTS = GK / "exports/build-b"
DECAL_MM = 0.05  # laser marks: this thick, this far off the face


class Writer:
    def __init__(self, out_dir: Path):
        self.out_dir = out_dir
        self.entries = []

    def save(self, name: str, shape, role: str) -> None:
        """role: part (material from its name), cart_seated, cart_model or mark."""
        path = self.out_dir / f"{re.sub(r'[^A-Za-z0-9]+', '_', name).strip('_')}.stl"
        export_stl(shape, path, tolerance=0.01, angular_tolerance=0.1)
        self.entries.append({"name": name, "file": path.name, "role": role})


def decal(geom, to3d, normal) -> Compound:
    """2D polygons (drawing frame) as flat solids standing just off a panel face along `normal`."""
    n = Vector(*normal)
    solids = []
    for p in (geom.geoms if isinstance(geom, MultiPolygon) else [geom]):
        if p.is_empty or p.area < 0.01:
            continue
        outer = Wire.make_polygon([to3d(x, y) for x, y in p.exterior.coords[:-1]])
        holes = [Wire.make_polygon([to3d(x, y) for x, y in r.coords[:-1]]) for r in p.interiors]
        solids.append(extrude(Face(outer, holes).translate(n * DECAL_MM), amount=DECAL_MM, dir=n))
    return Compound(solids)


def laser_marks(shell, w: Writer) -> None:
    for name, x_face, nx in (("U1", 0.0, -1.0), ("U2", lb.BOARD_W_MM, 1.0)):
        view = lb.PANELS[name]
        frame = lb.frame_of(view)
        panel = next(c for c in shell.children if c.label.startswith(name))
        marks = lb.side_marks(frame, lb.panel_outline(panel, view))
        to_yz = lambda g: affinity.scale(g, xfact=float(frame.right[1]), yfact=1, origin=(0, 0))
        score = to_yz(marks.score).exterior.buffer(lb.SCORE_WIDTH_MM / 2)
        for kind, geom in (("triangles", to_yz(marks.engrave)), ("frame line", score)):
            w.save(f"{name} {kind}", decal(geom, lambda y, z, x=x_face: (x, y, z), (nx, 0, 0)), "mark")
    view = lb.PANELS["U4"]
    frame = lb.frame_of(view)
    n = np.array(view.outward, float)
    depth = np.array(lb.screen_face_point(0, 0)) @ n
    to3d = lambda u, v: tuple(frame.right * u + frame.up * v + n * depth)
    w.save("U4 wordmark", decal(lb.u4_engraving(frame), to3d, tuple(n)), "mark")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path)
    args = ap.parse_args()
    args.out_dir.mkdir(parents=True, exist_ok=True)
    w = Writer(args.out_dir)

    shell = import_step(str(EXPORTS / "shell.step"))
    for ch in shell.children:
        if ch.label == "W2 Cleat back top":  # cut round the NFC reader
            x0, x1 = sp.TOP_CLEAT_GAP_X
            w.save(ch.label, ch - Pos((x0 + x1) / 2, 140, 256) * Box(x1 - x0, 40, 40), "part")
        elif not ch.label.startswith("U5"):
            w.save(ch.label, ch, "part")
    for ch in import_step(str(EXPORTS / "docking.step")).children:
        if not ch.label.startswith(("REF PinSim", "REF U3", "REF USB plug")):  # the panels come from pinsim_box
            w.save(f"docking {ch.label}", ch, "part")
    for name, part in pinsim_box.panels().items():
        w.save(name, part, "part")

    s = sp.slot()
    w.save("U5 holed", sp.holed_panel(s), "part")
    w.save("P17 slot pocket", sp.pocket(s), "part")
    w.save("reader", sp.reader_board(s), "part")
    for name, part in (("P16a resin shell", p16_resin.shell()), ("P16b resin cover", p16_resin.cover())):
        w.save(f"{name} seated", sp.in_cabinet(part, sp.TOP_Z - sp.INSERT_MM), "cart_seated")
        w.save(f"{name} model", part, "cart_model")

    laser_marks(shell, w)
    manifest = {"meshes": w.entries, "pinsim_top": pinsim_box.top_surface(),
                "cart_screws_xy": [list(c) for c in p16_resin.boss_centres()]}
    (args.out_dir / "manifest.json").write_text(json.dumps(manifest, indent=1))
    print(len(w.entries), "meshes in", args.out_dir)


if __name__ == "__main__":
    main()
