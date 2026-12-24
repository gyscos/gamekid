# GameKid

Two home arcade cabinets made of laser-cut plywood and 3D-printed parts, with a small PC inside for retro
emulation (SNES, PlayStation) and light Steam games.

| | GameKid 2000 | GameKid 3000 |
|---|---|---|
| Status | built (December 2026) | planned for Christmas 2027 |
| Form | screen + PC unit that bolts behind a [Mini PinSim Mini](https://www.thingiverse.com/thing:4396382) controller box | standalone cabinet with its own control panel |
| Screen | 10.1" 1024x600 | 15.6" |
| PC | Beelink Mini S12 Pro (Intel N100) | mini-ITX + desktop GPU (used RX 6600 planned) |
| Power | USB-C PD (20 V) | mains |
| CAD | Onshape (FeatureScript) + Python | SolidCraft |
| Folder | [`gk2000/`](gk2000) | [`gk3000/`](gk3000) |

![GameKid 2000 with a cartridge in its slot, bolted to its PinSim controller box](gk2000/renders/front.jpg)

<p>
<img src="gk2000/renders/player.jpg" width="32%" alt="Player view">
<img src="gk2000/renders/side.jpg" width="32%" alt="Side view, with the handhold">
<img src="gk2000/renders/inside.jpg" width="32%" alt="Inside, back panel removed">
</p>

*Blender renders of the console as built (December 2026, `gk2000/render/`). Inside: the mini PC in its cradle on the
floor, the screen and its driver board on their carrier plate, the NFC reader behind the cartridge slot, the speakers,
the audio isolator above a handhold cup, the USB-C power inlet, and the two USB cables that go to the
controller box (buttons and analog stick). The cable routes are approximate.*

## GameKid 2000

482.6 x 150 x 267.4 mm, 1/4 in maple plywood (5.1 mm measured): a glued finger-jointed shell with a removable
back, every component held by a printed ASA part bolted through a panel face.

- [`gk2000/build-b-parts.md`](gk2000/build-b-parts.md): every laser-cut, printed and bought part, and the assembly
  sequence (each part names the step that installs it).
- [`gk2000/build-b-bom.md`](gk2000/build-b-bom.md): shopping list.
- [`gk2000/onshape/build-b-spec.md`](gk2000/onshape/build-b-spec.md): design spec (frames, interfaces, print and
  hardware conventions). [`integration-notes.md`](gk2000/onshape/integration-notes.md) is the design log.
- [Onshape document](https://cad.onshape.com/documents/776e545ddacb1b3f77986fa4/w/3c7c7fff2a708ae866d283cf)
  (public); `gk2000/onshape/*.fs` is the FeatureScript source of each Part Studio, every dimension a feature parameter.
- `gk2000/onshape/*.py`: the pipeline from the Onshape STEP exports to the build files (build123d, trimesh):
  - `fetch_step.py`, `orient.py`, `label_parts.py`: STEP export, one file per printed part in print orientation,
    part numbers debossed on a hidden face;
  - `install_check.py`: checks that every part can be put in at its assembly step;
  - `print_check.py`: FDM printability report (overhangs, bridges, thin walls);
  - `laser_boards.py`, `w1_svg.py`, `pinsim_bottom_svg.py`, `pinsim_template.py`: laser files per board;
  - `u6_layout.py`: floor assembly map.
  - `p7_inlet.py`: the P7 USB-C inlet sleeve, modelled in build123d rather than Onshape (installed and print files,
    board envelopes).
- [`gk2000/exports/build-b/`](gk2000/exports/build-b): the build files.
  - `P*_print.stl`: printed parts in print orientation; `P*.stl`: the same parts in their installed position.
  - `*.laser.svg` and `boards/`: laser files (Glowforge Pro, 12 x 19 in boards, kerf compensated for 0.75 mm).
    Colours: red = inner cuts, green = outlines (cut last), blue = score, black fill = engrave.
  - `shell.step`, `docking.step`: STEP exports; `ref/`: placeholder bodies of the bought parts.
- `gk2000/art/`: back-panel logo and engraving mockups.
- `gk2000/render/`: the Blender renders in `gk2000/renders/` (`meshes.py`, then `scene.py`; `wiring.py` has the cables
  and small parts, and checks that no cable runs through a part).
- [`gk2000/software/`](gk2000/software): the Arch Linux + ES-DE kiosk software and configuration, with a script
  that deploys it to the GameKid.
- `gk2000/concept_render.py`, `layout_plan.py`, `itx_fit.py`, `panel_art.py`: early concept tools for both
  cabinets.

Scripts state their dependencies and usage at the top, e.g.
`uv run --with build123d --with trimesh --with scipy --with manifold3d python gk2000/onshape/install_check.py`.

## GameKid 3000

Design notes and decisions so far, including the lessons from building GameKid 2000:
[`gk3000/design-notes.md`](gk3000/design-notes.md).

## License

- Hardware (CAD, FeatureScript, STEP, STL, laser files, drawings, renders): [CERN-OHL-P-2.0](LICENSE-CERN-OHL-P).
- Software (Python, shell and C, configuration files): [MIT](LICENSE-MIT), except
  `gk2000/software/i915-infoframe-fastset/i915-infoframe-fastset.patch`, a change to the Linux kernel, which is
  under the kernel's GPL-2.0.
