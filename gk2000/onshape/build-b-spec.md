# Build B screen unit — Onshape design spec (shared by all design agents)

Source of truth for interfaces between parts. Parts list and context: `../build-b-parts.md`.
Concept geometry: `BUILD_B_UNIT` / `PINSIM` in `../concept_render.py`.

Onshape document (public, free account):
https://cad.onshape.com/documents/776e545ddacb1b3f77986fa4/w/3c7c7fff2a708ae866d283cf
- did `776e545ddacb1b3f77986fa4`, wid `3c7c7fff2a708ae866d283cf`.
- Existing tabs: "Part Studio 1" (to be renamed "Shell" by the shell agent), "Assembly 1" (reserved for the final
  assembly, do not touch).
- The API key **cannot delete elements**: create only the tabs you need, and name them right the first time.

## Frames and units

All mm. **World frame = unit frame**: X right (0 = left outer face of the unit, 482.6 = right outer face),
Y backwards (0 = unit front outer face), Z up (0 = underside of the bottom panel). Every part is modelled **in its
installed position** in this frame, so the final assembly needs no transforms; note the intended print orientation
separately.

- Sheet thickness **`t = 5.16`** (PureBond 1/4" maple ply, 0.203"; model pass 2026-11-30, was 6). It stays a
  parameter in every tab. Section and table numbers below that still show 6-based values (Y 132..144 cleats,
  Z 96.25 seam, 4.2 inserts...) predate the pass: the **"Model pass 2026-11-30"** section lists the current ones.

## Laser parameters and P3 pot spacer (2026-12-01)

- **Laser** (measured on this Glowforge Pro with the 0.203 in Home Depot maple ply, ~/dev/3d/laser-calibration):
  140 speed / Full / 2 passes, autofocus; the sheet is **5.1** thick, the effective kerf **0.75** (a slot drawn
  4.35 holds the board snugly), score lines ~0.4 wide. `laser_boards.py` and `w1_svg.py` default to kerf 0.75
  (U1-U7 and W1 compensated; S1 nominal), the coupon comb is drawn 4.15-4.55. The model keeps t = 5.16: its
  sockets leave 0.06 of play on the 5.1 board, about the extra looseness a box closing many joints at once wants, and
  no Onshape change is needed. The full-width panels (483.35 with kerf) still use the board's factory ends: the
  usual 2 mm camera-alignment margin is not there, so align the drawing to the board ends by eye.
- **P3 pot web**: the 0.8 board relief made a two-level roof that was hard to bridge. Now `potWebT` **1.4** and
  `potReliefDepth` **0**: one flat roof at print z 6.8 (span 18.6 along y) with the pot hole's stepped bridges
  above it. A printed **P11 spacer ring** (`pot_spacer.py`: 11.0 OD x 7.4 ID x 0.8, 4 layers) on the M7 bushing
  sits between the pot shoulder and the web, so the board edge and frame tab (~0.5 proud) clear the web by 0.3 and
  the ring's edge stays ~0.5 inside the metal lip (~6 from the axis). The shoulder sits at n 2.2 (was 2.0): 2.8 of
  thread past P3's face for the nut. `install_check.py`: 0 problems.

## Model pass 2026-11-30 (t = 5.16 and the printing rules)

Done in every tab, pushed, instances updated, and every feature regenerates OK with no warnings. All print files are
re-exported, labelled, and on the NAS. The laser boards are regenerated at 5.16 (default kerf 0.2: regenerate them
after the coupon). `install_check.py`: 0 problems.

- **Current numbers:**
  - U6 top Z 5.16; side inner faces X 5.16 / 477.44; U3 inner face Y 5.16.
  - U7 Y 144.84..150; back cleats Y 132.84..144.84; cleat top Z 17.16.
  - U3/U4 seam Z 96.535.
  - Screen stack along n: U4 0..5.16, P13 5.16..14.16, W1 14.16..19.32, P14 19.32..32.32. W1 bolts (M3 x 10) into
    the inserts of the carrier arms on P4: 4.84 engaged.
  - P4L / P4R n 0.2..14.16: ridge 0.2..5.16 in the U4 cutout, body 5.16..14.16 with the W1 carrier arms, grille
    12.16..14.16; speaker 14.16..31.16.
- **Joint screws** (washer seat / tip past the T-nut flange):
  - low 3/4": seat 5.16, tip 2.79 past the flange;
  - high 1": seat 13.16 on the P8 block, tip 1.14 past;
  - the driver reaches 139 mm to U7's outer face.
- **Inserts**: every pocket is Ø4.7 (Voron) x 6, with a 0.4 x 45 mouth chamfer (Voron style; 1 x 45 until 2026-12-01, too large).
  - Walls are >= 1.65: P13, P14 standoffs, P5 front, P6. P7a's rear insert was rebalanced: `tailLength` 0.9.
  - **P1 floor is 1.4** where the glue groove passes under two pockets (Voron 1.3 ok; 1.6 would need depth 5.8).
- **Holes**: every horizontal-in-print hole is a flat-topped teardrop, and screw entries have 0.5 x 45 lead-ins.
- **Edges**: print-vertical edges are rounded. P9 has its end edges rounded; P8 has its free section corners
  (A', K, B') rounded at r 1.
- **Holders**:
  - `railH` 4 -> 4.84, so the PC, clamp bar and lips keep their absolute Z.
  - P6 (2026-12-02) faces the PC's lower back USB port: X 250..268, Y 31, ring at Z 19.5, 2 M3 from below (U6 holes
    (254.5, 31) and (263.5, 31), holders `anchorBoltXs`), which also stop it turning.
  - P10 X 5.16..38.16 / 444.44..477.44.
  - The P5 clamp leg sits on the cleat at Y 133.34..144.34, Z 17.16.
- **P7a**:
  - its shoulder grew 0.5 with the 4.7 clamp insert, so the right cleat gap went 13.6 -> **14.1** (`inletCleatGapRight`,
    shell and P7a), and bottom cleat piece 3 gets 0.5 shorter;
  - `tailLength` 0.5 -> 0.9: keeps 1.6 around the rear U6 insert and the PCB stop face on a layer boundary.
- **P2**: ledge Z 5.16..12.66.
  - The relief ramp was reworked (`rampZ0`) so nothing rests on support.
  - Glue area: front 1094 mm², back 520 mm².
- **pinsim_drill_template.laser.svg**: only its "bottom panel top" score line moved, to 5.16; the holes are unchanged.
- **P3 v2 is built** (see "P3 v2" below):
  - final positions: knob/pot u 38, jack **68.5**, USB **90.5**, all at v 27.5;
  - opening **87 x 35** at (64, 27.5), with a half circle R 17.5 round the knob and r 6 corners;
  - flange 3 all round; `flangeT` 3.04 (plate 8.2 thick, a layer multiple);
  - **filament change at Z 7.6 (layer 39)** for the recessed scale and OFF;
  - pot pocket turned (`potBoardRun` RIGHT) and corrected for the board's real side;
  - its first web layer is bridged across the pocket's short side (18.6 span); the board relief that forced a 29.5
    span along the pocket is gone (2026-12-01, P11 spacer ring instead).
- **Part labels**: `label_parts.py` debosses the part ID (the file stem's first field) 0.4 mm into a hidden flat
  face of each print STEP. It uses the bed face, except where the bed face is small (under ~700 mm2) and another hidden face
  fits a label >= 4.5 (`INSTALLED_FACES`, 2026-12-01): P2B on the ledge top (6), P2F on the side-wall glue face (7),
  P6 on its back face (4.5), P7 on its rear face (6, from `p7_inlet.py`), P8L / P8R / P8C on the lower end of the U3 leg (4.5). **Unique IDs** (user, 2026-12-01): every distinct shape has its own: mirror pairs L / R
  (P8L / P8R, P4L / P4R; P10 is symmetric, so one model, printed twice and turned 180 deg for the right side), family members a letter (P5a cradle front, P5b cradle back, P5c clamp bar;
  P8C seam block), P2 front / back + side (P2FL, P2FR, P2BL, P2BR).
  **Renumbering (2026-12-01, nothing printed yet):** parts are numbered in assembly order (each at its first step,
  families together). Old -> new: P19 -> P1 encoder tray; P20 -> P2 corner pieces; P6 -> P3 front I/O plate (and its
  marking test); P3 -> P4 speaker mount; P8a/b/c -> P5a/b/c PC cradle front / back / clamp bar; P13a/b -> P6a/b
  C clip / tie anchor; P16 -> P7 cable anchor; P17 / P17b -> P8a / P8b USB-C inlet cradle / clamp; P21 -> P9 bolt
  and seam blocks; P15 -> P10 mitre blocks; P1 -> P11 handhold cup; P25 -> P12 pot spacer; P22 -> P13 knob (and its
  bore coupon); P4 -> P14 screen retainer frame; P5 -> P15 driver board mount; P11 -> P16 docking spacers. The
  Onshape part names, files, markings and these docs all use the new numbers; `integration-notes.md` and older
  chats use the old ones.
  **Renumbering 2026-12-02:** the cable clips P6a (C clip) / P6b (tie anchor) were dropped (short leads, nothing pulls;
  the Wagos are glued to U6, the 5 V buck sits on an adhesive tie mount, the screen lead on adhesive tie mounts on W1's back face and U3), and P7-P16
  moved down to P6-P15: P7 -> P6 cable anchor; P8a/b -> P7a/b USB-C inlet (one part, P7, since 2026-12-07); P9L/R/C -> P8L/R/C bolt / seam blocks;
  P10 -> P9 mitre blocks; P11 -> P10 handhold cup; P12 -> P11 pot spacer; P13 -> P12 knob; P14 -> P13 screen
  retainer frame; P15 -> P14 driver board mount; P16 -> P15 docking spacers.
- **Elephant's foot**: 0.4 chamfers only on bed-face mouths that something is pushed into: P3's three rear pockets
  (`chamferPocketMouths`) and P7a's board slot. Flat bearing and glue faces with a free outline need none.
- **P7a's two U6 insert lead-ins** were cut the wrong way round (a counterbore-like undercut). They are fixed: the
  mouth goes 6.6 -> 4.7 over the first 1 mm. Parts too small for a 3 mm label are left blank: P15.
- **P13 backlight lead** (from the user's photos, 2026-11-30): the panel's 2-wire lead leaves its **right edge** (seen
  from the front) at its back face, **30 mm above the bottom corner** (v 53.5), and goes straight back. It ends in a
  small 2-pin plug, about 6-7 mm across.
  - The old 10 mm corner notch is gone: P13's frame is a closed ring again, so the bottom-right stretch no longer
    hangs.
  - A 3 mm slot in the right wall's inner face runs from v 50.5 to 61.5 (`leadExitV`, `leadSlotDepth`); the cable
    lies in it.
  - W1 has a 9 mm hole at (360.05, 57) for the plug (`leadHoleV`, `leadHoleD`; also in `w1_svg.py`).
  - Feature checks: >= 3 mm of ply to the P13 bolt holes, >= 1.6 to the P13 inserts.
- **Driver board components face the back** (bench test, user, 2026-12-01). The picture works with the panel face up,
  the board beside it components up and the ribbon straight (screen-side face of the ribbon away from the board).
  In the unit the ribbon makes one U-turn behind the panel, which keeps that: the board stands behind W1 with its
  **solder side towards W1** and its components towards the back. (Until 2026-12-01 it faced W1, which would have
  presented the wrong ribbon face, i.e. mirrored pins.) The ribbon goes back through W1's slot, under the board's
  bottom edge and up into TTL OUT on the board's back face. Its contacts are marginal when handled: clean them
  with isopropyl alcohol, seat it fully, close the lock, and tape the ribbon to the board just before TTL OUT.
  - **Measured (user's photos, 2026-12-01)**:
    - LCD 4.5 thick; its ribbon root is **centred on the panel (u 241.3), ~28.5 wide** (it was assumed at u 232).
    - Driver board (PCB800099 style) **90.4 x 66.4** (was 105 x 68). Holes ~Ø3, **not a rectangle**. Seen from the
      component side, from its bottom-left corner: (2.9, 1.9), (79.7, 1.9), (88.6, 62.4), (3.5, 62.4); TTL OUT
      centred 35.6 from its left edge. Installed it is seen from the solder side, so the model uses the mirror
      (`BOARD_HOLES_MM` (10.7, 1.9), (87.5, 1.9), (86.9, 62.4), (1.8, 62.4); `TTL_OUT_U_MM` 54.8).
    - OSD keypad **76.1 x 16.3** (was 100 x 15), holes 4.7 from the edge away from its plug (11.5 from its plug
      side), 15.2 from each end, 45.8 apart (`keypadHoleU`, `keypadHoleV0`, `keypadHoleV1`). Buttons face the back.
    - Photo scale ±0.5 mm; check that M3 screws pass the board's ~3 mm holes (else M2.5 Torx self-tapping into
      the inserts' place).
  - **P14**: `boardU` 231.7, so TTL OUT is centred on the ribbon at u 241.3 (feature warning past 1 mm); `boardV0`
    30, so the board's bottom edge is just above W1's ribbon slot. Board u 186.5..276.9, v 30..96.4; keypad
    **right of the board, turned 180 deg**, u 286.9..303.2, v 30..106.1 (`keypadGap` 10 for its plug), its plug side
    facing the board's keypad socket (on the board's right edge, low). The board's left side is kept free for the
    backlight plug (see below). The windows stop short of every standoff. P14 is **122.7 x 82.1 x 14** in print.
  - **W1 ribbon slot** 45 wide (`slotW`, was 55): u 218.8..263.8, v 18..32, inside P14's lower window.
  - **Standoffs**: `standoffH` **11** (was 14.5): only the solder side faces W1 (`boardSolderH` 3 clears the rails by
    > 1); the minimum for an insert at each end of the W1-bolt standoffs (2 x 6 + 2 = 14 with the 3 base). `railW` 10.
  - **H-shaped base** (2026-12-01): a 10 wide crossbar (`crossbarW`) joins the rails at the board's mid-height,
    and the top bar is as wide as the rails. The lower window stays open at the bottom for the ribbon; the feature
    warns if the crossbar comes within 12 of the board's bottom edge (`RIBBON_ZONE_MM`). The keypad strip spans the
    whole right rail, so no rounded-corner cusp is left at the joint.
  - **W1 bolts in the standoffs**: the 4 W1 bolts go into a second insert at the W1 end of the 4 outermost
    standoffs (keypad pair, board's left pair); the board / keypad screws bear straight on them.
  - **W1's P14 bolt holes**: (298.5, 45.2), (298.5, 91.0), (197.2, 31.9), (188.3, 92.4); also in `w1_svg.py`
    (checked against the model's W1 holes).
  - **Ribbon**: the path is about 45 mm of its 50 (`ribbonLength`, 3 slack kept). The feature warns if a change
    makes it too short.
  - **Backlight lead (to check at assembly)**: the board's 2-pin backlight socket is at its bottom-left corner
    (seen from the front), on its back face, and the plug goes in **from the left** (as on the bench). That side is
    kept free (the keypad moved to the right, 2026-12-01: on the left the two plugs met in the 10 mm gap). The lead
    comes from W1's hole (360.05, 57), across the board's back and round its left edge into the socket: **~22-23 cm
    of the 22 cm lead**. The user will try it as is; if it doesn't reach, splice ~10 cm of thin 2-wire (solder +
    heat shrink) or use a 2-pin extension with the same connector.
  - HDMI and DC IN stay on the top edge, now facing the back (reachable from behind).
- **P9 / P8**: the corner sitting in the wood joint's inside corner has a 1 mm chamfer for glue squeeze-out
  (`GLUE_CORNER_CHAMFER_MM`).
- USB socket: snap-in, measured 2026-12-08 (see "Centres" below).
- Unit outer side profile (Y, Z), CCW: (0, 0) (150, 0) (150, 267.44) (61.56, 267.44) (0, 98.3).
  - Front face U3: Y 0..6, Z 0..98.3.
  - Screen face U4: outer surface from C = (Y 0, Z 98.3) to D = (61.56, 267.44), 180 long, tilted 20 deg back
    from vertical.
  - U3/U4 seam (butt joint, U4's square end on U3's top at Z 96.25): 3 printed **P8 blocks** in the inside corner
    (shell `seamBlock*` / `boltBlock*`), epoxied to U3 and U4; legs 12 up U4 (v 0..12, 3.25 below P13), 8 thick.
    Centre: X 216.3-266.3, 14 down U3 (Z 82.25..96.25). Bolt blocks: X 75-125 / 357.6-407.6 on the high joint bolts,
    down to Z 58.25 (3 below the 16 washer); the high screws (1", docking `highScrewLength`, washer seat on the block:
    `highBackingT` 8) clamp them to U3. Left block: no U4 leg for X < 108.5 (P3 flange at X <= 107.4, Z >= 99.9).
    Keep-out: Y 5.6..17.3 over those X ranges, Z 82..108 (centre) / 58..108 (bolt blocks).
  - Top U5: Z 261.44..267.44, Y 61.56..150.
  - Bottom U6: Z 0..6.
  - Back U7: removable, inset (see below).
- PinSim controller box (existing, not modelled except for reference): X 0..482.6, Y -157.2..-2.0 (2 mm gap to the
  unit). Its back panel is Y -8..-2, 98.3 tall at the back. Front 60 tall, top at 13.86 deg.

### Screen-face coordinates (u, v, n)

u = X; v = distance along the face from its lower edge C upwards; n = depth behind the outer surface (inwards).
World point: `P(u, v, n) = (X = u, Y = 0.34202 v + 0.93969 n, Z = 98.3 + 0.93969 v - 0.34202 n)`.

## Interfaces

### U4 screen face openings (u, v of the centre)

| Opening | Size | Centre |
|---|---|---|
| Screen window | 224 x 127 | (241.3, 95) |
| Speaker cutout L / R | **plain stadium 52.3 x 64.1** (long axis along v); the grilles are part of P4L / P4R (see below) | (67.4, 98.4) / (415.2, 98.4): the cone centre, 3.4 below the speaker's hole-pattern centre (v 101.8; speakers wires down) |
| Front I/O plate | 70 x 34 (rect) | **(67.4, 27)** (moved to the LEFT 2026-11-26: not above the PinSim's main buttons) |

**P3 v2 (decided and built 2026-11-30; replaces the 70 x 34 plate above). Final numbers: see "Model pass 2026-11-30".**

Outline (U4 opening; the P3 plug is 0.3 smaller per side):
- 85 x 35, u 20.5..105.5, v 10..45;
- left end: a half circle R 17.5 centred on the knob (38, 27.5);
- right end: r 6 corners.
- The right edge is limited by P13 (flange 3 → u 108.5 < 115.55). The flange stays 3 round the arc because P4 sits at
  v >= 56.5 (8.5 clear).

Centres (u, v), all at v 27.5:
- knob / pot (38, 27.5);
- jack (68.5, 27.5): its 11.4 pocket clears the amp pocket. Jack measured 2026-12-08 (calipers): M8 thread 4
  long, round slotted nut 9.9 OD x 2 (two notches ~1 wide x 0.65 deep, for a tool), body 10.5 x 9 (seen from the front, the 10.5
  along u) x 13 long, lugs + solder ~10 more. The 11.4 x 9.8 pocket keeps 0.45 / 0.4 per side (keys the body
  against turning); `jackWebT` 2.0 -> **1.6** so the nut gets 2.4 of thread (0.4 spare); `JACK_NUT_CLEAR_MM` 5.6
  -> 6.0 (round nut; the headphone icon still clears it). install_check's jack box follows these sizes;
- USB (90.5, 27.5), snap-in USB 3.0 extension, measured 2026-12-08 (calipers + photos): frame 28 x ~18.8, ~3
  thick; body ~19.5 x 11.5, ~22.5 behind the frame, then a ~8 strain relief (Ø ~8.8) and a Ø ~3.7 cable; spring
  clips on the 11.5-tall sides, 25.5 across when squeezed, ~28 relaxed, their tips 1.2 behind the frame; teeth on
  the top and bottom faces right behind the frame (12.7 over them, 3 long, the first 2.5 straight). Cutout
  `snapCutW` **26** x `snapCutH` **12.2** (the teeth bite 0.25 per side), web `snapWebT` **1.4** (0.2 preload on
  the clips), `snapClipRoomU` **1.5** (1.8 to the jack pocket, >= `MIN_WALL_MM` 1.6), `bezelW` 28 / `bezelH` 18
  (only used by the bezel recess, off). Room behind (install meshes, tilt 20): body and strain relief clear
  everything; past the strain relief the cable has >= 84 mm free in every direction (U1 left, U3 down, P14
  right, U7 straight back). The cable turns 90 deg ~45 behind the frame front (user), i.e. ~42 behind P3's face
  (unit X 90.5, Y 48.9, Z 109.8): that straight run is clear, and from there it is free >= 84 in every direction
  (right towards the PC: nothing within 150; down: U6 at 108; left: U1 at 84).

Amp board, front view, edge-on:
- the PCB runs **right** from the pot, PCB **below** the shaft: the user's off / max photos turned 180 deg;
- pocket 29.5 (u) x 18.6 (v), centred 8.25 right of and 0.8 below the axis;
- no relief groove (2026-12-01): web 1.4 + the P11 spacer ring (0.8), so the pot shoulder sits 2.2 behind P3's face;
- envelope behind U4: u ~31.5..61, v ~17.4..36, n ~1.7..21.7, over the left P10 cup. The box estimate clears the cup
  by ~1 in Z: confirm with `install_check.py`.
- **The v1 pocket is mirrored** (PCB on +u when running down; the photos show it on -u). Don't print v1.

Volume scale, recessed 0.6 into the face (filament change 3 layers below the top: body in the marking colour, face
colour last):
- ring segment, inner r 10.6, width 1.0 → 3.6 linear, **half-round ends**;
- it runs from 22.5 deg past off, clockwise, to max;
- the pot travels 315 deg (user: about 7/8 turn), clockwise = louder;
- off at 60 deg (~1 o'clock), max at 105 deg (~11:30): a 45 deg gap at the top, just right of 12;
- **"OFF"**: 4 mm cap height, M+ Rounded 1c ExtraBold, centred at r 15 / 55 deg;
- **headphone icon** above the jack (2026-12-01): headband arc + two ear cups, stroke 1.0, 9.3 x 7.7, top level with
  OFF's top (centre 10.4 above the jack axis, 2 clear of the nut), same 0.6 recess and colour change (`p3_marks_fs.py`);
- geometry as in `p3_marking_test.py` (ring_outline);
- fitting: pot at its off click, then press P12 on pointing at OFF (round bore: any angle on the first press).
- Onshape has no M+ Rounded font, so the text goes into FeatureScript as outline polygons generated from the TTF.

The knob scale and outline need no change to the amp's electrical side.

### Speaker mounts P4L / P4R with built-in grilles (2026-12-01; replaces the U4 perforation)

Why: the U4 perforation (4 mm holes in 5.1 mm wood, ~40% open) sat 9 mm in front of the cone, behind P4's sound
cutout. That closed pocket plus the thick perforation resonated around 4 kHz and rolled off above it. Now the grille
is P4's first printed layers, right on the speaker's front face, and the space in front of it is an open funnel.

Speaker (photo, 2026-12-01; scale from the 24 x 64 holes): cone recess **26.5 x 38.3**, centred **3.4 above** the
hole-pattern centre, towards the wire end. Both speakers sit **wires down** (2026-12-02; was wires up), so P4R is P4L
mirrored: the box's long side is at the top, its leads come out at the bottom next to the amp, and the box sits
6.8 higher than wires up (~31 above the amp / P3's back instead of ~24); P4's outline is cone-centred and unchanged. That keeps the cutouts
8.5 above P3.

Each P4 (feature `speakers`, face-local, t = 5.16, back face n 14.16):
- **Grille**: n 12.16..14.16 (`grilleThickness` 2, the first 10 layers, printed on the bed), over the cone recess.
  - Up/down triangle tiling like the U7 vents (`triangleSide` **6.5**, `triangleWeb` **0.85**, at least 2 perimeters):
    rows along u, with a lattice line through the cone centre, so the pattern is mirror-symmetric up/down and left/right.
  - All triangles are the same size (user, 2026-12-01: `triangleFade` 0); a triangle is kept only if it lies inside
    the recess less `grilleMargin` 0.6.
  - 38 triangles of 10.95 mm2 (416 mm2), **48%** of the recess open (side 6.5 fills the oval best; 5 gave 37%).
  - Estimated response (lumped model, `grille_response.py`): within 1 dB of the bare
    speaker up to ~7 kHz, a resonance near 10 kHz, falling above ~14 kHz. The old design peaked near 3 kHz and was
    ~13 dB down at 8 kHz and ~18 dB at 10 kHz.
- **Funnel**: from the grille rim (26.5 x 38.3) a straight taper (~47 deg) up to the ridge top.
  - Filleted R 1.5 at the grille (`funnelFootR`) and R 2 at the lip (`funnelLipR`); opening 48.7 x 60.5.
- **Ridge**: n 0.2..5.16, 51.7 x 63.5 (`ridgeWidth` 51.7, `flushGap` 0.2 under the U4 face).
  - 1.5 flat on top (`ridgeTopFlat`), 0.4 lead-in chamfer on the outer edge (`ridgeLeadIn`).
  - It fits the U4 cutout (**0.3 clearance per side, as P3**), which locates P4 in u / v (the old pins and alignment holes are
    gone). Its rotation is set by W1 while gluing (see the carrier arms).
  - 4 **crush ribs** (like P3's: 1.6 half-round, `ribHeight` 0.5 proud, so 0.2 crush against the 0.3 clearance):
    middle of each side and each end. They centre the ridge for an even reveal and hold P4 while the epoxy sets.
    They start 0.5 under the ridge top (hidden), grow from flush to full height over a 1.5 cone lead-in (~18 deg,
    `RIB_TAPER_MM`, same on P3) so they ease into the cutout, and run down to the moat floor. Model overlap with U4: ~2.7 mm3 per P4,
    by design.
- **Glue lip**: constant **10** around the ridge (`lipWidth`; outline 71.7 x 83.5), on the bonding face n 5.16.
  - Next to the ridge, a 1 x 0.5 catch moat keeps epoxy out of the visible joint.
  - About 29 radial open-ended grooves, 2 x 0.5, every ~7 along the lip, run from the moat out to the edge.
  - Glue goes on the lip only.
- **Speaker inserts**: 4 x Ø4.7 x 6 on 24 x 64 around v 101.8 (`centreV`; `coneOffsetV` -3.4), opening on the back face.
  - Walls: >= 6 to the funnel, 1.8 to the lip edge (the lower pair sets the 10 lip).
- **W1 carrier arms**: see below.
- **Gasket**: ~1 mm closed-cell foam ring round the cone recess, between P4's back and the speaker. It seals, so the
  sound leaves through the grille, gives the grille a little room to flex when pressed, and stops plastic buzz. The
  cone sits only very slightly back from the speaker face.
- 81.0 x 83.5 x 14.0 in print, 40.2 cm3 each; back face (grille) down, no supports.

### Screen stack (along n)

| Layer | n range | Notes |
|---|---|---|
| U4 face board | 0..6 | |
| Foam tape | 6..7 | around the window |
| LCD panel | 7..11.5 | 235 x 143 x 4.5 (measured), centred at (u 241.3, v 95); active area 222.7 x 125.3, assumed centred. Ribbon leaves the **bottom long edge** (v 23.5) **centred on the panel (u 241.3), ~28.5 wide** (measured 2026-12-01; modelled 30); 2-wire backlight lead leaves the right edge 30 above the bottom corner |
| P13 retainer frame | 6..15 | u 115.55..367.05, v 15.25..171.75; surrounds the panel edges, bears on the face board back; its back wall presses the panel |
| W1 carrier plate | 14.16..19.32 | **narrow, laser-cut** 5.16 mm plywood, u 100.5..382.1 (281.6), v 15..172 (157), ends flush with the carrier arms' outer faces; cut on its own from a plainer sheet (hidden); bolted from the back into the P4 arms' inserts with 4 x **M3 x 10 button head** (3.4 holes, `cleatScrewHoleD`) at u 106.5 / 376.1, v 70.4 / 126.4 |
| W1 carrier arms (on P4L / P4R) | 5.16..14.16 | part of each speaker mount: 2 arms 12 wide x 9 (n), round Ø12 pads at u 106.5 / 376.1, v 70.4 / 126.4, an M3 insert each; see below |

W1 carrier arms on P4L / P4R (2026-11-30; re-routed 2026-12-01 with the grille redesign):
- Each mount has 2 pads (Ø12, an M3 insert each) at u 106.5 (left; 376.1 right), **v 98.4 ± 28 = 70.4 / 126.4**
  (symmetric about the cone centre). Each pad joins the body by the shortest route: a 12 wide bar aimed at the centre
  of the nearer end of the lip outline, about 9 long outside the lip, at ~29 deg. The roots are filleted R 3
  (`armRootR`).
- Arms are 9 thick, flush with P4's back (`plateThickness` **9** = the screen stack's `frameT`), and W1 rests on them.
- Speakers feature params: `carrierArmU` 106.5, `carrierArmWidth` 12, `carrierBoltDv` **28** (about the cone centre),
  `unitWidth` 482.6. Screen stack to match: `carrierCleatU` 106.5, `carrierCleatWidth` 12, `carrierCleatV0/V1`
  **64.4 / 132.4** (the pads' extent), `carrierScrewV0/V1` **70.4 / 126.4**.
- The bolt spread (56) is a trade-off: closer bolts shorten the arms but clamp the 157 tall W1 less evenly.
- Location: the stadium ridge alone lets P4 turn ±1.5 deg (±2.4 if the cutout comes out 0.1 large). Its end arcs
  are only 5.9 off centre, which moves the pads 1.0-1.7 in v, more than W1's ±0.2 hole slop. So **W1 is the gluing
  jig** (user, 2026-12-01; parts list step 5): bare W1 bolted to both P4s sets the pads to its holes, and the two
  ridges, 348 apart, hold the whole frame (~0.05 deg). One P4 per epoxy mix: P4L first with P4R dry as the second
  locator, then P4R. The arms' bonding faces are glued with the lip.
- Inserts Ø4.7 x 6 with a 0.4 mm lead-in. W1 bolts on with 4 x **M3 x 10 button head** (3.4 holes): 4.84 engaged,
  tip 1.16 above the pocket bottom (checked by the screen stack feature). W1 bears on ~188 mm² per side.
- The speaker sits at n 14.16..31.16.
- Gaps: pad to P13 3.05 (`MIN_CLEAT_GAP_MM` 1.5); the pads (v 64.4..132.4) stay well clear of P9 (v 163.8).
- W1 cutouts: only the ribbon slot (u 218.8..263.8, v 18..32, r 5) and a corner notch at the lower left, u < 112.6,
  v < 50 (r 5 inner corner): W1's left edge (u 100.5) is inside the I/O keep-out where the amp board hangs on the
  volume pot. Holes, all 3.4: 4 carrier bolts, 4 P13 bolts, 4 P14 bolts (countersunk 6.5 on the front face by hand,
  scored on the laser file); plus the 9 mm backlight lead hole.
- Laser file (generator `w1_svg.py`): `exports/build-b/w1_carrier_plate.laser.svg`, 281.6 x 157, drawn as seen from the
  **front face** (towards the screen): cut it front face up so the scored countersink guides land on that face.
- Tolerance chain for the screen: P4 ridges in the U4 cutouts (crush ribs, 0.3 gap per side), arms glued to W1's
  holes -> arm insert -> W1 (M3 in 3.4: ±0.2) -> P13 (±0.2). The
  window is 224 x 127 over a 222.7 x 125.3 active area (0.65 / 0.85 margin per side), so if a sliver of inactive
  border shows, open W1's 4 P13 holes to 4 mm by hand and centre P13 before tightening.

### U3 front face (hidden by the PinSim)

Front-view coordinates (X, Z):
- 4 plain **6.8 holes** for the PinSim joint bolts (#8-32, see "PinSim joint" below) at (100, 69.25) (382.6, 69.25)
  (26.3, 25) (456.3, 25): shell parameters `jointBoltHighX/Z`, `jointBoltLowX/Z` (X from the outer side faces,
  mirrored), same names and defaults as the docking feature; the U3 hole is `jointBoltU3Hole` (6.8, takes the T-nut
  barrel tip; the P8 bolt blocks keep `jointBoltClearance` 4.6). No slots, no countersinks;
- PinSim cable opening: **25 dia circle** centred at (241.3, 20.6) (shell / docking `usbDiameter`, `usbX`, `usbZ`), on
  the PinSim's cable hole (centre of its back panel, Z 20.6, ~21 dia double-D): 2 mm all round. The cable is fixed
  and long (~1.5 m), with a USB-A plug, and goes through the U3 opening, over the plug in the PC's lower back USB port, round a ~15 mm radius loop to the right of the plug (X ~241-280, Y ~31-65), then straight back through P6 into that port (no cable garage); its
  slack stays in the PinSim. Clearances: circle Z 8.1..33.1, X 228.8..253.8. The opening sits in front of the
  port's plug (it ends at X ~248), so the cable cannot go straight in: it loops and passes over the lower-port plug (Z 15.5..23.5)
  on its way to the opening. P6 holds the last straight run, so a pull stops at the clip, not at the port.
- **U3/U6 front-bottom finger joint** (2026-11-28): U6 owns both end fingers, and the count is chosen so that a
  **U3 finger lies under the cable opening**: the odd count nearest `fingerTarget` (35) whose U3-owned segment
  covers the circle's X range with >= `U3_FINGER_MARGIN_MM` 3 each side (shell `fingerCountAround`; it throws if
  none does). Default: **15 fingers of 32.17** (was 13 x 37.12, whose middle finger was U6's); the middle one,
  **X 225.21..257.39**, is U3's, leaving **3.59** of finger beside the circle on each side. U3 runs down to Z 0
  there, so **8.1 of U3 below the opening** (Z 0..8.1; was 2.1 above U6's top). The shell throws below
  `U3_MIN_WEB_MM` 2 (measured down to Z 0 under a U3 finger, to U6's top under a U6 one). Only this joint
  changed; the side joints keep the plain nearest-odd count. Nothing on U6 depends on the front fingers'
  positions: everything on U6's top face stands behind U3's inner face (Y 6), and the front U6 holes (P5 front)
  keep 2.8 to the joint line (Y 6) whichever board owns the segment there.

### U7 back panel (removable)

- Panel: X 6..476.6, Z 6..261.44 (470.6 x 255.44), outer face at Y 150 (panel Y 144..150).
- Sits against cleats (12 x 12 hardwood) glued to the side / top / bottom inner faces at Y 132..144. The bottom
  cleat is **three pieces** with two gaps: X 226.3..256.3 behind the pull tab (`pullTabX` 241.3 +- `pullTabCleatGap`
  30 / 2) and X 425.5..444.5 (inletX - 9.5 .. inletX + 9.5; was + 13.6 / 14.1 while P7 carried the clamp insert), where the P7 USB-C inlet sleeve
  (18.4 wide) sits with 0.3 clearance each side. Since 2026-12-08 P7 no longer stops U7 there; the cleats do.
- Fixed by **8 x #6 x 5/8" Torx (T15) flat head wood screws** (82 deg) into the hardwood cleats (no inserts; decided
  2026-11-28): U7 holes 4.0 (laser), countersunk to 7.2 on the outside by hand with an **82 deg bit** (the model's
  cone is 90 deg); cleat pilots 2.5 x 12 (through the
  12 mm cleat). Screws (X, Z): top cleat (123.65, 255.44) (358.95, 255.44); bottom cleat (123.65, 12)
  (358.95, 12); side cleats (12, 75.86) (470.6, 75.86) (12, 191.58) (470.6, 191.58). Every screw is >= 15 from a
  cleat piece end (checked) and its countersink edge >= 6.9 from the nearest vent.
- Cleat pieces (12 x 12 hardwood, cut by hand): top 208.3 (X 6..214.3) + 198.3 (X 278.3..476.6), the gap behind
  the NFC reader so a driver reaches its top M2 screws (X 222.8 and 269.8, Z 258.4: 8.5 from the gap ends; P17's
  `TOP_CLEAT_GAP_X`, checked there; not in the Onshape model yet); sides 2 x 231.44 (Z 18..249.44); bottom
  220.3 (X 6..226.3) + 169.2 (X 256.3..425.5) + 28 (X 448.6..476.6). Bottom screws: (123.65, 12) is 102.65 from
  the nearest piece end, (358.95, 12) is 66.55 (>= `screwEndDistance` 15, checked by the shell feature).
- **Pull tab** (on since 2026-11-28): notch **22 wide x 1.5 deep** in U7's bottom edge, X 230.3..252.3 (`pullTabX`
  241.3, `pullTabWidth` 22, `pullTabNotch` 1.5), in front of the 30 mm bottom cleat gap. A ~10 cm fabric ribbon
  (~20 mm grosgrain) is glued to U7's **inside face** just above the notch (Z ~8..19: the intake vents start at
  Z 20), runs down through the notch round the bottom edge and hangs outside. The cleat gap leaves room for the
  ribbon, so U7 still seats on the cleats.
- **Removing U7:** take out the 8 screws, then pull the ribbon straight back. The bottom swings out first while
  the top edge pivots on the top cleat. The pivot is ~240 mm above the P7 nose, so near the bottom the panel
  moves almost straight back: by the time the hole has cleared the 6 mm nose, it has tilted ~1.4 deg and moved
  < 0.2 mm in Z (clearance 0.5 per side), so it comes straight off the nose. Then lift U7 out. Refit: top edge
  against the top cleat first, swing the bottom in over the nose, and leave the ribbon hanging from the notch.
- Free spot for a pusher (spring / repelling magnets) if ever wanted: top cleat at X 241.3, Z 255.44 (nearest
  screw 117.65 away).
- Cutouts (back-view coordinates X, Z):
  - USB-C power inlet: **plain hole 19 x 17**, X 425.5..444.5, Z 12.5..29.5 , centred on the receptacle axis
    (435, 21); P7's nose is 18.4 x 16.4 since 2026-12-08 (0.3 per side; laid out for an 18 x 16 nose + 0.5); no screws in U7. 6.2 mm of wood below it (min 6), 27.9 mm to the
    nearest intake vent. U7 lifts off straight back (+Y) over the nose (see P7);
  - **DC-jack layout (2026-12-14, for further units):** `laser_boards.py --power-inlet dc-jack` replaces this hole
    with a Ø8 hole on the same centre (435, 21) for a panel-mount 12 V barrel jack with a pigtail (M8 thread,
    `--dc-jack-hole-mm`), engraves "12V" instead of "20V" (2 above the hole), and leaves out U6's P7 screw holes and
    buck pilots; no P7, PD board or buck. The shell model keeps the USB-C layout. The bottom cleat's gap stays (the
    jack's nut sits in it). BOM: "Power input options".
  - (no rear I/O: Ethernet dropped 2026-11-26);
  - vents: graded triangle tiling (side 18, web 3.5, triangles shrink to 0.3 scale towards the band ends), intake band
    X 37..403 Z 20..70, exhaust band X 37..445.6 Z 200..248 (chosen 2026-11-27; preview script `vent_preview.py`).

### Feet: 4 screw-on rubber feet for the bolted pair (2026-11-28)

The PinSim and the unit are bolted rigidly together (about 307 mm deep in total) and the pair stands on **4 feet**,
only at its outer corners: the PinSim's 2 **front** corners (on S1, see "S1 PinSim bottom") and U6's 2 **back**
corners. There are no feet under the PinSim's back or the unit's front. **Unbolted, each box alone stands on 2 feet
and tips over** (accepted): bolt the pair together before standing it up.

- Foot: screw-on rubber, truncated cone **18 dia / 15 dia x 5 tall**, recess for an M3 pan / button head. The
  **18 face goes against the box** and the **15 face on the floor**, with the head recess opening on the floor side
  (user, 2026-11-28; `renders/v14_four_feet.png` still shows the foot upside down). **~2 mm of rubber under the
  screw head** (to measure).
- Screws: **M3 x 12 button head (ISO 7380, hex)** in all 4 feet. A socket head (3 tall) is too tall for the recess.
  The U6 foot bolts go through wood but stay metric: the recess is sized for an M3 head, and a #6-32 button head
  (~6.9 head) probably won't fit it.
- Both undersides are at Z 0, so the pair stands level, 5 mm off the floor. Heads under U6 / S1 (button heads 1.65)
  clear the floor by >= 3.3.

#### U6 back feet

- **U6 cut file**: 2 plain **3.4 through-holes** at **(22, 125)** and **(460.6, 125)**. They are U6 holes in the
  shell model like the others, so they come with any U6 cut export. There are no scored foot circles any more.
- Per foot, from below: M3 x 12 button head, foot, U6 (3.4 hole), **M3 washer (7 OD) + M3 nut** inside on U6's top
  face. Stack: 2 rubber + 6 U6 + 0.5 washer + 2.4 nut = 10.9, so 1.1 of thread sticks out past the nut (Z <= 10).
- Position: X 22 from the side outer faces (as on the PinSim, 22.1). Y 125 puts the washer edge at Y 128.5,
  **3.5 in front of the bottom back cleat** (Y 132; >= 2 wanted, the limit is Y 126.5). The foot stays 16 inside the
  back face and 13 inside the side faces.
- Clearances:
  - right foot: 13.9 from P7's M3 button head (435, 122) (head 5.7), 39.3 from the right buck slot
    (X 440..460, Y 75); left foot >= 87 from any other U6 hole;
  - washer / nut inside: 12.5 from the side panels' inner faces (flat U6 there, clear of the finger joints, so the
    nut sits flat), 8.5 from P7's body (X 448.6), 26 from the buck converter body, 3.5 from bottom cleat pieces 1
    and 3;
  - nut and bolt end (Z <= 10) are well below the side cleats (Z >= 18) and the P10 cups (Z >= 28.5); the low #8-32
    joint bolts are at the front (Y 6..12).
- Shell parameters (group "U6 back feet"): `footBoltX` 22, `footBoltY` 125, `footBoxDiameter` 18 (face against
  U6), `footFloorDiameter` 15, `footThickness` 5 (REF only), `footWasherDiameter` 7, `footClearance` 3,
  `footNutClearance` 1. The hole uses `boltDiameter` 3.4. The model shows "REF foot" cones at Z -5..0. The old
  4-foot layout (`footX`, `footFrontY`, `footBackY`, `footBackRightY`, `footDiameter`, `footHeight`) is gone.
- Checks (the shell throws):
  - outside: a foot (18 face against U6) within `footClearance` of a U6 bolt head (button head `u6HeadDiameter`
    5.7) or a buck converter slot;
  - inside: a washer within `footNutClearance` of the side / front panels or the back cleat strip;
  - unchanged: the buck converter slots keep 4 from the bolt heads, the panels, the cleat and the feet.

#### Load path and joint

- A kid (30 kg) leaning on the PinSim: weight -> the PinSim's 2 front feet -> S1's front corners -> the P2 ledges
  (S1 bears up against them) -> the epoxy between the P2 collars and the walls (mostly shear, short lever) -> the
  PinSim walls.
- The front and back feet are 263.75 mm apart (Y -138.75 / 125), so the bolted joint carries the moment between them:
  ~11 N m with the kid's weight ~82 mm behind the PinSim's front feet (back feet ~91 N). It is taken as tension in
  the 2 upper #8-32 bolts (~250 N total, lever 44 mm to the low bolts / spacers).

### Interior layout (on the bottom's top surface Z = 6)

| Item | Footprint | Notes |
|---|---|---|
| Beelink S12 Pro | **102.5 (X) x 115.4 (Y) x 39.9 (Z), measured 2026-12-01** (was 102 x 115 x 39) at X 110..212.5, Y 15..130.4, Z 10..49.9 (on the 4.84 rails) | port faces (115-wide) face -X / +X, ~50 mm plug room each side. **Back** (photo 2026-12-02) faces +X: from the front end, 2 USB-A stacked (Y ~31; Z ~19.5 / ~28.2), LAN (Y ~49), HDMI x 2 (Y ~72 / ~96), DC IN (Y ~115, Z ~30). **Front** faces -X: 2 USB-A, audio jack, power button; its USB takes P3's USB socket cable, its audio jack the lead to P3's headphone jack. The 102 sides are vents. **Port faces from photos (2026-12-08, +-1; heights above the underside, feet included):** vertical corners R ~3; front face: recessed panel from ~17 in at each end, every opening >= ~17 up; back face: lower USB-A from 8.8 in at the P5a end, 8.4 up (its plug's overmold ~15 wide, from ~9-10 in), DC IN 9.7..20.9 in at the P5b end, 14.3 up. P5 corner arms (`cradleH` 12 tall): `lipWrapFront` 12, `lipWrapBackA` 6.5, `lipWrapBackB` 12 (was one `pcLipWrap` 3: inside the corner radius, so no grip) |
| 20 V -> 12 V buck converter | UENPO 12 V: body 45 (X) x 25 x 20, 58 over the ears, at X 397.5..442.5, Y 62.5..87.5, Z 5.2..25.2 (holders `buck*`; input leads at its +X end, output at -X) | 2 x #4 x 5/16" pan head Torx wood screws from above through the ears' 4 mm U-notches into laser-cut pilots in U6 (Ø2.0 at X 394.5 / 445.5, Y 75; shell `buckSlot*`, length 0 = holes; holders warns if the ears' 51 spacing misses them). No nut, so nothing to hold underneath. Fed straight from the PD trigger board's screw terminals in P7 (no XT30) |
| P7 USB-C inlet sleeve | X 425.8..444.2, Y 116.4..149.8, Z 5.16..29.2 (`p7_inlet.py`) | holds the PD trigger board; nose through U7; 2 M3 from below through U6 at (435, 132) and (435, 122); see the P7 section |
| PinSim cable | from the U3 opening (25 dia at X 241.3, Z 20.6) over the plug in the PC's lower back USB port, round a ~15 mm radius loop to the right of the plug (X ~241-280, Y ~31-65), then straight back through P6 into that port (P6 at X 250..268, Y 31, Z 19.5) | cable garage removed 2026-11-26 |
| U6 foot bolt nuts + washers | 7 dia x Z 6..8.9 at (22, 125) and (460.6, 125) | M3 nut on a 7 OD washer, 3.5 in front of the bottom back cleat |
| PinSim joint bolt heads + washers | 16 dia x Y 6..11.8 at the 4 U3 holes; driver paths along +Y to the back opening | keep the driver lines clear (see PinSim joint) |
| Amp board | hangs on the P3 volume pot, its PCB standing upright on the pot's +X side, board running down from the pot | measured 2026-11-30 (photos, ~+-1): PAM8403 board 20 (along the shaft, measured) x 28 (measured), 1.5 thick, no mounting holes; pot (B50K dual, click-off switch) body ~11.5 x 11 x 15 long sitting on the PCB, axis ~6 above the PCB's top face, at one end of the 29 side; the PCB's front edge is ~0.5 proud of the pot's shoulder and so is a small pot-frame tab beside it (since 2026-12-01 the P11 spacer ring, 0.8 thick, 11.0 OD, holds both 0.3 off P3's 1.4 web; the user measured ~2.5 from the thread to the metal lip); a small eyelet ear on the pot frame sticks out ~1.5-2 sideways at the shoulder on the side away from the PCB; tallest part the 470 uF cap, ~8 above the PCB; solder through-holes on the rear edge (L G R in, power -+, L/R out -+). Bushing M7 (assumed) x 5 thread, nut 10 AF, nut + washer ~3, 18-tooth knurled shaft ~6 x 10 past the bushing, no anti-rotation tab: P3's pot pocket (18.6 x 29.5, offset +0.8 / -8.25 from the axis) takes the pot body and the board's front end, which keys it against rotation. Envelope behind U4: u ~83..99.5, v ~15..42, n ~1.2..21.5 (inside the W1 notch u < 112.6, v < 50) |
| Speakers (owned) | Adafruit enclosed 3070-type, 30 x 70 x 17 | screwed (M3 button head, hex) into the P4L / P4R inserts through a ~1 mm foam gasket, wires down; 2x, 30 x 70 x 17, holes 3.1 dia on 24 x 64 (measured 24 across); cone recess 26.5 x 38.3, centred 3.4 off the holes towards the wire end (photo 2026-12-01) |
| Handhold cups (P10) | behind the side slots | slot **90 (Y) x 36 (Z)** rounded, centred **(Y 80, Z 62)**; cups inside X 6..39 (left) and 443.6..476.6 (right), Y 29..131, Z 28.5..106.5 (see "Side handholds") |

### PinSim joint (rigid, 4 hidden bolts; decided 2026-11-28, replaces the earlier hook / receiver docking)

Lifting either box lifts both. Feature "Build B docking" (Docking tab, `docking.fs`, type `buildBDocking`).
- Per bolt, from inside the unit forwards: **#8-32 socket head cap screw 3/4"** (9/64" hex), **washer 16 OD**
  (4.6 bore, 1.6) on U3's inside face, U3 (**6.8 hole**, takes the barrel tip), **P15 docking spacer** (printed ring 16 OD, bore = T-nut
  barrel + 0.4 = 6.8, 2 thick = the gap), PinSim back panel (6.4 hole), **#8-32 four-prong T-nut** (barrel 6.4 x 8,
  flange 19 x 1.5) with its flange on the PinSim back's inside face. The T-nuts are pulled in with a screw and
  washers from outside (no hammering), so only finger access inside the PinSim is needed.
- Bolts (X, Z): high (100, 69.25) (382.6, 69.25) (= the old hook bolt holes); low (26.3, 25) (456.3, 25).
- **PinSim board (2026-12-02)**: the PinSim was built from the same ~5.1 board as the unit, not the 6.35 its laser
  files are drawn for. Its fingers stand 1.25 proud of the flat faces (sides, back, top), its outer size over the
  finger tips is unchanged (482.6 x 98.3 at the back), and its inside is unchanged (inner faces 6.35 in from the tips),
  so the unit's size and S1 stay as they are. The fingers behind its back panel end 0.75 short of U3 in the 2 mm gap.
- Stack (`pinsimBackT` 5.1): the 8 mm barrel sticks out 2.9 past the back panel, 0.9 more than the 2 mm gap, so its
  tip sits 0.9 into U3's 6.8 hole (4.3 short of the washer); the feature warns if U3's hole is narrower than the
  barrel bore or the tip comes within 1 of U3's inside face. A 3/4" screw engages the full 9.5 of T-nut thread; the
  screw tips end 0.9 further into the PinSim than with a 6 back, well within the 10 of room (`screwTipRoom`).
- Driver: U7 off, a >= 150 mm hex driver straight along +Y (head top at Y 11.8, 138 mm to U7's outer face).
  Distance from each screw axis to the nearest bodies: low pair 7.0 (bottom back cleat), 8.2 (P7), 8.3 (side
  cleats); high pair >= 22.6 (Beelink). Washers >= 11 from U6 and the side panels.
- PinSim side (from its SVGs: side panels 6.35, back panel tabs at Z 19.6..39.2 / 58.8..78.4 inside them): flanges
  >= 9.5 above its bottom panel (6), >= 10.4 from the side panels, >= 11.2 below the top panel underside (~90 at the
  back panel). The Z 87.25 row would put the flange into the top panel.
- Drilling template: `exports/build-b/pinsim_drill_template.laser.svg` (generator `pinsim_template.py`).

### Side handholds (U1 / U2 slot + P10 cups; enlarged 2026-11-28, v20)

Sized from handhold ergonomics: NIOSH calls a cut-out of >= 38 high x 115 long optimal, and Drury & Pizatella (1983)
found 30-50 mm of hand clearance best. Was 80 x 28 with 22 of finger room.
- **Slot 90 (Y) x 36 (Z)**, rounded ends (R18), centred **(Y 80, Z 62)**: Y 35..125, Z 44..80. Shell `handholdLength` /
  `handholdHeight` / `handholdY` / `handholdZ` = holders `slotL` / `slotH` / `slotY` / `slotZ` (keep them equal).
  The length is set by the 150 side depth: 29 of panel to the U3 joint (Y 6) in front, 25 to the back edge (Y 150),
  and the cup rim (6 outside the slot) 1.0 in front of the back side cleat (Y 132). 115 long would not fit.
- **Panel left around the slot** (U1 / U2, checked by the shell feature: >= `HANDHOLD_MIN_EDGE_MM` 25 to the U3 / U6
  joints and the back edge, >= `HANDHOLD_MIN_CSK_MM` 8 to a bolt countersink, else it errors): front 29 (was 39), back
  edge 25 (was 25; the 12 x 12 back cleat is glued just behind, Y 132..144), U6 joint 38 (was 42), U4 joint (inner face
  line) 38.2. Slot edge to the bolt holes (3.4): lower pair 12.6 (was 11.1), upper pair 22.5; to the 6.8 countersinks
  10.9 / 20.8.
- **Bolt holes** (4 x 3.4, countersunk on the outer face, M3 countersunk into the P10 inserts): (Y, Z) **(37, 34)
  (123, 34) (37, 101) (123, 101)** (shell `SIDE_CSK_HOLES`, same points as holders: Y = `slotY` -+ `cupBoltSpacing`
  86 / 2, Z 6 below / above the cup wall). Holes to the edges: 26.3 to the U6 joint, 29.3 to the U3 joint, 25.3 to the
  back edge, 26.1 to the U4 inner face (upper front hole).
- **P10 cup**: finger room **30** behind the panel's inner face (`cupDepth` 33 incl. the 3 wall, was 22), hook room
  12 above the slot top (`cupMargin` 1 + `hookRise` **11**, was 1 + 8); see the print notes for the profile.
- **Clearances** (mesh, from either cup incl. rim, lobes and 45 deg supports): back side cleat 1.00, bottom back
  cleats 12.86, U7 13.0, buck converter 9.00 (right cup; it overlaps the converter's X range by 1.4 and clears its
  top by 9 in Z), P7 14.19 (its PD board's screw terminal 13.61), U4 22.35, U6 22.5, U3 23.0, low joint bolt 22.7 /
  washer 24.9, P3 23.6 (left), P4 ~57, the rest (P5, P9, P6, P1, P2, W1, screen stack) further. Low joint
  bolt driver lines (X 26.3 / 456.3, Z 25 along +Y): 10.8 from the axis to the lower lobe supports (was 13.8), room
  for a driver shaft up to ~20 dia.
- **Assembly note: round the slot's top (bearing) edge by hand**, about **R2-3**, on the outer face, along the straight
  part and onto the end arcs (roundover bit in a trim router, or a file then sandpaper); seal the exposed edge with the
  panel finish. The laser cuts it square. The inner edge needs nothing: the P10 mouth continues the slot faces flush.

## Assembly sequence and install check (2026-11-30)

The assembly order lives in `build-b-parts.md`, "Assembly sequence", in 18 steps:
- prep;
- the PinSim on its own;
- U4 and U6 bench work on the flat panels;
- the U1 / U2 / U5 / U6 ring, with U3 / U4 dry;
- the back cleats glued with U7 as the spacer;
- U3, then the P8 / P9 blocks and U4;
- fit-out through the back;
- joining to the PinSim, then U7.

**Every part and every piece of hardware names the step that installs it** (the "Step" columns in the parts list,
the shopping list and the NAS README). Each step has to be easy at that point.

`install_check.py` replays steps 3-18 on the installed-position meshes:
- **inputs**: `exports/build-b/shell.step`, `docking.step`, the installed `P*.stl` and `exports/build-b/ref/*.stl`
  (REF bodies: PC, buck, LCD, driver board, W1, speakers, PD board);
- **parts**: each part or group is swept out along its removal path, as straight segments with alternatives, against
  its sub-assembly at that step. Collisions are manifold3d intersection volumes, so touching and sliding faces are
  allowed;
- **screws driven from inside**: each gets a tool along its axis from the head. It tries a 100 mm driver, then a
  150 mm driver, then a stubby, then a 2 mm L-key.

When a part is added or moved:
1. give it a step;
2. add its `Place` / `Fasten` lines to `sequence()`;
3. export its installed mesh (to `ref/` if it is a bought or REF part);
4. rerun:
   `uv run --with build123d --with trimesh --with scipy --with manifold3d python install_check.py`. (The scripts read STEP part names through `step_labels.step_label`, which gives the same name under build123d 0.13 and 0.14+.) It exits 1 on
   any blocked step.

Orderings the check found:
- the PD board goes into P7 before the buck converter is mounted;
- the right P10 cup lifts over the buck converter;
- the clamp bar's front bolt needs an L-key.

## Printing / hardware conventions

- Screws (user, 2026-11-28): hex or Torx drives only, no Phillips / slotted. Anything that threads into an M3
  heat-set insert or a printed part is **M3**: button head ISO 7380 or countersunk ISO 10642, hex. Anything into or
  through wood is **imperial**: #4 / #6 / #8 Torx wood screws (flat head 82 deg unless noted), the #8-32 socket head
  joint bolts. Exception: the U6 foot bolts (M3, sized by the foot recess). Hand countersinks in wood (U7) use an
  **82 deg bit**; the model's countersink cones stay 90 deg.
- **No countersinks under U6** (user, 2026-11-28): every M3 screw up through U6 into a printed part is an **M3 x 10
  button head (ISO 7380, hex) in a plain 3.4 hole** (P5 x 4, P6 x 2, P7 x 2; the buck converter bolts
  already were). Heads 1.65 tall: >= 3.35 above the floor on the 5 mm feet. Length: 6 of U6, then **4 mm in the
  M3 x 5 x 4 insert** (pockets 6 deep: tip 2 short of the bottom); P5 back rail: through the 4 mm rail into an M3 nut
  in its trap, tip flush with the rail top (= the PC's underside: no longer screw there). Countersinks stay where a
  head shows: U7's outer face (#6 Torx), the P10 cups on the side faces, P3's FRONT_CSK option, P14 into W1.

- Printers: Voron 2.4 (350^3, 0.4 nozzle, **ASA**; **TPU 95A** possible); Anycubic Photon Mono X (resin) for small
  visible parts.
- FDM rules: walls >= 2.4 mm (>= 1.6 only where unavoidable); design for **no supports** in the stated print
  orientation (overhangs <= 45 deg, bridges <= 20 mm); first layer flat.
- Holes:
  - M3 heat-set insert, Voron-style Ø5 x 4: **Ø4.7** x >= 5 deep (6 kept for screw-tip room), >= 1.3 mm wall
    (1.6 preferred). The models still have 4.2 until the next pass;
  - M3 clearance 3.4; M4 clearance 4.5; M4 nut trap 7.2 across flats x 3.4 deep.
- Fits: printed-to-printed 0.2 per side; printed-into-laser-cut-opening 0.3 per side.
- Nothing screws into an MDF edge. Holders bolt **through** a panel face (bolt + nut, or a printed part with inserts
  on the other side).
- Pocket roofs with holes that open on the bed get a **stepped bridge** (Voron counterbore trick, `layerHeight` 0.2
  parameter): one layer of slot as wide as the hole running wall to wall across the pocket, one layer of square
  (round holes), then the hole; roofs on layer boundaries. Horizontal holes in print are 45 deg teardrops / peaked.

### Print orientations and printability notes (2026-11-28)

- **Done in the 2026-11-30 model pass:** every hole that is horizontal in print becomes a flat-topped
  teardrop, cut at the circle's top. Short bridges held at both ends are free, so this is now the default.
  - Insert pockets get almost all-round grip. The bridge is 1.7 mm for a 4.2 pocket.
  - Clearance holes lose the 0.41·r point.
  - Change it once in each teardrop helper:
    - `teardropPeak`, `pinsim_bottom.fs`: P2 insert pockets and screw holes. The pockets carry the PinSim's
      front feet, so they matter most;
    - `inletTeardrop`, `io_plates.fs`: P7's 3 inserts;
    - `peakedHole` / `teardropInsertPocket`, `holders.fs`: P6, P5 clamp bar holes;
    - `teardropShape`, `shell.fs`: P8 bolt-block holes.
  - Rerun the print check on each.
- **Done in the same pass:** lead-ins on every printed hole that takes a screw or an insert.
  - Insert pockets: a plain 1 mm × 45° chamfer at the mouth. The insert's unknurled pilot drops into it and
    centres the insert before heat-setting.
  - Screw holes: 45° chamfer ~0.5 deep on the entry side.
  - Receiving faces: when the screw comes through another panel or part, also on the mating face.
  - Helpers concerned:
    - `insertPocket` / `teardropInsertPocket` / `peakedHole` (`holders.fs`);
    - `inletTeardrop` and the P3 pockets (`io_plates.fs`);
    - `teardropPeak` and the P1 inserts (`pinsim_bottom.fs` / `encoder_tray.fs`);
    - the P8 hole (`shell.fs`);
    - the P4 / P13 / P14 inserts (`speakers.fs`, `screen_stack.fs`).
- **Done in the same pass: round the vertical edges** (parallel to Z in each part's *print* orientation):
  fillet r ~1, 0.5 on thin walls, or a chamfer.
  - Skip edges that are seen and meant to look sharp.
  - Skip edges that mate with a sharp corner, such as the old P3 plug in its square laser-cut opening; v2 has
    rounded corners.
  - Skip edges a part structurally needs sharp.
  - Edges in glued inside corners (P9, P2, P8) can take a chamfer, which also clears glue squeeze-out.
  - Check each part after export with the print check.
- **Done in the same pass: Voron insert holes.** The user's inserts are Voron-style M3, Ø5 OD x 4 long.
  - Every insert pocket goes from 4.2 to **Ø4.7** (the Voron / ERCF hole).
  - Depth stays >= insert + 1: keep 6 where it is 6 now. That leaves the screw tip room, and with t ~5.16 an
    M3 x 10 through U6 reaches 4.8 into the part.
  - Engagement is at most 4 (the insert length).
  - Walls lose 0.25 per side; the floor is 1.3 (Voron), 1.6 preferred. P7's 1.6 to its rear face becomes 1.35:
    check it, and any FS insert-wall warnings.
  - Parameters to change: `insertDia` (holders, io_plates P3), `insertDiameter` (io_plates P7, encoder_tray,
    pinsim_bottom, speakers), `insertD` (screen_stack). Update the FS defaults **and** the feature instances.

- **P3 front I/O plate** (flange back face on the bed): jack (8.2 hole in an 11.4 x 9.8 pocket, roof z 6.6 since the 1.6 web) and pot
  (7.2 hole in 14 x 14, roof z 6.4) have stepped bridges, slot along the pocket's shorter side (y): jack 7.0-7.2 slot
  (bridges 1.6 wide), 7.2-7.4 square (bridges 0.8 wide); pot 6.4-6.6 slot (3.4), 6.6-6.8 square. **`potWebT` 2.5 ->
  2.6** so the pot roof sits on a layer boundary (6.4; 2.5 gave 6.5); the jack web was 2.0 (roof 7.0), 1.6 since 2026-12-08 (roof 6.6); the webs
  keep their thickness for the nuts outside the 2 step layers. Snap-in USB: its 26 x 12.2 cutout spans the whole
  pocket height (`snapClipRoomV` 0), so its clip-room roofs (1.5 x 12.2 at z 6.8) are plain bridges along
  y anchored at both pocket ends (no hole in them: no step needed). The pot tab hole (`potTabDia` > 0, off by
  default) gets its own steps (layer 2 slot across the pot slot, layer 3 square); the FRONT_CSK USB option steps
  the snout and its 2 ear holes.
- **P4L / P4R speaker mounts**: back face (grille) down, so the grille is the first 10 layers with vertical holes.
  Funnel, ridge, glue lip and arms are above it. No supports: PrusaSlicer needs none, and the only bridges are the
  4.7 insert-pocket ceilings.
- **P5 clamp bar (P5c): on its side** (its -X face on the bed, 1058 mm2, 137.8 x 39.7 x 35 tall: no brim needed).
  Layers run along both the bar and the leg (bending at the leg root); the screw pad stands on the print's top face
  (see "P5c clamp bar" below). Its 2 holes (3.4 bolt hole in the bar, 3.4 screw hole in the pad) are horizontal in
  print: flat-topped teardrops towards +X (away from the bed).
- **P6 cable anchor** (on its side, ring axis vertical, -X face on the bed): a pedestal bringing the C clip to the
  lower back USB port's height (Z 19.5), 2 M3 insert pockets from below (button heads up through U6), round below
  with one 45 deg peak on top (+X), so the inserts grip a round bore. No supports (only the pockets' ~2 mm roofs).
- **P10 handhold cups: printed on their back** (the cup's closed end on the bed, 5111 mm2; panel face on top, 33
  tall). Cavity: corner radius `cavityR` **15**, closed end an **R14.5 scoop** (`endRadius`), Z 43..92 / Y 34..126
  (1 mm outside the slot, 12 above it on the hook side), **30 deep** behind the panel's inner face (36 from its outer
  face), wall 3 all round. **Mouth flush with the U1/U2 slot**: at the panel's inner face (X 6) the cavity is the
  slot stadium (90 x 36, R18) + 0.2 per side (`MOUTH_SLACK`; mesh Hausdorff 0.017), so the plywood edge and the cup
  make no inside corner. The slot faces then continue straight for a **1 mm land** (`mouthLand`), curve through an
  **R3 fillet** (`mouthRadius`) into a **45 deg flare** out to the full cavity (tool: chamfered stadium prism + land
  extruded back from it, junction filleted). On the sides / bottom (0.8 step) the cavity wall cuts the R3 arc at ~43
  deg, before the flare. The ridge where the mouth meets the cavity (hook side: the 45 deg flare into the R14.5 end
  scoop; sides / bottom: the arc into the wall) is rounded with an **R6 fillet** (`ridgeRadius`, `roundMouthRidge`:
  edges between mouth-tool and cavity-block faces, retried 1 mm smaller with a warning if Onshape rejects it). In print
  the land is vertical, the R3 fillet runs from vertical to 45 deg, and the R6 ridge fillet turns from the 45 deg flare
  to the scoop (near vertical, then facing up): nothing in the cavity faces down more than 45 deg. Hook room, ceiling
  at the slot centre (Y 80) vs depth behind the panel (slot top Z 80): 80.2 at 0..1, 80.4 at 2, 83.0 at 5, 86.0 at 8,
  88.0 at 10, 90.0 at 12, 91.8 at 15..18 (smooth peak **92.0 = slot top + 12.0 at 16.5 deep**), then the scoop (91.3
  at 20, 89.2 at 24, 84.8 at 28); >= 6 above the slot top from **8.0 to 27.2 deep** (was 8.1..16.3 with peak +7.6),
  >= 9 above from 11.0 to 24.3. **Panel side**: a 2 mm rim around the cup (`flangeSide`, plate `flangeT` 4, then a 45
  deg chamfer down into the cup wall) and one **lobe per insert** (`bossDia` 11): a stadium from the bolt to 0.5 inside
  the cup outline, straight over the insert depth + floor (X 6..14, insert wall 3.4), then an oblique prism sliding 1 mm
  towards the cup per mm of depth (45 deg trailing face) until it is inside the cup outline (X 28.8). Bolts (Y 37 / 123,
  Z 34 / 101), from `cupBoltSpacing` 86 / `flangeExt`. Inserts go in from the panel face (top). Panel contact 3115 mm2
  (was 2409). Feature warnings: lobe wall < 2.5, support past the closed end, rim / lobe into the back cleat or down to
  the bottom cleats, mouth ridge fillet reduced / not applied. Volume **70.51 cm3** (was 49.77). Clearances: see
  "Side handholds".

## Onshape conventions

- Read the MCP resources first (`onshape_list_resources`, `onshape_mcp_get_started`) and the FeatureScript gotchas
  memory note (`onshape-featurescript-gotchas.md`).
- Preferred: one **custom FeatureScript feature** per tab with every dimension as a parameter (defaults = this
  spec). Keep the local source as the source of truth in `gk2000/onshape/<name>.fs`, upload it to your
  Feature Studio, then add the feature to your Part Studio. Annotation strings must be printable ASCII.
- Name parts clearly (e.g. "P5 Mini PC cradle"). Only touch your own tabs.

## P5c clamp bar (2026-12-11; local model `p5c_clamp_bar.py`)

- **Why**: the first P5c had its cleat screw at the bottom of a 6.6 bore down the leg (31.7 deep, head seat 8 above
  the cleat, `LEG_FOOT`). Assembled, the user could not reach it and few heads fit; an M3 x 8 self-tapper did not
  reach the wood.
- **P5c is now modelled in `onshape/p5c_clamp_bar.py`** (build123d, like P7): `uv run --with build123d python
  p5c_clamp_bar.py` writes `P5c_pc_clamp_bar.stl`, `_print.stl` and `_print.step`; label with `label_parts.py`
  ('P5c' cap 7 on the bed face). **The P5c body of `holders.fs` (and of `holders.step`, which `u6_layout.py` draws)
  is stale**: P5a / P5b there are still current. Nothing else changed; the bar fits the built unit.
- **Unchanged interfaces**: bar X 151.25..171.25, Y 6.5..144.34, Z 50.9..56.9; 3.4 bolt hole at (161.25, 10.5) into
  the P5a tower insert; leg Y 133.34..144.34 down to the cleat top (Z 17.16); 1 mm between the PC top and the bar.
- **New fixing**: the leg is solid (no bore; root fillet R2). An open pad on the cleat top beside the leg, on the
  +X side: X 171.25..186.25, the leg's full 11 in Y, **3 thick** (Z 17.16..20.16), with a 4 x 4 gusset (45 deg) up
  the leg face. 3.4 hole with a 0.5 lead-in at **(180.25, 138.84)**, 9 from the bar's side face: a driver or a 1/4"
  bit holder comes straight down beside the bar (install_check: 100 mm driver). The flat around the axis is R5 (an
  M3 washer is 7 OD). The screw clamps the pad onto the cleat, so the pad root only sees the bar's preload.
- **Screw**: #4 x 5/8" Torx pan head (12.9 past the pad: through the 12 cleat, 0.9 into U6; pilot 2 x 12), or a
  hex-socket self-tapper M3 x 8-12 with an M3 washer (M3 x 8: 4.5 in the cleat, 5 without the washer; pilot 2.5).
  The new hole is 19 from the old one at X 161.25.
- **Threaded insert option** (user, 2026-12-11; not needed for the load, no geometry change): the pad's 3.4 hole is
  an M3 clearance hole, so an M3 insert in the cleat at (180.25, 138.84) takes an M3 x 8 button head (5 engaged).
  Mark through the pad hole with the bar bolted at the front, remove the bar, drill. Keep the insert's outer
  diameter <= 6 (>= 3 of wood each side in the 12 cleat) and its top flush (no flange): #8-32 wood inserts are too
  wide for this cleat.
- **PC play**: the 1 mm gap stays and takes a self-adhesive felt strip ~2 thick (1.5-3) under the bar. The bar is
  the spring (~16 N/mm at mid span), so the felt thickness is not critical. No printed bumps: the real gap is not
  measured, and a hard contact on the PC lid would mark it or rattle.
- **Print**: as before on the -X face; the pad and gusset stand on the top face (X 171.25..186.25 = print Z 20..35),
  inside the leg's outline, so no overhang. 0.4 bed chamfer, R1 on the print-vertical edges (R0.5 on the pad's top
  edges). print_check: the only roofs are the two teardrop flats (1.4 wide), no wall under 2.4.
- `install_check.py` step 14 now drives the pad screw at (180.25, 138.84): 0 problems.

## P7 USB-C inlet (decided 2026-11-27; slide-in sleeve from `p7_inlet.py` since 2026-12-08)

Rear power inlet = the PD trigger board's own USB-C receptacle, held by a printed part. **Since 2026-12-08** P7 is
modelled locally in build123d (`onshape/p7_inlet.py`, every size a named constant; it also writes the board
envelopes `ref/REF_PD_*.stl` and `p7_inlet.step` for `u6_layout.py`). It was redesigned from scratch by an
independent pass after the Onshape cradle had gone through many patch rounds; the Onshape feature (`usbcInlet` in
`io_plates.fs`) was deleted. Everything after the first bullet below describes that earlier cradle, kept as history;
its board measurements still hold.

- **Slide-in sleeve (2026-12-08, current).** Fixed: the U7 hole (X 425.5..444.5, Z 12.5..29.5) and the 2 U6 holes
  (X 435, Y 122 / 132). One prism along Y, symmetric about X 435, 18.4 x 24 x 33.4 (Y 116.4..149.8, Z 5.16..29.2),
  9.13 cm3. The board slides in along +Y from inside, socket first, ~28 mm:
  - **nose** (Y 141.4..149.8) 18.4 x 16.4 through U7's hole (0.3 per side), face at Y 149.8; the **PCB front edge at
    Y 150.0** (flush with U7's outer face), so the plug lands on the PCB edge and nothing printed is in front of the
    socket. Socket axis at Z 21.0 (hole centre). The face's only opening is a T-slot: PCB slot 11.3 x 1.5 under a
    9.4-wide socket tunnel. The PCB rests on two 0.5 ledges (inside the 0.8 bare strips, clear of the leg pads) over
    a 2.3-deep trough for the pins and SMDs; a 0.6 sill closes the trough at the face (underside hidden);
  - **DIP bay** (Y 131.0..141.4): rails 0.25 over the DIP body (hold-down) with a 5 mm slider groove; the DIP
    body's front face stops the board against the tunnel block (forward stop, plug pulled out);
  - **terminal bay** (behind): open-top U, 12 wide, terminal screws reachable; a 2.1 glue well between the block
    and the DIP bay. **Rear stop: a 1.75 mm filament cross pin** (PLA or PETG) in a straight 2.0 flat-topped
    teardrop bore through both walls, axis Y 121.025, Z 18.745 (PCB mid-thickness, 0.1 behind the rear edge; its
    top 0.25 above the PCB, under the wire entries at ~2), 0.5 lead-ins; cut flush, a dab of glue at each end;
  - **hot glue** (~0.65 cm3, standard sticks) fills the rear bay to 1 above the PCB, down the block's sides and the
    front well: no play left, and it shares the pull-out load with the DIP switch;
  - **foot**: 45 deg slope behind U7 down to U6, 2 insert pockets 4.7 x 5 (0.4 lead-in, 3.4 screw-tip relief).
  Loads: plug in -> PCB rear edge on the pin (20 N: double shear 4.2 MPa; bending 10-19 MPa with the load at the
  PCB corners, 38-62 MPa if spread evenly: hence PLA/PETG, not ASA); plug out -> DIP face on the tunnel block (+
  glue); levered up/down/sideways -> the closed tube (ledges, tunnel roof, DIP rails, slot walls). Without glue the
  rear can lift 0.9 deg before binding, yaw 0.5 deg; with glue, 0. Print: standing on the nose face (the visible
  face on the bed), 211 mm2 first layer -> brim; print_check: 0 walls < 2.4, 2 plain 45 deg slopes, 6 teardrop
  flats 1.2-1.9 wide (insert pockets, screw reliefs, pin bores); the supports-on pass flags the pin-bore flats
  (conservative). install_check: P7, board (straight Y_NEG 40 out), U7 off / on over the nose: 0 problems.
  Risks: the DIP switch is stop and hold-down (a taller DIP won't go in: test-fit); the 2.0 teardrop may print
  tight (2 mm drill); thin print footprint (brim).
  For a rebuild: a PD trigger board with 2 mounting holes beside its socket would make P7 a screwed plate (see
  gk3000/design-notes.md, "USB-C PD trigger boards with mounting holes").

- **Board as received (2026-12-07, caliper + photos; ~ = read from a photo):** PCB 28 x 11 x 1.25
  (`pcbLength`, `pcbWidth`, `pcbThickness`), bare strip under each long edge 0.8 (`pcbMargin`), none on top.
  Top-mount receptacle (axis `usbAxisAbovePcb` 1.63), ~8 long (`usbLength`), centred; the **PCB sticks out ~0.4
  ahead of its mouth** (`usbOverhang` -0.4). Its rear through-hole legs reach ~8.6 behind the PCB front edge, near
  the long edges (`railStart` 9.5). 3-way DIP switch, sliders moving across the board: red body ~8.8..18.2 behind
  the PCB front edge (`dipFront`, `dipBack`), ~10.6 wide (`dipWidth`), body top 5.45 above the PCB
  (`dipBodyHeight`), slider tops 7.0 (`topHeight`). Screw terminal block flush with the PCB rear edge, ~7.7 deep,
  10.25 tall (`terminalDepth`, `terminalHeight`), front face flat down to the PCB. Underneath: SOIC-8 and small
  parts (`bottomHeight` 2.0); the DIP and terminal pins stick out ~3 / ~3.7 (photo estimate); test fit 2026-12-08: the board slides
  fully into the printed P7 with its pins untrimmed, so no trimming.
- **Putty-fixed board, P7 (2026-12-07; was P7a + P7b clamp):** with the PCB ahead of the mouth, anything in front
  of the PCB edge would also stop the plug's overmold short of the mouth, so there is **no PCB stop web**
  (`usbOverhang` <= 0: no web, opening, window step or wedges; the PCB front edge sits at the counterbore floor; sill
  off, `sillWidth` 0). The user commits a board to the build: wired, set to 20 V and checked, then fixed with
  **2-part epoxy putty**: a strip pressed over the terminal block (it stands 2.95 above the wall tops: block 10.25,
  walls 7.3 above the PCB), across the PCB edges and into **2 dovetail keys** across both wall tops beside the block
  (`puttyKeyWidth` 3 at the top, `puttyKeyDepth` 2, 45 deg flanks: 7 long at the bottom, centred on the block,
  d 21.65..28.65). The cured strap takes pull-out and lift; the bumps locate the board while it cures. No clamp, no
  clamp insert or screw; with the gap narrowed to `inletCleatGapRight` **9.5** (shell and P7; cleats not cut yet) the
  right shoulder ends flush with the nose (X +9), so P7 is 18 wide (X 426..444) and bottom cleat piece 3 is 32.9 long. Replacing the board means a new P7 (print ~1 h) and a spare board. Feature status
  OK, no warnings; the built-in clash checks (P7 vs the board envelopes) pass. The bullets below describe the web
  for a board whose receptacle sticks out (`usbOverhang` > 0) and keep older numbers where noted.
- **Drop-in board and full-length rails (2026-12-07, later the same day):** the receptacle's 4 through-hole legs
  (from the full-resolution underside photo: front pair 1.9..3.7, rear pair 6.0..8.0 behind the PCB front edge, pads
  0.2..1.9 in from the long edges, soldered tab ends ~1.6 below the PCB; `tabFront*`, `tabRear*`, `tabInner`,
  `tabDepth`) sit in the rails' lane, so a board slid in from the rear drags them along the rails (true of every
  earlier version too; hidden by the bump snap allowance and unmodelled legs). Now, with no web (`isDropIn`), the
  channel is **open on top through the nose** from the PCB front edge back, behind the 1.0 face ring (`recess`; the
  receptacle mouth is 0.4 further back): the board is pressed straight down between the face ring and the bumps,
  optionally onto glue in the bottom relief. The slot in the nose top hides in the U7 hole. **Rails** run from the
  PCB front edge, notched around each leg pair (`tabClearance` 0.4): segments d 0..1.5 and 4.1..5.6 behind the PCB
  front edge (their rear ends taper at 45 deg into the wall, printable on the back), continuous from 8.4 (`railStart`
  removed). REF body "REF receptacle legs" (4 boxes) checks the notches (no clash). Fixing: hot glue (replaceable,
  isopropyl releases it) or epoxy putty. P7 8.05 cm3; print_check adds one flat roof, the face bar over the open
  channel (11.4 x 4.2, bridged wall to wall, ok); install_check: board straight down, 0 problems.
- **Straight slide-in under the nose roof (2026-12-07, final):** the user confirmed 0.8 of bare board between
  the socket legs and each long edge (`tabOuter` 0.8), so rails `pcbMargin` **0.6** wide never touch the legs and the
  board slides in from the rear end again, flat on the rails. The only other obstacle was the bumps, which the whole
  board passes over: `backstopHeight` **0.3** (was 1.2; they only locate it while the glue sets) under
  `roofClearance` **0.5** over the receptacle (was 0.3); warning if the bumps are within 0.1 of the roof clearance.
  The nose keeps its roof (45 deg gable), so the 1.0 face ring is backed; `openTop` (default off) keeps a drop-in
  variant. Rails start at the PCB front edge, **continuous** since 2026-12-08: the socket's through-holes are flush with the
  PCB underside (user photo), so the legs are just solder pads (`tabDepth` 1.6 -> **0.2**) and the rail notches
  bought nothing (`notchRails` default and instance **off**; 0.2 lateral gap between pads and rails either way).
  Continuous rails carry the PCB right behind the socket, where the plug pushes. **Front lip** (`frontLip` 0.8): full slot width under the PCB's bare front
  strip, flush with the counterbore floor: supports the front edge and closes the view under the PCB through the
  face; its rear face is a 10-wide bridge in print. Sliding in, only the PCB edge crosses it (the first bottom parts
  start 1.2 back). install_check: board lifted 0.35 (over the bumps, under the roof) and slid out 40 mm, 0 problems.
- **Glue pockets, symmetric P7 (2026-12-08, final).** Cutting the keys through the whole wall left thin wedges
  and islands at the wall tops in print, and split the outer top edges so only one segment got its fillet. Now one
  **pocket per wall top**, beside the terminal block: open on top and towards the block (the glue also bonds the
  block's sides), closed outside by a skin. Along Y: `puttyKeyLength` **6** at the top, centred on the block, rear
  face square (a floor in print), front face flared 45 deg (anchored on the pocket bottom), 4 long at the bottom.
  Across: `puttyKeyWidth` **1.5** into the wall at the top, 0.5 more at the bottom (`INLET_KEY_DOVETAIL_MM`: the
  lift lock, in the print layer plane, so free to print), depth 2; skin 1.8 at the top, 1.3 at the bottom (warning
  under `INLET_KEY_MIN_SKIN_MM` 0.9). The right wall is now 3.3 like the left (`wallThickness` 2.4 -> **3.3**),
  flush with the nose and the shoulder (X +9): P7 is symmetric about X 435 (the "P7" label aside), and each side's
  top edge is filleted as one chain over the nose, down the 45 deg lip and along the wall top. 8.73 cm3; status OK,
  no warnings; print_check: flat roofs = the 2 insert teardrop tops and the lip's rear face; the skins are the only
  walls under 2.4 at the keys; every outer corner rounded over the full length.
- Frame: receptacle axis along Y at (inletX 435, inletZ 21); face flush with U7's outer face (Y 150).
- Shared with the shell (same parameter names and defaults in both features): `inletX` 435, `inletZ` 21,
  `inletNoseWidth` 18, `inletNoseHeight` 16 (U7 hole = nose + `inletHoleClearance` 0.5 per side, shell only),
  `inletBoltY1` 132, `inletBoltY2` **122** (was 118.5; U6 plain 3.4 M3 holes at X = inletX), `inletCleatGapLeft` 9.5,
  `inletCleatGapRight` 9.5 (bottom cleat gap X 425.5..444.5). P7 warns if it is wider than the gap.
- Face (outside visible): 18 x 16, plain rectangular overmold counterbore 13 x 7.5 x 1.0 deep (= `recess`, the
  receptacle mouth sits at its floor) with a 0.5 x 45 deg chamfer at the face; receptacle opening shell + 0.15 per
  side.
- Body: U-channel prism from U7's inner face (Y 144) to the rear end, standing on U6; it fills the whole bottom
  cleat gap (0.5 each side) and stops U7 there. Both walls 3.3, flush with the nose (since 2026-12-08; before: right wall 2.4 +
  shoulder out to X +13.1 with a 45 deg rear taper for the clamp insert); a 45 deg lip behind the nose brings the wall tops up to
  the nose top. Nose roof: above the receptacle tunnel (Z > 22.93) the channel closes into the nose with a 45 deg
  gable instead of a flat roof: full channel width (11.4) behind Y 141.05 (0.3 clear of the top components, which
  start at Y 141.65), ridge at Y 146.75 inside the nose. The nose top therefore has a V notch from
  Y 146.75 to U7's inner face (5.5 wide there), hidden in the U7 hole; the face (Y 150..146.75) is a full ring.
- PCB stop web: 45 deg wedges beside the receptacle above the PCB (|x| 4.62..5.7 from the axis, Z 19.67..22.93,
  Y 148.5 down to 147.42) hold the web up to the opening's sides. **Stepped bridge over the window** (2026-11-28):
  in the first print layer in front of the stop face (Y 148.5..148.7, `layerHeight` 0.2) the receptacle window runs
  wall to wall across the PCB slot (x +-5.7, Z 19.22..22.78), so that layer's bridge lines (along x) end on the
  channel walls instead of in the window; the next layer bridges the 1.08 x 3.56 gaps beside the window. The board
  only touches the stop face below the window (Z < 19.22), which is unchanged.
- Support / retention: the PCB rests on 2 narrow side rails (`pcbMargin` 1.0 wide), which start `railStart` 7
  behind the PCB front edge so they clear the receptacle's through-hole legs; the receptacle in its opening locates
  the front. Bottom components hang in a relief (full width under the front). Plug-in force: PCB rear edge against
  2 backstop bumps on the rails (`backstopHeight` 1.2, `backstopLength` 1.5, `backstopRamp` 3). Pull-out: PCB front
  edge / receptacle shell against the front wall around the opening (1.5 outside the counterbore, `usbOverhang` 0.5
  inside it). A sill under the PCB front edge, between the receptacle legs (`sillWidth` 7, 0 = none;
  `sillLength` 1 flat, then a 45 deg ramp down), stiffens that web and gives it a printable underside. The board
  slides in from the rear (rear end lifts over the bumps), then the putty strap fixes it (above).
- **Short tail** (2026-11-28): the body ends **0.5 behind the backstop bumps** (`tailLength` 0.5, was 12.5), at
  **Y 118.3** (d 31.7 from U7's outer face; was 106.3), 5.2 past the PCB rear edge. The front U6 bolt moved
  back to **Y 122** (`inletBoltY2`, shell and P7; was 118.5) so its insert keeps **1.6** to the cradle's rear face
  (the minimum; the pocket top stays 3.5 below the wire relief); the 2 bolts are **10** apart (Y 132 / 122). Rails,
  sill and backstop bumps are unchanged; the terminal block (d 19..26.5) keeps its
  screws open from above and its wire entries face the open rear end.
- Wires: straight back out of the channel's open rear end (Y 118.3), then on to the buck converter in front of it
  (Y <= 100: 18.3 of room, was 6.3). **No zip tie** (user, 2026-11-28: short run inside the
  closed box, nothing pulls on it): the tie tunnel is gone and the walls and rails run full height to the rear end
  (`tieWidth` 0 = none; a tieWidth > 0 brings back the X tunnel under the floor with its cut-down walls and ramp).
- Hardware: 2 **M3 x 10 button head (ISO 7380, hex)** up through plain 3.4 holes in U6 into 2 M3 x 5 x 4 heat-set
  inserts (4.2 x 6; 4 mm engaged); no countersink in U6.
- Print (no supports), **P7 (2026-12-07): on its back**, rear end (Y 115.4 face) on the bed, outer face on top: print
  height **34.6**, bed contact **240 mm2** -> brim, 8.40 cm3. print_check: flat roofs = the 2 flat-topped U6 insert
  teardrops (1.9 wide) and the counterbore floor over the bottom relief (11.4 x 1.4 bridge between the walls);
  45 deg slopes incl. the glue pockets' front faces; walls < 2.4: the pocket skins (1.3-1.8) and the 2.0 face rim.
  Supports-on (40 deg) flags only the 45 deg lip, the nose gable and the insert flats.
  Before 2026-12-07 (P7):
  print height **31.7** (was 43.7), bed contact **231 mm2** (17.1 x 20.7 U-shape: the rear section is the same
  channel prism, so shortening keeps it) -> use a brim. 8.46 cm3 (was 11.24). Down-facing surfaces: 45 deg slopes (shoulder taper, lip, nose
  roof gable, PCB stop wedges, sill ramp, teardrop peaks); the only flat roof is the PCB stop web (Y 148.5): an
  11.4-wide bridge between the channel walls with the sill under its middle, stepped over the receptacle window
  (above). Insert holes are horizontal teardrops (4.2 lower half, 45 deg peak).

## P1 encoder tray (2026-11-28)

Printed ASA tray for the PinSim's CY-822B zero-delay USB encoder, **epoxied to the inner face of the PinSim front
panel** (user, 2026-12-01: more room there than on the back panel; no screws, the front face is seen). `trayWall`
BACK puts it back on the back panel (the 2026-11-28 placement: board centre X 303, Z 53). Feature "P1 encoder
tray" in the Docking tab (source `encoder_tray.fs`, type `encoderTray`; see "Docking FS contents" below).

- Board (all parameters): 88 x 38 x 1.6, 4 holes 3.0 on an **80 x 30** rectangle (the only measured value), solder
  side 3 deep; full-size **USB-B** receptacle 12 wide x 11 tall x 16 deep on the board top at one short end
  (`usbWidth`, `usbHeight`, `usbDepth`, `usbOffset`, `usbOverhang`); plug overmold envelope 16 x 15 centred on the
  receptacle axis, 35 long beyond the board end (`plugWidth`, `plugHeight`, `plugRoom`). A mini-B / micro-B / USB-C
  board is only a parameter change.
- Tray frame = print orientation: bonding face = first layer. Base 3 thick, board + 4 margin: **96 x 46 overall**,
  rounded corners r 3.
- Standoffs: square 9 pedestals raising the board underside **5** above the base (solder side 2 clear), each with an
  **M3 heat-set insert hole 4.2 x 6** (wall 2.4) or, with `boardScrew` M2_5, a 2.2 pilot for an M2.5 self-tapping
  screw (if the board holes are under 3.2). Locating shoulders: 1.6 thick, 1.2 tall lips 0.3 outside the board edge,
  L-shaped at the far-end corners, long-edge only at the USB end. **Nothing stands in front of the receptacle**; the
  plug envelope bottom is 4.6 above the base and 2.5 beside the nearest lip.
- Wire management: none on the tray (`tieCount` 0; ties right next to the plugs don't help). The button harness is
  tied to stick-on / glue-on zip-tie mounts placed by hand along its run to the buttons. `tieCount` 1..6 still adds
  blocks (8.8 x 7, pitch 30, 4 x 2 tunnel) on an 8 mm strip along the -y long side (up when installed), making the
  base 96 x 54 (Z 30..84).
- `mountStyle`: **GLUE** (default: flat back, 5 open-ended glue grooves 2 wide x 0.6 deep, pitch 8, on the bonding
  face), WOOD_SCREW_FROM_TOP (base lengthened to 112: 2 x 4.0 holes with a 90 deg countersink to 7.5 on top, one on the
  far end's centre line, one at the USB end's corner away from the plug) or BOLT_FROM_BELOW (same holes 3.4 + M3 nut
  traps 5.7 AF x 2.6 in 10 dia bosses). The screw styles warn while the tray sits on the back panel.
- Placement (`trayWall`, `trayX`, `trayZ`, `trayAngle`): board centre **(X 303, Z 33)** on the front panel's inner
  face (Y -150.85); base X 255..351, **Z 10..56**, depth Y -150.85..-141.65. The front panel is 60 tall
  (`pinsimFrontH`, PinSim laser file) and the top panel rests on it, rising towards the back, so the tray keeps 4
  (`wallClearance`) below the front panel's top edge and 4 above S1 (6 thick). USB end faces -X; the cable runs
  along S1 to the cable hole in the back panel (X 241.3, Z 20.6). Depth into the PinSim from the bonding face: tray
  9.2, board top 9.6, **receptacle top 20.6, plug envelope 22.6** (Y -128.3). The top panel's nearest buttons hang
  ~62 mm (along the slope) behind its front edge (X 336), the others and the joystick ~80 (PinSim laser file), so
  their bodies stay well behind the plug envelope.
- Checks (warning on the feature): >= `wallClearance` 4 from the top (front panel top edge Z 60 on the front wall,
  top panel underside `pinsimTopInnerZ` 90 on the back wall), the bottom panel and the sides; on the back wall only,
  >= 5 (`flangeClearance`) from the T-nut flanges and >= 2 from the cable hole; insert wall, M3 vs hole size, solder clearance, plug clearance, plug / board vs tray.
- Hardware: 4 x M3 x 5 x 4 heat-set inserts + 4 x M3 x 6 button head (ISO 7380, hex) (or 4 x M2.5 x 6 hex / Torx self-tapping);
  5-min epoxy on the bonding face (one part per mix) (scuff the panel and the grooved face).
- Print: base down (bonding face on the bed), no supports: the only flat roofs are the glue grooves (2 wide).
  96 x 46 x 9.2.

## S1 PinSim bottom + P2 corner pieces (2026-11-28)

The PinSim has no bottom. Feature "PinSim bottom" in the Docking tab (source `pinsim_bottom.fs`, type
`pinsimBottom`); laser file `exports/build-b/pinsim_bottom.laser.svg` (generator `pinsim_bottom_svg.py`, same defaults).

- PinSim from its laser files (`Mini PinSim Mini (Laser Cut)`, 1/4" ply): the sides run the full depth with the
  front / back panels between them (tabs into the sides at mid-height only); **all wall bottom edges are straight
  (no tabs below Z 0)**. Inside: X 6.35..476.25, Y -150.85..-8 (front wall 6.35, back panel 6 as in the docking
  model). The files also hold 4 strips 6.35 x 50 (1/4" corner sticks); where they sit in Z is unknown.
- **S1**: laser-cut 6 MDF (`bottomThickness`, 6.35 works), **468.9 x 141.85** (X 6.85..475.75, Y -150.35..-8.5,
  0.5 clearance per side), underside flush with the wall edges (Z 0). Notches = piece footprints + 0.3: corners
  30.3 x 3.3 legs along both walls + a 7.8 square in the corner (corners only). **4 plain 3.4 holes, no
  countersinks**, no scored marks besides the labels. The SVG is drawn **as seen from below**: cut with the underside
  up.
- **Feet** (see "Feet: 4 screw-on rubber feet"): the PinSim's 2 front corners only, centred on S1's front screws
  (18.45, -138.75) and (464.15, -138.75), 18 face against S1. Each **M3 x 12 button head (ISO 7380, hex)** goes foot -> S1 -> P2 insert, so
  the foot replaces that corner's plain screw. The back corners have no feet: **M3 x 10 button head** straight into the
  insert (the PinSim's back sits 5 mm off the floor, the 1.65 head clears it).
  - Length check (Z from S1's underside): foot screw head on ~2 rubber -> tip Z 12 - 2 = **10**; back screw tip Z 10.
    Insert pocket Z 6..12 (`insertDepth` 6 above the panel), insert Z 6..10: **4 mm engaged** (>= 3). The pocket
    continues as a **3.4 through hole to the ledge top** (Z 12..13.5), so a longer screw just pokes out above the
    ledge (from M3 x 16 at the front / M3 x 14 at the back).
  - **Maximum screw length** (tip >= `minClearance` 2 from everything): above the corners the Docking model has
    nothing up to the PinSim top panel. Nearest bodies to the screw surface, horizontally: front corners: the tall
    P2's own gusset 2.5 (above the ledge; checked in the feature), the front / side walls 10.6, flippers 58; back
    corners: the #8-32 screw tip 8.9, the low T-nut 9.1, the walls 10.6. The limit is the top panel underside (not
    modelled: ~57.7 above the front corners, ~87.0 above the back ones, from `pinsimTopInnerZ` 90 at the back panel,
    parallel to the side walls' top edge). So **front: M3 up to ~55 through a foot (tip Z <= 55.7), back: up to
    ~85**. Any stock M3 x 16 / 20 / 25 / 30 is fine at all 4
    corners (M3 x 20: 4.5 above the ledge at the front, 6.5 at the back). Unmodelled: the 1/4" corner sticks (>= 6.6
    from the screw) and old ledge strips (~6 deep: >= 4.6) clear it; check for wiring along the walls.
  - Foot footprint vs the corner: the 18 face against S1 spans X 9.45..27.45, Y -147.75..-129.75 (**9.45..27.45
    from the outer faces**), 9.45 inside the outline. It covers the S1 corner notch and the bottom of the P2
    collar / skin (intended: once the 0.3 sand allowance is sanded flush, the foot bears partly straight on the glued
    piece; the REF foot overlaps the unsanded allowance by 1.65 mm3 in the model).
  - Feature parameters: `footBoxDiameter` 18 (face against S1), `footFloorDiameter` 15, `footThickness` 5,
    `footRubber` 2, `footScrewLength` 12, `backScrewLength` 10 (REF "REF foot" cones Z -5..0, 18 at Z 0). Warnings:
    < 3 mm in the insert, screw tip within `minClearance` of the top panel underside or (from S1's top to the tip,
    M3 major diameter) of any body other than S1 / P2 (T-nuts, #8-32 screws, P1, REF walls, flippers), button
    head taller than the recess, foot past the outer faces.
- **P2 corner pieces** (x4, 4 shapes; 2026-11-28): **2 tall front pieces** (front L / front R, a mirror pair) and
  **2 short back pieces** (back L / back R, a mirror pair). The PinSim + unit pair stands on the 2 front corners
  (foot -> S1 -> P2 ledge + collar bottom -> epoxy -> walls), so the front pieces carry all the PinSim's weight
  (and a kid sitting on it); the back pieces only hold S1 up.
  - Common: collar 3 thick along both walls, 30 long, from Z -0.3 (`sandAllowance` 0.3 below the wall edges);
    ledge 24 x 24, Z 6..13.5, which the panel's top face bears against; **corner relief** = 7.5 square pocket
    (`cornerRelief`, for an existing 1/4" corner strip running vertically in the corner) from Z 2 (`cornerSkin`:
    the bottom stays closed into the corner) up through the whole piece, its far wall along the side wall widened
    by a 45 deg ramp so the piece prints without supports, and **capped at u + v = 15** (2 x `cornerRelief`, 45 deg
    in print) on all 4 pieces, so the ramp never meets the ledge underside in a free edge.
  - **Back pieces**: collars up to the ledge top, Z 13.5 (2.0 under the low T-nut flanges). **Capped relief since
    2026-11-28** (as on the front pieces, no gusset: above the ledge there is nothing to hold up): the uncapped ramp
    met the ledge underside (Z 6) at v 11.5 in a 4.5 mm edge printed over air (print_check: free overhang
    perimeter at print z 11.6, plus a 0.9 tongue). With the cap the relief's top edge there is the 45 deg diagonal,
    with only a 0.5 mm flat stub next to the side-wall collar.
  - **Front pieces: both collar legs up to Z 28** (`frontCollarTop`, above Z 0 = S1 underside / wall bottoms).
    Above the ledge, the side-wall leg prints on a **diagonal gusset** (inner face at u + v = 2 x 7.5 + 2.5 x
    sqrt(2) = 18.54 from the inner corner, Z 6..28; `gussetWall` 2.5), and the relief's far wall is **capped at
    u + v = 15** (45 deg in print), so the relief stays a full-height pocket (>= the 7.5 square everywhere) without
    eating the side-wall leg. The gusset's inner face is 2.5 from a long screw's surface above the ledge (feature
    warning below `minClearance`). The front pieces were checked against everything in the Docking model: flipper
    bodies 42.7, nothing else within 100; collar tops 26.7 below the PinSim top panel underside at the front wall
    (Z 54.7; feature warning below `minClearance`). No old ledge strips sit on the front / side walls near the front
    corners (user, 2026-11-28).
  - **Glue area per front corner** (collar faces against the front + side walls, minus the relief): **1141 mm2**
    (654 on the front wall + 487 on the side wall), was **589** (328 + 262) with the 13.5 pieces: x 1.94. The back
    pieces have **598** (328 + 270; the cap gives the side-wall leg back 8 mm2). The bonding faces are flat (no glue
    grooves).
  - **Insert** on the diagonal, **`cornerInsertOffset` 12.1 from both inner wall faces** (2026-11-28; 15.75 = the
    ledge middle originally, then 11.2): 18.45 from the side / front outer faces, 18.1 from the back panel's outer
    face. The lever from the foot to the glued collar faces is **12.1** (11.2 before, 15.75 originally).
  - Stepped hole (horizontal teardrops in print, peak away from the front / back wall): **insert pocket 4.2 x 6** from
    the ledge underside (Z 6..12), then a **3.4 clearance hole through the ledge top** (Z 12..13.5); the 0.4 step is
    the shoulder that stops the insert being pushed through while heat-setting (`MIN_INSERT_SHOULDER` 1.0 of
    clearance hole).
  - **Insert wall** to the corner relief: **4.41 on all 4 pieces** (back pieces 2.5 before their cap): the capped
    relief's nearest point is its corner (7.5, 7.5), sqrt(2) x 4.6 - 2.1 (4.81 around the 3.4 section; ledge edge
    9.8; mesh sections 4.41 / 4.81). Feature checks: warning below `TARGET_INSERT_WALL` 2.4, **error below
    `MIN_PIECE_WALL` 1.6** (hard minimum). 2.4 needs s >= 10.7, so the S1 web governs now (s >= 11.12).
  - **S1 web >= 3** (`MIN_PANEL_WEB`, laser-cut MDF, feature warning) between the 3.4 hole and the notch (7.8
    square + 3.3 legs): sqrt(2) x (12.1 - 7.8) - 1.7 = **4.38** (legs 7.1; was 3.11 at 11.2).
  - Screws at (18.45, -138.75) (464.15, -138.75) (18.45, -20.1) (464.15, -20.1).
- **Corners only** (user, 2026-11-28): no mid-span clips. If the long edges rattle, put thin foam tape on S1's long
  edges. (`edgeClips` still exists, off by default: 24 x 16 clips at X 241.3 front / X 180 back, with edge notches;
  `HAS_EDGE_CLIPS` in the SVG generator.)
- Clearances (checked in the feature and on the exported meshes): back corner tops (Z 13.5) **2.0 below the low T-nut
  flanges** (flange bottom Z 15.5, X 16.8..35.8 / 446.8..465.8; 1.65 with a 6.35 panel; warning below
  `flangeClearance` 1.5); flipper bodies (34 x 45 envelope at Y -61.95, Z 37.84) 42.7 from the tall front pieces; cable hole and P1
  (attribute `pinsimKeepout`) >= `minClearance` 2.
- Hardware: 2 x M3 x 12 button head (ISO 7380, hex) through the front feet, 2 x M3 x 10 button head (hex) at the
  back corners, 4 x M3 x 5 x 4 heat-set inserts, 2 screw-on rubber feet, 5-min epoxy (one piece per mix). No countersunk screws.
- Print (ASA, no supports): all 4 pieces **on the face that glues to the front / back panel**, the tall legs
  included (the side-wall leg stands on the gusset; the relief's roof is the 45 deg cap): 45 deg slopes only (ramp
  or cap and the two teardrop peaks), no flat roofs. STLs in `exports/build-b/`: `P2FL_corner_front`,
  `P2FR_corner_front`, `P2BL_corner_back`, `P2BR_corner_back` (installed position) and each `_print.stl`.
  - Front: 30 x 28.3 x 30 tall, 654 mm2 on the bed, 7.21 cm3.
  - Back: 30 x 13.8 x 30 tall, 328 mm2 on the bed, 4.82 cm3 (4.58 before the cap).
  - Thinnest walls (print_check): 2.2 bottom skin; 1.2 slivers beside the teardrop tips / shoulder step (backed by
    the ledge). Insert walls 4.4. The back pieces' 0.9 tongue and free edge are gone with the cap: supports-off
    pass clean; the supports-on pass only rests a 2.1 x 0.5 contact on the 0.5 mm stub beside the collar (z 11.6).
- Before gluing: any existing corner strip must end >= 2 mm above the wall's bottom edge (trim it if not); trim the
  old thin ledge strips (~3 x 6) back ~30 mm from each corner wherever they sit below Z 14 (back corners) / Z 29
  (front corners; the user found none there).
- Install:
  1. Lay the PinSim on its back panel on a towel, open bottom towards you (not upside down: stick and buttons).
  2. Glue each corner piece into its corner with epoxy (the tall pieces at the front, L / R as named), pressing both collar faces against the walls (the relief
     clears the corner strip / glue fillets). Make the collar bottom flush with the wall edges with a small flat
     scrap held across the edges, or leave it ~0.3 proud and sand it flush after curing. Tape it while it cures.
  3. After full cure: insert the heat-set inserts if not done before (from the ledge underside), fit S1 into the
     notches, screw it on from below: M3 x 10 at the back corners, M3 x 12 through a foot at each front corner.
     The pieces stay glued when S1 is removed.

### Docking FS contents

The "Docking FS" Feature Studio holds **docking.fs + encoder_tray.fs + pinsim_bottom.fs concatenated** (only
docking.fs has the FeatureScript header; the other two reuse its helpers and must be appended in that order).
