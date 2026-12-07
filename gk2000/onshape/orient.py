"""Split Part Studio STEPs into one STEP per printed part, in print orientation, and verify against the _print STLs."""
import json
import sys
from dataclasses import asdict, dataclass
from pathlib import Path

import numpy as np
from OCP.BRepBuilderAPI import BRepBuilderAPI_Transform
from OCP.BRepTools import BRepTools
from OCP.gp import gp_Trsf
from build123d import Solid, export_step, import_step
from step_labels import step_label

STL_DIR = Path(__file__).resolve().parent.parent / "exports" / "build-b"
FIT_TOL_MM = 1e-3
TESS_TOLS_MM = (0.005, 0.004, 0.006, 0.003, 0.008)  # retried in order: BRepMesh sometimes leaves a small face untriangulated

# STL stem -> Onshape part name (STEP labels have spaces as underscores)
PARTS = {
    "P10_handhold_cup": "P10 Handhold cup L",
    "P4L_speaker_mount": "P4L Speaker mount",
    "P4R_speaker_mount": "P4R Speaker mount",
    "P13_screen_retainer_frame": "P13 Screen retainer frame",
    "P14_driver_board_mount": "P14 Driver board mount",
    "P3_front_io_plate": "P3 Front IO plate",
    "P5c_pc_clamp_bar": "P5c Mini PC clamp bar",
    "P5b_pc_cradle_back": "P5b Mini PC cradle back",
    "P5a_pc_cradle_front": "P5a Mini PC cradle front",
    "P15_docking_spacer": "P15 Docking spacer *",
    "P9_mitre_block": "P9 Mitre block *",
    "P6_cable_anchor": "P6 Cable anchor",
    "P7a_usbc_inlet_insert": "P7a USB-C inlet insert",
    "P7b_inlet_clamp": "P7b inlet clamp",
    "P1_encoder_tray": "P1 Encoder tray",
    "P2FL_corner_front": "P2 Corner piece front L",
    "P2FR_corner_front": "P2 Corner piece front R",
    "P2BL_corner_back": "P2 Corner piece back L",
    "P2BR_corner_back": "P2 Corner piece back R",
    "P8L_bolt_block": "P8 Bolt block L",
    "P8R_bolt_block": "P8 Bolt block R",
    "P8C_seam_block": "P8 Seam block centre",
}
@dataclass
class Mesh:
    tris: np.ndarray  # (n, 3, 3) mm

    @property
    def bbox(self) -> np.ndarray:
        v = self.tris.reshape(-1, 3)
        return np.array([v.min(0), v.max(0)])

    @property
    def volume(self) -> float:
        a, b, c = self.tris[:, 0], self.tris[:, 1], self.tris[:, 2]
        return float(np.einsum("ij,ij->i", a, np.cross(b, c)).sum() / 6)


def read_stl(path: Path) -> Mesh:
    d = path.read_bytes()
    n = int.from_bytes(d[80:84], "little")
    if len(d) != 84 + 50 * n:
        raise ValueError(f"{path} is not a binary STL")
    rec = np.frombuffer(d, dtype=np.dtype([("n", "<f4", 3), ("v", "<f4", (3, 3)), ("a", "<u2")]), count=n, offset=84)
    return Mesh(rec["v"].astype(np.float64))


def kabsch(p: np.ndarray, q: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Rotation r and translation t with q ~= p @ r.T + t (proper rotation)."""
    pc, qc = p.mean(0), q.mean(0)
    u, _, vt = np.linalg.svd((p - pc).T @ (q - qc))
    s = np.diag([1, 1, np.sign(np.linalg.det(vt.T @ u.T))])
    r = vt.T @ s @ u.T
    if np.allclose(r, np.round(r), atol=1e-4):  # float32 STLs: snap axis-aligned rotations exactly
        r = np.round(r)
    else:
        u2, _, vt2 = np.linalg.svd(r)
        r = u2 @ vt2
    return r, qc - pc @ r.T


def moved(solid: Solid, r: np.ndarray, t: np.ndarray) -> Solid:
    """Copy of `solid` under the rigid motion x -> r x + t."""
    trsf = gp_Trsf()
    trsf.SetValues(*r[0], t[0], *r[1], t[1], *r[2], t[2])
    return Solid(BRepBuilderAPI_Transform(solid.wrapped, trsf, True).Shape())


def mesh_of(shape) -> Mesh:
    for tol in TESS_TOLS_MM:
        BRepTools.Clean_s(shape.wrapped)
        try:
            verts, tris = shape.tessellate(tol)
            break
        except AttributeError:
            continue
    else:
        raise RuntimeError("tessellation failed at every tolerance")
    v = np.array([[p.X, p.Y, p.Z] for p in verts])
    return Mesh(v[np.array(tris)])


def solid_bbox(solid: Solid) -> np.ndarray:
    """[[min], [max]] from the tessellation, or from OCCT's optimal box when BRepMesh fails on a face."""
    try:
        return mesh_of(solid).bbox
    except RuntimeError:
        bb = solid.bounding_box(optimal=True)
        return np.array([[bb.min.X, bb.min.Y, bb.min.Z], [bb.max.X, bb.max.Y, bb.max.Z]])


def load_solids(step_dir: Path) -> dict[str, Solid]:
    solids = {}
    for f in sorted(step_dir.glob("*.step")):
        for ch in import_step(f).children:
            solids[step_label(ch).replace("_", " ")] = ch
    return solids


def pick(solids: dict[str, Solid], pattern: str, installed: Mesh) -> tuple[str, Solid]:
    """The solid named `pattern` ('*' = any suffix) whose bbox is nearest the installed STL's."""
    key = pattern.replace("_", " ")
    cands = {k: s for k, s in solids.items() if (k.startswith(key[:-1]) if key.endswith("*") else k == key)}
    if not cands:
        raise KeyError(pattern)

    def dist(s):
        bb = s.bounding_box()
        return np.abs(np.array([tuple(bb.min), tuple(bb.max)]) - installed.bbox).max()

    name = min(cands, key=lambda k: dist(cands[k]))
    return name, cands[name]


@dataclass
class Check:
    part: str
    source: str
    fit_rms_mm: float
    installed_bbox_dev_mm: float
    bbox_dev_mm: float
    print_size_mm: list
    step_mesh_vol_mm3: float
    stl_vol_mm3: float
    vol_dev_pct: float
    brep_vol_mm3: float
    ok: bool


def check(stem, source, fit_rms, installed_dev, out_path: Path, ref: Mesh) -> Check:
    back = import_step(out_path)
    try:
        m = mesh_of(back)
        bbox, volume = m.bbox, m.volume
    except RuntimeError:  # BRepMesh fails on a face: compare OCCT's exact box and volume instead
        bbox, volume = solid_bbox(back), back.volume
    bdev = float(np.abs(bbox - ref.bbox).max())
    vdev = 100 * (volume - ref.volume) / ref.volume
    size = (ref.bbox[1] - ref.bbox[0]).round(2).tolist()
    return Check(stem, source, fit_rms, installed_dev, round(bdev, 4), size, round(volume, 1), round(ref.volume, 1),
                 round(vdev, 3), round(back.volume, 1), bdev <= 0.05 and abs(vdev) <= 0.5)


def write(shape, label: str, path: Path) -> None:
    shape.label = label
    export_step(shape, str(path))


def main() -> None:
    step_dir, out_dir = Path(sys.argv[1]), Path(sys.argv[2])
    out_dir.mkdir(exist_ok=True)
    solids = load_solids(step_dir)
    checks = []
    for stem, pattern in PARTS.items():
        inst, prt = read_stl(STL_DIR / f"{stem}.stl"), read_stl(STL_DIR / f"{stem}_print.stl")
        if inst.tris.shape != prt.tris.shape:
            raise ValueError(f"{stem}: triangle counts differ")
        p, q = inst.tris.reshape(-1, 3), prt.tris.reshape(-1, 3)
        r, t = kabsch(p, q)
        rms = float(np.sqrt(((p @ r.T + t - q) ** 2).sum(1).mean()))
        if rms > FIT_TOL_MM:
            raise ValueError(f"{stem}: rigid fit rms {rms}")
        print(stem, file=sys.stderr, flush=True)
        name, solid = pick(solids, pattern, inst)
        inst_dev = float(np.abs(solid_bbox(solid) - inst.bbox).max())
        path = out_dir / f"{stem}.step"
        write(moved(solid, r, t), name, path)
        checks.append(check(stem, name, round(rms, 6), round(inst_dev, 4), path, prt))
    print(json.dumps([asdict(c) for c in checks], indent=1))


if __name__ == "__main__":
    main()
