#!/usr/bin/env python3
"""P11 pot spacer ring for the PAM8403 amp's volume pot, GameKid 2000 build B.

Slides over the pot's M7 bushing, between the pot shoulder and P3's pot web. It holds the shoulder 0.8 off the web, so
the amp board's front edge and the pot-frame tab beside it (both ~0.5 proud of the shoulder) clear the web without a
relief slot in P3. Its outer edge must stay inside the metal lip (~2.5 past the thread, ~6 from the axis).

Prints flat (4 layers of 0.2), no supports.

Usage: uv run --with build123d python pot_spacer.py OUT_DIR [--od-mm 11.0] [--thickness-mm 0.8]
(writes P11_pot_spacer.stl and .step)
"""

from __future__ import annotations

import argparse
from pathlib import Path

from build123d import BuildPart, BuildSketch, Circle, Mode, export_step, export_stl, extrude

BORE_MM = 7.4
"""M7 bushing + 0.4 clearance."""
OD_MM = 11.0
THICKNESS_MM = 0.8
"""4 layers; P3's potWebT (1.4) + this = the shoulder depth behind P3's face (2.2)."""
STEM = "P11_pot_spacer"


def spacer(od_mm: float, thickness_mm: float):
    with BuildPart() as part:
        with BuildSketch():
            Circle(od_mm / 2)
            Circle(BORE_MM / 2, mode=Mode.SUBTRACT)
        extrude(amount=thickness_mm)
    return part.part


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("out_dir", type=Path)
    ap.add_argument("--od-mm", type=float, default=OD_MM)
    ap.add_argument("--thickness-mm", type=float, default=THICKNESS_MM)
    args = ap.parse_args()
    if args.od_mm <= BORE_MM:
        raise ValueError(f"outer diameter {args.od_mm} must exceed the bore {BORE_MM}")
    args.out_dir.mkdir(parents=True, exist_ok=True)
    ring = spacer(od_mm=args.od_mm, thickness_mm=args.thickness_mm)
    ring.label = "P11 Pot spacer"
    export_stl(ring, str(args.out_dir / f"{STEM}.stl"), tolerance=0.005, angular_tolerance=0.1)
    export_step(ring, str(args.out_dir / f"{STEM}.step"))
    print(f"{STEM}: OD {args.od_mm} x ID {BORE_MM} x {args.thickness_mm}, ring {(args.od_mm - BORE_MM) / 2:.2f} wide, "
          f"{ring.volume:.1f} mm3")


if __name__ == "__main__":
    main()
