# Build B (GameKid 2000) — screen + PC unit for the Mini PinSim Mini — parts list

Draft 2026-11-26 (replaces the earlier "small cabinet" list). The unit docks behind the user's existing PinSim
controller box (482.6 x 155.2, front 60, back 98.3). Preset `BUILD_B_UNIT` in `concept_render.py`; render with
`docked_scene(PINSIM, BUILD_B_UNIT)`.

Unit: **482.6 W x 150 D x 267.4 H mm**, 5.16 mm sheet (PureBond 1/4" maple ply, 0.203"; model pass 2026-11-30, see the spec).
- Front face 98.3 tall (= PinSim back), so the PinSim top runs into the screen face; 2 mm gap between the boxes.
- Screen face 180 mm at 20 deg from vertical. No hood, no bumpers. Handholds low in the sides.

Coordinates (unit): x across (0 = left outer face), y from the unit's front face backwards, z up from the bottom.
Panel coordinates (u, v): u = x, v = distance along the panel from its lower / front edge.

Construction:
- **Glued, finger-jointed shell**: sides, front, screen face, top, bottom.
- **Removable back** on hardwood cleats: 8 x #6 x 5/8" Torx (T15) flat head wood screws, plus a fabric pull tab at the bottom edge. With only 150 mm of depth, the back opening reaches everything.
- Nothing screws into an MDF edge; every component sits in a printed holder bolted through a panel face.

## Laser-cut panels (1/4 in maple plywood, measured 5.1 thick, 12 x 19 in boards, no passthrough)

19 in = 482.6 mm: the full-width panels use the board's whole length, with the tab ends at its factory edges (same
as the PinSim). Cut area ~495 x 279. The design has no end margin there, so line the drawing up with the factory
ends carefully in the Glowforge camera view (the shelf work leaves 2 mm for camera alignment).

| # | Panel | Size (mm, incl. tabs) | Cut features | Engrave | Step |
|---|---|---|---|---|---|
| U1 | Side, left | 150 x 267.4 profile: (0,0) (150,0) (150,267.4) (61.6,267.4) (0,98.3) in (y, z) | fingers on the front / screen / top / bottom edges; back edge plain (cleat inside); **handhold slot 90 x 36** (rounded ends, R18) centred **y 80, z 62** (y 35-125, z 44-80); **round its top (bearing) edge on the outer face by hand, ~R2-3**, and seal it (the laser cuts it square); 4 x 3.4 holes for the P10 cup at (y, z) (37, 34) (123, 34) (37, 101) (123, 101), countersunk on the outer face | **scored** frame line 15 in from the outer edges (r 6 corners); inside it, **engraved** triangles (15 mm, 5 web) graded front to back (full size at the front, gone at the back), running up to the score, the handhold slot and the countersinks (`laser_boards.py` `SIDE_*`) | 7 |
| U2 | Side, right | mirror of U1 | same | mirrored | 7 |
| U3 | Front (hidden behind the PinSim) | 482.6 x 98.3 | fingers (bottom edge: 15 x 32.17 with U6, the middle one, x 225.2-257.4, is U3's so U3 runs down to z 0 under the cable opening: 8.1 of wood below it); 4 joint-screw holes **6.8** at (u, v) (100, 69.25) (382.6, 69.25) (26.3, 25) (456.3, 25) for the #8-32 PinSim screws (wide enough for the T-nut barrel tips, ~0.9 into U3: the PinSim is 5.1 board, not the 6.35 of its files); PinSim cable opening **25 dia** at (u, v) (241.3, 20.6), on the PinSim's 21 mm cable hole | none | 7 (dry), 9 |
| U4 | Screen face | 482.6 x 180 | fingers; screen window 224 x 127 centred u 241.3, v 95; 2 plain speaker cutouts (stadium 52.3 x 64.1) centred u 67.4 / 415.2, v 98.4 (the grilles are part of P4L / P4R); front I/O plate opening 70 x 34 centred u 67.4, v 27 (left, under the left grille) | "GameKid 2000" wordmark under the screen (as the back logo, no tagline): 133.5 x 14, centred under the window (v 15.75), ~9 of wood above and below (`laser_boards.py` `U4_LOGO_*`) | 5 (bench), 7 (dry), 9 |
| U5 | Top | 482.6 x 88.4 | fingers | optional | 7 |
| U6 | Bottom | 482.6 x 150 | fingers (front edge: 15 x 32.17 with U3, U6 owns both ends); plain M3 holes 3.4 for the holders (P5 x 4, P6) and P7 (x 2, at (x, y) (435, 132) (435, 122)): **M3 x 10 button heads (hex) from below, no countersinks** (heads clear the floor by >= 3.35 on the 5 mm feet); 2 slots for the buck converter ears (y 75); **2 foot bolt holes 3.4 at (x, y) (22, 125) (460.6, 125)** for the back-corner screw-on feet (M3 x 12 button head, washer + nut inside) | none | 6 (bench), 7 |
| U7 | Back (removable) | 470.6 x 255.4 (inset inside the shell, against cleats) | 19 x 17 hole for the P7 inlet nose (lower right seen from inside, x 425.5-444.5, z 12.5-29.5; slides off the nose); **pull tab notch 22 x 1.5 in the bottom edge** (x 230.3-252.3) for a fabric ribbon glued to the inside face; intake vents low, exhaust vents high (graded triangle tiling, 3.5 mm webs); 8 screw holes 4.0 along the edges into the cleats, countersunk outside by hand to 7.2 (82 deg bit) for #6 Torx flat heads | logo between the vent bands: "GameKid 2000" (heavy sans, number in italics) with triple pinstripes and a "HOME ARCADE SYSTEM" tagline; "20V" above the USB-C inlet (mockup: `art/back_panel.py`, `onshape/renders/gamekid_2000_back_logo.png`) | 8 (spacer), 18 |
| U8 | Test coupon | offcut | finger joint, insert holes, slot fits | — | 1 |
| S1 | PinSim bottom (inside the PinSim's walls, not part of the unit) | 468.9 x 141.85 | 4 corner notches around the P2 pieces (+0.3); 4 plain 3.4 holes (no countersinks) on the corner diagonals, 18.45 from the side / front outer faces (12.1 from the inner faces; 4.38 of MDF to the notches, >= 3): the 2 front ones take the screw-on feet (M3 x 12 button head through the foot into P2; 18 face against S1), the 2 back ones M3 x 10 button head; laser file `exports/build-b/pinsim_bottom.laser.svg`, drawn from below (cut underside up) | labels only | 4 |

Board plan (5 boards, 2026-12-03; files `exports/build-b/boards/board*.laser.svg` from `onshape/laser_boards.py`, which
sections the Shell STEP `exports/build-b/shell.step`; preview `boards/boards_preview.png`):
- board 1: U7 (engraved logo + 20V);
- board 2: U4 (engraved wordmark under the screen) + U5 (180.7 + 4 + 89.2 = 273.9 of the 279 cut depth, kerf included);
- board 3: U6 + U3 (150.2 + 4 + 96.4);
- board 4: U1 + U2 side by side (scored frame + engraved triangles);
- W1: cut on its own (`w1_carrier_plate.laser.svg`) from another, plainer plywood: it is hidden. Measure it: over 6.0, use M3 x 12 instead of M3 x 10 for the 12 screws through W1 (4 carrier, 4 P13, 4 P14 countersunk). Test-cut a 3.4 hole on a scrap first: new settings, and its kerf may differ from 0.75 (drill undersized holes to 3.4);
- board 5: U8 fit coupon (slot comb + 3-finger corner pair, under S1) **cut first** (cut only the coupon, the rest
  later) + S1 (468.9 x 141.85).
All panels drawn from outside (cut outer face up). Glowforge cut settings (measured 2026-11-30 on this machine, see ~/dev/3d/laser-calibration): **140 speed / Full power / 2 passes, autofocus**; the Proofgrade preset does not cut through. The sheet measures **5.1** (sold as 0.203 in); the effective kerf is **0.75** (a slot drawn 4.35 holds the board snugly). U1-U7 and W1 are kerf-compensated for 0.75 (outlines grow and holes shrink by 0.375); S1 is nominal. The model keeps t = 5.16, so the sockets leave 0.06 of play on the 5.1 board. Score lines come out ~0.4 wide. Re-cut the comb if the machine is serviced or the settings change.

## Other wood

| # | Part | Size (mm) | Notes | Step |
|---|---|---|---|---|
| W1 | Screen carrier plate | **281.6 x 157**, outer corners R6 (also the two left by the I/O notch), plywood ~5-6.4 mm (modelled 5.16; a plainer sheet, cut on its own; if it measures over 6.0, use M3 x 12 instead of M3 x 10 for the 12 screws through W1 (4 carrier, 4 P13, 4 P14 countersunk)), **laser-cut** (`exports/build-b/w1_carrier_plate.laser.svg`, cut front face up) | narrow plate over P13 (u 100.5-382.1, v 15-172; ends flush with the carrier arms' outer faces); bolted to the carrier arms of P4L / P4R with 4 x M3 x 10 button head; presses the screen stack; carries P14 (driver board). Cutouts: ribbon slot, lower-left corner notch (I/O area); holes: 4 x 3.4 (carrier bolts), 4 x 3.4 (P13), 4 x 3.4 (P14, countersunk on the front face by hand), 9 (backlight lead). Also the gluing jig for P4L / P4R | 5 (jig), 13 |
| W2 | Cleats | 12 x 12 hardwood, ~1.6 m | back opening perimeter: **top in 2 pieces**: x 6-214.3 (208.3), 278.3-476.6 (198.3), the 64 mm gap behind the NFC reader so a driver reaches its top screws; sides 2 x 233.1, **bottom in 3 pieces**: x 5.2-226.3 (221.1), 256.3-425.5 (169.2), 444.5-477.4 (32.9); the 30 mm gap is behind the pull tab ribbon, P7 sits in the other one. (W1 is carried by the arms of the P4L / P4R speaker mounts, no carrier cleats) | 8 |

## 3D-printed parts

Every distinct printed shape has its own ID, debossed on a hidden face and leading its file name: mirror pairs end in
L / R (P8L / P8R), other parts of one family get a letter (P5a / P5b / P5c), P2 adds F / B for front / back. Numbers
follow the assembly order (renumbered 2026-12-01; old -> new table in the spec's "Part labels"; the 2026-12-02 change: the cable clips P6a / P6b dropped, P7-P16 renumbered P6-P15). P15 (the docking spacers) is too small to mark, and P16 (the cartridges) has no hidden face.

| # | Part | Qty | Material | Notes | Step |
|---|---|---|---|---|---|
| P1 | Encoder tray | 1 | ASA | holds the PinSim's CY-822B USB encoder board (88 x 38, holes 80 x 30); **epoxied** to the inside of the PinSim front panel, board centre (x 303, z 33), USB-B end towards -x (cable along the floor to the back hole); 4 M3 inserts + 4 M3 x 6 button head screws (ISO 7380, hex), no zip-tie blocks (harness tied to stick-on mounts along its run); 96 x 46 x 9.2, print base down | 4 |
| P2FL / P2FR / P2BL / P2BR | PinSim corner pieces: 2 tall front + 2 short back | 4 (2 + 2) | ASA | epoxied into the PinSim's 4 bottom corners; 4 shapes: `P2FL_corner_front` / `_front_R` (mirror pair, collars Z -0.3..28 with a diagonal gusset, 1141 mm2 of glue face each: they carry the PinSim's weight through the feet) and `P2BL_corner_back` / `_back_R` (mirror pair, Z -0.3..13.5, under the T-nut flanges); their ledges hold S1, 1 M3 insert each, 12.1 from both inner wall faces (corner relief capped at 45 deg on all 4: insert wall 4.4; insert pocket 4.2 x 6 from below, then a 3.4 hole through the ledge top: longer screws poke through, up to ~M3 x 55 front / x 85 back): M3 x 12 button head through a rubber foot at the front, M3 x 10 button head at the back (from below); print on the face that glues to the front / back panel | 4 |
| P3 | Front I/O plate | 1 | ASA | **v2, built 2026-11-30** (spec "P3 v2" / "Model pass 2026-11-30"): opening 87 x 35 at (u 64, v 27.5) with a half circle R 17.5 round the knob and r 6 corners; knob / pot u 38, jack u 68.5, USB u 90.5 (all v 27.5); flush plug + 3 mm flange, **glued in** (CA/epoxy on the flange), crush ribs; 8.2 thick. Recessed (0.6) volume ring (rounded ends, 315 deg, gap at the top) + OFF (4 mm, M+ Rounded ExtraBold) + headphone icon above the jack: **filament change at Z 7.6 (layer 39)**. Amp board runs right behind it (PCB below the shaft), keyed by the pocket. Pot web **1.4**, one flat roof (no board relief since 2026-12-01): the P11 spacer ring on the bushing holds the board edge off the web. Snap-in USB 3.0 socket measured 2026-12-08: cutout 26 x 12.2 (clips squeezed 25.5, body 11.5, its teeth 12.7 bite 0.25 per side) in a 1.4 web (clip tips 1.2 behind the 28 x ~18.8 frame: slight preload), 1.5 clip room each side behind it; the frame sits on the face | 5 |
| P4L / P4R | Speaker mounts with built-in grilles | 1 + 1 (mirrored: both speakers wires down) | ASA | Grille = the first 10 layers on the speaker's face: up/down triangles (side 6.5, webs 0.85, all the same size, 48% open, mirror-symmetric) over the cone recess (26.5 x 38.3, centred 3.4 above the hole pattern); a ~47 deg filleted funnel up to a ridge (51.7 x 63.5, 0.3 gap per side like P3) that sits in the U4 cutout 0.2 under the face and **locates P4** (no pins), centred by 4 hidden crush ribs; 10 mm glue lip round it (1 x 0.5 moat at the ridge + radial open-ended grooves 2 x 0.5): glue on the lip only. 4 M3 inserts for the speaker (24 x 64, around v 101.8; wires down); 2 W1 carrier arms (12 wide, shortest route to the body, R 3 roots) ending in Ø12 pads with an M3 insert each at v 70.4 / 126.4. 81 x 83.5 x 14 in print, back (grille) face down, no supports | 5 |
| P5a / P5b / P5c | Mini PC cradle | 1 | ASA | Beelink (measured 102.5 x 115.4 x 39.9) lying flat on U6 under the screen (z 10-49.9 on the rails; y 15-130.4), port faces turned left/right with ~50 mm plug room each side; clamp bar P5c over the top (printed on its side; modelled in `onshape/p5c_clamp_bar.py`, build123d, since 2026-12-11): front end bolted into the P5a tower (M3 x 10 button head into its insert), back leg standing on the back bottom cleat with an **open screw pad** beside the bar (+X side, 3 thick, 11 x 15 on the cleat top): one wood screw straight down through the pad's 3.4 hole at (x, y) (180.25, 138.84) into the cleat, head in plain view (#4 x 5/8" Torx pan head, or a hex-socket self-tapper M3 x 8 or longer with an M3 washer; no bore, any head fits). 1 mm is left between the PC top and the bar for a **self-adhesive felt strip, ~2 thick** (1.5-3), stuck under the bar. Corner arms 12 tall on the port faces, past the PC's R ~3 corners: 12 onto the front face (power button side, -X) at both ends; on the back face (+X) 6.5 at P5a (stops short of the lower USB plug) and 12 at P5b (passes under the DC jack). The back face's USB end goes to the front (P5a) 4 x M3 x 10 button head up through U6: 2 into inserts (front), 2 into nuts (back rail; tip flush with the PC's underside, no longer) | 6 (cradles), 14 (clamp bar) |
| P6 | Cable anchor | 1 | ASA | C clip for the PinSim cable, in line with the PC's lower back USB port just past the plug's end (X 250..268, Y 31, ring at Z 19.5, on a pedestal): the cable comes through the U3 opening, over the plug in the PC's lower back USB port, round a ~15 mm radius loop to the right of the plug (X ~241-280, Y ~31-65), then straight back through P6 into that port; 2 M3 x 10 button heads up through U6 into inserts | 6 |
| P7 | USB-C inlet sleeve | 1 | ASA | bolted to U6 at the back (2 M3 x 10 button head, hex, from below); a closed sleeve that the PD trigger board slides into from the rear, socket first: the PCB edges in a slot through the nose (on 0.5 ledges, a sill hides the underside), the socket under the tunnel roof, rails just over the DIP switch (hold-down; its front face is the forward stop); a 1.75 mm filament cross pin behind the PCB is the rear stop, and hot glue fills the open rear bay around the terminal block. Its nose passes through U7's hole (0.3 clearance per side), the PCB edge flush with U7's outer face; it sits in the bottom cleat gap (the cleats stop U7). 18.4 x 24 x 33.4, prints 33.4 tall standing on its nose face (211 mm2, brim). Modelled in `onshape/p7_inlet.py` (build123d, not Onshape), labelled on its rear face. Wires go straight to the buck, nothing to unplug when U7 comes off | 6 |
| P8L / P8R / P8C | U3/U4 seam + bolt blocks | 3 (L, R, centre: 3 files) | ASA | 160 deg inside-corner blocks behind the U3/U4 butt joint (legs 12 up U4, 8 thick), so U4's lower edge can't flex or open a gap under the screen; **epoxied to U3 and U4**. Centre block X 216.3-266.3 (14 down U3). Bolt blocks L / R centred on the high PinSim joint bolts (X 100 / 382.6, 50 long), their U3 leg down to Z 58.25 with a 4.6 teardrop hole: the high #8-32 screw (1") and its fender washer bear on the block, which clamps it to U3 and spreads the joint load. The L block has no U4 leg for X < 108.5 (P3's flange). No holes or countersinks in U3 for them. Print standing on the +X end (as exported), no supports | 9 |
| P9 | Mitre glue blocks | 4 | ASA | 110 deg inside-corner blocks for the U4/U5 mitre (table-saw bevel 35 deg) | 9 |
| P10 | Handhold cups | 2 (one model: the cup is symmetric front / back, so the right one is the left one turned 180 deg about the vertical) | ASA | close the side slots inside; 4 M3 countersunk from outside into inserts; for the 90 x 36 slot: finger room **30** deep (cup 33 behind the panel, X 6-39) with R15 corners and an R14.5 scoop at the closed end, hook room 12 above the slot top; mouth flush with the slot (+0.2), 1 mm land, R3 fillet, then a 45 deg flare into the cavity, R6 fillet where it meets the walls / end scoop (hook side: smooth peak 12 above the slot top, 16.5 deep); 2 mm rim + one 11 mm lobe per insert on the panel face; printed on their back (closed end on the bed, 102 x 78 x 33) with 45 deg supports under the rim and lobes; 70.5 cm3 | 10 |
| P11 | Pot spacer ring | 1 | ASA | 11.0 OD x 7.4 ID x 0.8 (4 layers) on the pot's M7 bushing, between the shoulder and P3's web: holds the amp board's front edge and the pot-frame tab (~0.5 proud of the shoulder) 0.3 off the web, so P3 needs no relief slot. Its edge stays ~0.5 inside the metal lip (~6 from the axis). `onshape/pot_spacer.py --od-mm`; prints flat, no label (too small) | 12 |
| P12 | Volume knob | 1 | ASA, 2 colours | 18 mm 8-lobe flower knob with a raised teardrop pointer, 15.4 tall; press-fit on the pot's 6 mm 18-tooth knurled shaft (bore **6.0**, chosen 2026-11-30 from the coupon: 6.0 presses on firmly, 5.9 only with strong pressure; `onshape/knob.py --bore-mm`), its skirt covers the 10 AF nut with the underside 1 mm off P3. Print on its underside, no supports; **filament change at Z 14.4 (layer 73)** for the pointer | 12 |
| P13 | Screen retainer frame | 1 | ASA | pocket for the 235 x 143 x ~4.5 panel (+0.5), ribbon slot in the bottom edge (slightly left of centre), notch at the bottom-right corner for the backlight wires; foam between panel and face board | 13 |
| P14 | Driver board + OSD keypad mount | 1 | ASA | on the lower part of the carrier plate, behind the ribbon exit (~110 mm free depth there); H-shaped base (rails + 10 mm crossbar + 13 mm top bar, open at the bottom for the ribbon), keypad strip on the right (the keypad's 2 holes are on one line, so it fits either way round: plug side towards the board (as modelled; checked on the real build 2026-12-03), its lead straight into the board's socket); 6 standoffs at the measured holes of the 90.4 x 66.4 board and the 76.1 x 16.3 keypad, the 4 outer ones (keypad pair, board's right pair) also take the W1 bolts in an insert at their W1 end; driver board components face the back (solder side to W1); 122.7 x 82.1 x 14 | 13 (on W1, bench) |
| P15 | Docking spacers | 4 | ASA | 2 mm washers in the gap between U3 and the PinSim back, one per #8-32 joint screw (rigid bolted joint, replaces the hooks) | 17 |
| P16 | NFC cartridges (Super Famicom style) | 3 (one per kid) | ASA | 1.12x a Super Famicom cartridge across and up (143.4 x 98.6), true 20 thickness; the side bands' lines run all round at 0.5 deep; the back's middle band is ribbed, and (upright) it has the logo and label panels of P16b; a Ø25 NFC sticker sits 2 under the flat back, its centre 21 above the insertion end (facing the reader's antenna when the cartridge is 50 into the slot). Two print poses, the user picks one: flat back down (sticker dropped flat into its pocket at the pause, Z 2.4) or upright on the insertion end (prettier front; sticker dropped on edge into a 1 mm slot at the pause, Z 35.0). No part number: every face shows. Paper front label not made yet. `cartridge/p16_cartridge.py` | 19 (retrofit) |
| P16a / P16b | NFC cartridge, resin version: shell + back cover | 3 + 3 | tough (ABS-like) resin | the same outside as P16 with every edge rounded (no print chamfers), in two parts (`cartridge/p16_resin.py`). P16a: hollow shell, 2 walls, open at the back, no drain holes needed; the block behind the lock groove has its edges and inside corners rounded 1.5 (easy to clean). P16b: 2 thick cover with round corners (r 4.85), flush in a recess in the back on a 1.5 ledge (0.15 gap round it); the sticker goes in a Ø26 x 0.4 pocket on its inner face before closing. The back's middle band (between the side bands' lines) is ribbed across its whole height (0.5 grooves, 0.4 deep, 1.64 pitch), with two 0.6 deep panels, each inside a 0.45 ledge level with the grooves, where the ribs stop (as on the reference model): the GameKid 2000 wordmark and "MADE IN GIBSONIA" standing in the top one, flush with the ribs (52.4 x 20.4; the FDM P16 has them smaller and 0.4 tall), a flat label panel near the insertion end (83.8 x 34.1, r 3: take an 82.5 x 33 sticker, r 2.5). Fixed with UV resin / CA on the ledge, or with 4 x M3 x 8 socket head (ISO 4762, hex) + 2 M3 hex nuts (ISO 4032) (removable: the sticker can be changed). The cover has a plain Ø9.4 boss in each corner (0.5 chamfer on top), in pockets at the top of Ø15.4 bosses in P16a: 1 clear round each boss and 0.4 over its top, so that resin left there doesn't hold the cover off. Top corners: the screws go in from the back, heads 0.2 under the back in Ø6.8 counterbores, through the cover's bosses into Ø2.6 pilots in P16a (print ~2.5, the M3 tap drill: tap them M3, or drive the screws straight in), 5.8 engaged. Bottom corners (as on the real cartridge): the screws go in from the front, heads 1 under the front in Ø6.8 counterbores, through P16a into the nuts, which go in from the back down a Ø6.8 hole into a 5.7 hex pocket (push a nut in with a hex key and turn the screw until it drops into its hex). Ribs on the cover's inner face keep it flat (1.2 wide, 2 tall, 0.3 clear of the shell): a frame inside the ledge, a collar round each boss, a ring round the sticker pocket (1 clear of it) and a triangular grid (28 sides) between them. 9 Ø6 posts (symmetric: 4 on the first grid row, 5 on the second) hang from P16a's front wall onto Ø7.6 pads on grid nodes, 0.3 short of them, so the shell holds the cover's middle too; when gluing, a drop of resin on each post tip. Print the cover ribs toward the plate, tilted, so the supports land on the rib tops. 75 + 26 cm3 of resin per cartridge. Labels debossed inside (P16a on the front wall's inner face, P16b on the cover's inner face) | 19 (retrofit) |
| P17 | Cartridge slot pocket | 1 | ASA | bezel + sleeve + reader mount in one piece, dropped into the hand-cut slot in U5 from above and **epoxied**: the 4 mm bezel overlaps the nominal slot by 8 (the cut edges may wander ~3); under it a dry flat rim at the outer edge and a recessed, grooved glue band inside it, so excess epoxy goes into the hole, never onto the panel. Fits P16 in either print pose (0.6 clear, 2.5 lead-in). The NFC reader (bare board, acrylic covers removed; measured 2026-12-17: 53 x 38, holes 47 x 32 apart, antenna loop 2..41 from the far end) screws onto 4 Ø5 x 3 posts on the sleeve's back wall (M2 pilots 1.6 x 4 deep, teardrop), flat back toward the cartridge: it reads through its back at up to ~25 mm, the sticker is ~7 away. Prints bezel down | 19 (retrofit) |
| P18 | Ground-loop isolator tray | 1 | ASA | holds the stereo 600:600 audio isolator board (45 x 30, holes 36 x 23, measured 2026-12-15) between the headphone jack and the amp input; **epoxied** to U1's inner face right above the handhold cup, next to the amp; 49 x 34 x 3 base with 6 glue grooves (2 x 0.6) on the back, 4 standoffs (board 5 above the base for the ~3.5 mm leads), 4 M3 inserts + 4 M3 x 6 button head screws (ISO 7380, hex); both short ends open for the screw terminals; 49 x 34 x 8, print base down. Print `P18_hole_coupon` first: the board must drop onto its 4 pins | 20 (retrofit) |
| P19 | Stick sensor bridge | 1 | ASA | analog conversion of the PinSim's JLF-style stick, printed back face down. Legs: a straight bar along the ear-to-ear line to a tower standing on each ear (the housing's two ears are 65 apart, Ø4.5 holes, one M3 heat-set insert pressed into each; each ear is a Ø10.4 round boss). Each tower is Ø9, 0.7 off the screw axis toward the switch board side, with a flat 4.2 from the axis on the shaft side: it reaches 3.8 from the axis on the latch side (the gate's clear latch tab starts ~4.5 from it, measured from the user's photo), 5.2 on the switch board side (boards ~7.4 away), and stays 0.7 clear of the gate's edge toward the shaft. The pegs and D sockets locate P19; the towers' screws only hold it on, so their holes are loose. The towers end 18 past P19's top face (the face against the clear plate), the depth of the nearer ear below the clear plate (measured 2026-12-16; the other ear is ~19, and its screw pulls P19 down over the 1 mm gap). An M3 x 40 socket head (hex) goes up through the solid tower from the back face: its head sits on the back face, the shank runs in a loose Ø4.2 hole (±0.4 of play, so the screw never fights the pegs), and the tip goes 4.5 into the nearer ear's insert (3.5 into the other before it pulls the gap shut). Sensor: the Adafruit 4366 TLV493D board (25.4 x 17.8) sits chip side against the back face of a Ø40 base plate, its parts in a plus-shaped window (8.5 x 25.6 and 18.8 x 16.1, checked against the board's Eagle layout either way round), held by 4 M2.5 x 10 thread-forming screws (hex or Torx; steel is fine: the shanks stay at least ~3 mm from the magnet even at full throw toward a screw, and they are fixed to the chip, so the field shift they add is repeatable and calibration takes it out) with 5 mm spacers under the heads, into Ø2.3 pilots in the 3.5 thick plate (inside r 13.5 the plate is 3.5 so the magnet clears it by ~2; the pilots stop at the plate's top face and the screw tips 0.1 below it). Chip about 4 below a 6 x 3 N52 axial disc magnet epoxied on the shaft's screw head (the head's top is 9.4 above the clear plate; ~67 mT at the chip, well inside its ±130 mT range). Round restriction: the gate's walls lean 0.17 mm per mm (the stick's lean at full throw, measured from photos: 9.6° each way), so the stick lies flat on them on the axes. P19 continues that as a cone: inside r 9.5 at the gate surface (opening 19, confirmed by the fit tests), opening 0.18 mm per mm toward the board (0.01 steeper than the stick, so it touches along a line with at most 0.07 mm gap at the actuator's end), 2.5 thick, flaring out at 45° to r 13.5 at the plate under z 5.5 to clear the board's window. Four corner keys rise from its top into the gate's square corners, inner and outer faces following the walls' 0.17 (0.1 clear of the walls, trimmed 22° from the axes; their outer corners rounded at 4.3 for the gate's ~4 mm corner radius): the stick touches them along the full gate height on the diagonals, so the load goes into the gate. Fit tests (top 11 mm, 18.75 / 19 / 19.25): 19 seats fully, 19.25 not quite, and the 18.75 collar rubbed the stick at full throw. The gate's two clear posts (D-shaped: flat 4.25 wide toward the shaft, round end toward the ears, 4.25 deep radially, 5.2 tall, flat faces 23 apart) sit in matching D sockets (0.15 clear all round, 6 deep from the clear surface, 1 mm lead-in for the post's root taper) in two blocks that rise from the crossbar beside the cone; they centre the ring on the gate and stop it turning, and back up the cone wall between the stick and the post (0.7 thick at the socket bottom, 1.8 at the ring top). 2 mm walls stiffen it below the clear plate, up to 0.5 under it: one on each peg arm from the cone to the peg post (backs the cone where the stick pushes on the x axis), one on the crossbar from each socket block to its tower; all roots filleted (0.8 at the cone for the peg walls, 1 elsewhere). The window under the chip is a plus whose inner corners are arcs of r 2.1 around the board screws (clears the board's LED and resistor; 0.9 of wall around each pilot). Two radial arms end in Ø3.9 x 4 pegs for the gate's two Ø4 x 5.5 holes (54 apart, point-symmetric about the shaft, 3.83 off the across line); they centre the ring on the gate. Label P19 debossed on the bar's side. 60.5 x 75.4 x 35.5 | 21 (retrofit) |
| P20 | Board spacer | 4 | ASA | Ø6 x 5 tube, Ø2.9 bore, 0.4 chamfers both ends; one under each M2.5 x 10 head on the TLV493D board's back | 21 (retrofit) |
| P21 | Pico holder | 1 | ASA | holds the RP2350 board of the stick sensor (Pico 2 clone, measured 51.2 x 20.88, USB-C socket 1.3 past the edge), header pins up, short header pieces or full rows; **epoxied** inside the PinSim near the stick, 7 glue grooves (2 x 0.6) on the base. No hardware: the board tilts under two rigid lips beside the USB socket, then the DEBUG end snaps under a latch, a 15.8 x 1.76 beam that bends in the layer plane (1.32 travel, 1.4 % strain, ~6 N, calculated); the tall tab pushed away from the board releases it. Rigid walls take the plug forces both ways. The latch prints 0.2 above 5 small ribs: no slicer supports, push the tab once after the print to free it. Fits a board 0.8-1.2 thick (`board_t` for others). 25.4 x 66.4 x 15, print base down (`stick_sensor/P21_pico_holder.sc`) | 21 (retrofit) |

## Bought parts

The controls (stick, buttons, encoder) are the PinSim's own, so none are bought for this unit.

| Part | Qty | Notes | Step |
|---|---|---|---|
| Beelink Mini S12 Pro (N100, 16 GB, 500 GB) | 1 | owned. 115 x 102 x 39 mm, 12 V / 3 A in (5.5 x 2.5 barrel, confirmed 2026-12-10). 4x USB-A, 2x HDMI, RJ45, 3.5 mm. BIOS "power on after AC loss": plugging in the USB-C power is the power button; shut down from the OS | 14 |
| 10.1" panel + PCB800099 driver board | 1 | owned. 1024x600, 12 V (check the jack marking) | 13 |
| USB-C PD trigger board (DIP switch set to 20 V) + sealed 20 V -> 12 V 5 A buck converter | 1 + 1 | trigger held in P7 (it is the inlet), wired straight to the converter on U6 (X ~395-445, Y ~75-125); one 12 V rail for the PC and the screen | 6 |
| DC pigtails 5.5 x 2.5 (PC) and 5.5 x 2.1 (driver), both confirmed 2026-12-10 | 1 + 1 | from the converter output; centre positive, checked with a meter before plugging in | 15 |
| USB-C PD charger (owned, 65 W recommended) or battery bank with 20 V output | 1 | outside the unit | — |
| Amp board with panel-mount volume pot (e.g. PAM8403 2 x 3 W, 5 V) + knob | 1 | powered at 5 V from the inline 12 -> 5 V buck (see the BOM) | 12 |
| 3.5 mm stereo panel jack with switching contacts + 3.5 mm male-to-wires lead | 1 + 1 | headphones in = speakers muted | 12 |
| NFC: PN532 reader board with USB-C, sold as "TMS512 MiniCopy" (CH340 USB serial, 53 x 38; acrylic covers removed) + Ø25 NFC stickers (UID read only) | 1 + 3 | reader on P17's posts (its own 4 M2 screws, a nut under each head), USB to the Beelink; one sticker in each P16; read by gamekid-timekeeper (players.toml maps the UIDs to the kids) | 19 (retrofit) |
| Audio ground-loop isolator, stereo 600:600 transformer board (45 x 30, 2 x 3-pin screw terminals, holes 36 x 23) | 1 | between the jack's switch lugs + sleeve and the amp input, in P18 | 20 (retrofit) |
| Analog stick sensor: Adafruit 4366 TLV493D breakout + 6 x 3 mm N52 disc magnet (axial) + 2 M3 heat-set inserts (in the stick's ears) + 2 M3 x 40 socket head (hex) + 4 M2.5 x 10 (hex or Torx, thread-forming into plastic; steel is fine) with 4 printed P20 spacers | 1 + 1 + 2 + 2 + 4 | read by an RP2350 board as a USB HID device (gk2000/software/stick-firmware), merged into the virtual pad's left stick by gamekid-pad; in P19 | 21 (retrofit) |
| USB-A panel-mount socket: snap-in flush-mount USB 3.0 extension (owned, measured 2026-12-08: frame 28 x ~18.8 x ~3, body ~19.5 x 11.5 x ~22.5, strain relief ~8, cable ~3.7) | 1 | front, in P3 (no PinSim garage: its cable plugs straight into the PC) | 12 |
| HDMI cable ~30-50 cm, full-size both ends | 1 | PC to driver board | 15 |
| Speakers: **Adafruit enclosed 3070-type, 4 ohm 3 W** (label HIBOX3070-K) | 2 | **owned**. 30 x 70 x 17 mm; user has 2 (plain wires); measured hole spacing **24 mm across**, so holes 3.1 dia on **24 x 64**; body 30 x 70 x 17 | 11 |
| Screw-on rubber feet 18 / 15 x 5 mm (18 face against the box, M3 recess on the 15 floor side) | 4 | the bolted pair stands on its 4 outer corners: the PinSim's 2 front corners (through S1 into the P2 inserts) and U6's 2 back corners (through-bolted). Unbolted, each box alone tips | 4 (PinSim front), 6 (U6 back) |
| #6 x 5/8" Torx (T15) flat head wood screws, 82 deg | 8 | U7 into the hardwood cleats (pilot 2.5, no inserts) | 18 |
| #8-32 socket head cap screws (9/64" hex): 2 x 3/4" (low pair) + 2 x 1" (high pair, through the P8 bolt blocks); pronged T-nuts (3 or 4 prongs); 16 mm washers | 2 + 2, 4, 4 | rigid PinSim joint: screws from inside the unit through U3 and the P15 spacers into T-nuts in the PinSim back | 3 (T-nuts), 17 |
| M3 heat-set inserts (Voron-style Ø5 x 4, pockets Ø4.7) + M3 hex screws (button head ISO 7380 / countersunk ISO 10642) | ~30 + 30 | printed holders bolted through U6 / U4 (everything up through U6: M3 x 10 button head, no countersinks); includes 4 x M3 x 6 button head (P1 board), 2 x M3 x 12 button head (PinSim feet into P2) + 2 x M3 x 10 button head (S1 back corners), with 8 inserts for them, and 2 x M3 x 12 button head + 2 nuts + 2 washers (U6 feet) | 2 (inserts); screws at their parts' steps |
| Wood screws, Torx pan head (T10): #4 x 5/8" + #4 x 5/16" | 1 + 2 | P5c clamp bar pad into the back bottom cleat (5/8": 12.9 past the 3 mm pad, 0.9 into U6; pilot 2 x 12; or a hex-socket self-tapper M3 x 8-12 with an M3 washer, pilot 2.5); buck converter ears into U6 from above (5/16": ~4.9 of thread in the 5.1 ply, no point through) | 14, 6 |
| M3 x 10 button head (hex) + 4 M3 inserts | 4 | W1 into the inserts of the carrier arms on P4L / P4R (4.84 engaged) | 13 |
| Wood glue, foam tape (screen), zip ties, 5-min epoxy (all printed parts glued to wood, one part per mix), grosgrain ribbon ~20 mm x 10 cm (U7 pull tab) | — | | 4-9, 13 (foam), 15 (ties), 18 (ribbon) |

USB use on the Beelink: PinSim, front socket, amp power, one spare.

## Assembly sequence (2026-11-30)

Every part names the step that installs it ("Step" column in the parts tables and the shopping list). The unit is
built on its own and bolted to the PinSim last: the parts on U6 are screwed from below, which is impossible once the
pair stands on its feet.

`onshape/install_check.py` replays steps 3-18 on the CAD meshes (installed positions):
- every part or group is swept out along its removal path against what is already there;
- every screw driven from inside gets a tool along its axis: 100 / 150 mm driver, stubby, or L-key.
All clear on 2026-11-30. **A new or moved part gets a step here and an entry in the script, and the script is
rerun.**

**A. Prep**
1. Cut the U8 coupon (board 5) and check the comb (4.35 should be snug) and the finger pair, cut boards 1-5 and W1 (its own plywood). Print
   everything.
2. Bench prep:
   - heat-set all M3 inserts (P1, P2, P4L, P4R, P5a, P6, P7, P10, P13, P14);
   - countersinks by hand (82 deg): U7's 8 holes and the U1 / U2 cup holes on the outer face, W1's 4 P14 holes on
     its front face;
   - 35 deg bevels on U4's top edge and U5's front edge; round the handhold slots' top edges (R2-3);
   - sand and finish, masking the glue faces;
   - DIP switch to 20 V (check with a meter); solder the amp, jack and speaker leads.

**B. PinSim** (on its own, upside down, bottom open)

3. Drill the 4 joint holes with the template. Pull the 4 T-nuts in from outside with a screw and washers.
4. Inside the PinSim:
   - screw the CY-822B to P1 on the bench (4 x M3 x 6), then epoxy P1 to the front panel's inner face (centred 33 above the bottom edge, spanning X 255..351: from 14 right of the centre line, as seen from the player side);
   - epoxy the 4 P2 corners; stick the zip-tie mounts along the harness;
   - once cured, fit S1: 2 front feet (M3 x 12 through foot and S1 into P2), 2 x M3 x 10 at the back.

**C. Flat panels**

5. U4, face down:
   - glue P3 in;
   - epoxy P4L (left) / P4R (right) with **W1 as the gluing jig**: the ridge alone lets a P4 turn ~1.5 deg, enough
     to put the carrier pads 1-2 mm off W1's holes. Carrier arms towards the window:
     1. bolt the bare W1 to both P4s (4 x M3 x 10, snug, not tight) and dry-fit the frame into U4: both ridges in
        their cutouts;
     2. lift it out, epoxy P4L's glue lip only (none in the moat, so nothing creeps into the visible joint), put the
        frame back with P4R dry in its cutout as the second locator, press and hold until set;
     3. unbolt P4R, epoxy its lip, put it back, re-bolt, press and hold;
     4. once set, unbolt W1 (it comes back in step 13 with the screen stack).
6. U6 (what goes where: `u6_layout.png`, from `onshape/u6_layout.py`):
   - **first** P7 with the PD trigger board: set the DIP switch to 20 V and check it with a multimeter, screw the output wires
     into the terminals (ideally bench-test charger -> board -> buck -> PC first). Slide the board into P7's sleeve from its rear end, socket first, flat,
     until the DIP switch stops against the tunnel (the PCB edge is then flush with U7's outer face). Push a piece of
     1.75 mm filament (PLA or PETG, not ASA) through the 2 mm cross hole just behind the PCB's rear edge, cut it
     flush on both sides (a 60 mm length goes in from the left, 30 mm from the right) and put a dab of hot glue on
     each end. Then fill the open rear bay with standard hot glue (not high-temp): behind the PCB over the pin, down
     both sides of the terminal block and into the gap in front of it, up to ~1 mm above the PCB, below the wire
     entries (~2 mm up); keep it off the terminal screws and out of the face slot. To replace the board: pull the
     pin and cut the glue out (isopropyl helps), or reprint P7;
   - then, screwed up from below: P5 front and back, P6, and the 2 back feet (M3 x 12, washer + nut inside);
     the buck converter from above: 2 x #4 x 5/16" pan head Torx wood screws through its ears' notches into the
     laser-cut pilots (no nut; it can also go in later, from the back).

**D. Shell**

7. Ring glue-up:
   - lay U1 outer face down and stand U6 (with its parts), U5, U3 and U4 in its fingers. U3 and U4 go in **dry**,
     edges taped; U2 goes on top;
   - glue only the U1 / U2 / U5 / U6 joints; clamp and check the diagonals;
   - when the glue grabs, slide U3 out to the front and lift U4 off along its normal.
8. Back cleats, with U7 as the spacer:
   - put packing tape round U7's edge band and lay it on the bench, then lower the box onto it, on its back with the
     front open. U7 now sits exactly in its final place;
   - glue the cleats on U7, against the walls: the 3 bottom pieces first, then the sides, then the 2 top pieces
     (the gap behind the reader, x 214.3-278.3);
   - the bottom pieces come in over the parts on U6 (held 30-45 mm off U6) and are then lowered at the back;
   - P7 sits in its gap. Press the cleats out with spreader sticks; lift the box off U7 once set.
9. U3 and U4, then the printed blocks (wood glue only on the panels, the blocks one at a time with 5-min epoxy):
   - slide U3 in from the front, glued;
   - stand the box on its front (U3 down, on 2 strips);
   - glue U4's fingers and mitre, then lower U4 along its normal;
   - weight it and tape across the mitre. Scrape the squeeze-out out of the inside U3 / U4 and U4 / U5 corners while
     it is still soft: a dried bead would stop the blocks seating;
   - once the joints have set, add the blocks from the back, one at a time: dry-fit, epoxy on both faces, press into
     the corner and hold it for a few minutes:
     - the 2 P8 bolt blocks: put a 1" joint screw through the block and U3 as a locating pin, with a #8-32 nut and
       washer on U3's front face to clamp it while it sets (remove the nut afterwards);
     - the P8 centre block, by hand;
     - the 4 P9 mitre blocks.

**E. Fit-out** (unit standing, U7 off, through the back)

10. P10 cups in through the back and into the slots from inside, 4 x M3 countersunk from outside. The right cup has
    to clear the buck converter: out of the slot 8 mm, lift 6, then across.
11. Speakers onto P4L / P4R, wires down: a ring of 1 mm foam tape round each cone recess on P4's back (the gasket),
    then 4 x M3 button head each, 100 mm driver.
12. Front I/O:
    - the USB-A socket snaps in from the front;
    - slide the P11 spacer ring onto the pot bushing (it sits between the pot shoulder and P3, clear of the metal
      lip), then the jack and the amp go in from behind, their nuts on the front;
    - press the knob on at the off click.
13. Screen module:
    - on the bench: LCD in P13 on the foam tape, then W1 loosely bolted to P13 (P14, the driver board and the keypad
      already on W1; the driver board's components face the back, solder side towards W1; keypad buttons face the back);
    - ribbon: clean its contacts (isopropyl), straight into TTL OUT with no twist (one U-turn behind the panel), lock
      closed, a strip of Kapton tape holding it to the board before the socket; backlight lead through W1's hole and
      across the board's back and round its left edge into its socket (~22-23 of 22 cm: extend it if it doesn't reach); keypad right of the board, plug side towards it (fits in the 10 mm gap, checked 2026-12-03), its lead straight into the board's socket;
    - into the unit as one piece: 4 x M3 x 10 button head into the carrier arms on P4L / P4R;
    - tighten the 4 P13 bolts. A 100 mm driver reaches all 8 bolts.
14. PC:
    - lower the Beelink into the cradle;
    - clamp bar: the front M3 bolt needs a **2 mm L-key**, since only ~50 mm is left under U4 and no stubby driver
      fits;
    - stick the felt strip (~2 thick) under the bar, over the PC;
    - the leg stands on the back bottom cleat; drill a 2 mm pilot (2.5 for an M3 self-tapper) through the pad's hole,
      at (x, y) (180.25, 138.84), 19 to the right of the old screw hole seen from the front, then drive the
      #4 x 5/8" pan head (or M3 x 8-12 self-tapper + washer) down onto the pad: it is open from above, beside the
      bar, and any 100 mm driver reaches it. Snug only: the pad is 3 thick.
15. Wiring: PD board to the buck; Wago split to the PC and driver pigtails and to the inline 5 V buck for the amp;
    HDMI (back of the PC, to the driver board); P3's USB socket cable into a front USB port of the PC; audio from the
    PC's front jack to P3's headphone jack; the PinSim cable into the lower back USB port (loop + P6, see P6). Tie down: glue the Wago pair to U6, side by side, just left of the buck (see `u6_layout.png`; hot glue or foam tape, not epoxy, so they can be
    replaced); the 5 V buck on an adhesive tie mount on U3's inside face (X ~140), more mounts along the Wago -> 5 V buck lead as needed; the screen lead on 2 adhesive tie mounts: one on W1's back face just above the driver board's top edge, next to its DC jack (the jack is at the board's right end seen from behind, u ~193), one low on U3's inside face;
    P6 holds the PinSim cable. The PC lead and the buck -> Wago lead are short and need no tie.
16. Power test, with the PinSim cable loose through the U3 opening.

**F. Docking**

17. Join:
    - P15 spacers onto the T-nut barrels; feed the PinSim cable through U3 and push the unit on;
    - 4 joint screws with washers: 3/4" for the low pair, 1" for the high pair through the P8 bolt blocks. Use a
      9/64" driver of at least 150 mm, straight through the back opening;
    - plug the cable into the PC and clip it in P6.
18. U7:
    - glue the pull-tab ribbon on;
    - U7 on: top edge first, swing the bottom over the P7 nose;
    - 8 x #6 x 5/8".

**G. After the build (retrofits)**

With U7 off (8 x #6 screws) for the inside of the unit; the stick work is inside the PinSim with S1 off.

19. Cartridge slot (P16, P17, NFC reader):
    - tape the paper template (`cartridge/slot_template.py`) on U5: two 1-1/2" Forstner holes 120.1 apart, centred
      across, centres 41.7 from U5's back edge; join them with the Dremel along the template's lines. Cover what is
      under the panel or vacuum the chips;
    - dry-fit P17 from above: the bezel lies flat on U5, the reader posts on the sleeve's back wall (toward U7);
    - 5-min epoxy on the recessed glue band only (the outer rim stays dry); drop P17 in, weight it flat until cured;
    - from inside: the reader onto the 4 posts, parts side out (toward U7), the 4 M2 screws that
      came with it, an M2 nut under each head as a spacer (without it a 6 mm screw reaches the end of the pilot, 0.6
      from the cartridge's path); USB-C to the Beelink;
    - one NFC sticker in each P16 at its print pause (resin: in P16b's pocket, then the cover on); record each sticker's UID in players.toml, then enable
      gamekid-timekeeper.
20. Ground-loop isolator (P18): epoxy P18 inside the unit at a spot that the jack and amp wires reach (5-min epoxy on
    its grooved back, one part per mix); the isolator board onto its 4 standoffs with 4 x M3 x 6 button heads into the
    inserts; jack -> isolator -> amp input.
21. Analog stick sensor (P19, P20, TLV493D, RP2350 board):
    - bench: an M3 heat-set insert into each of the stick housing's two ears (the empty Ø4.5 holes), flush with the
      face that P19's towers land on; the 6 x 3 N52 magnet epoxied centred and flat on the shaft's screw head (let it
      cure); the TLV493D board wired to the RP2350 board (3V3, GND, SDA GP4, SCL GP5: `software/stick-firmware`), then
      screwed chip side against the back face of P19's plate, its parts in the plus window, 4 x M2.5 x 10 with a P20
      under each head;
    - P19 up onto the gate from under the stick: cone into the gate opening, corner keys into its corners, D sockets
      over the clear posts, pegs into the Ø4 holes, top face flat on the clear plate. The towers rest on the ears (one
      touching, ~1 mm gap at the other);
    - 2 x M3 x 40 socket head (hex) up through the towers from the back face: the touching side first, snug, then the
      other, which pulls its gap shut. Don't overtighten: the pegs and sockets locate P19, the screws only hold it;
    - move the stick to all 8 limits: nothing rubs. USB-C to the Beelink, flash the firmware, calibrate;
    - RP2350 board: headers soldered with the pins on the USB socket's side, none in the DEBUG holes. Free P21's
      latch (push the tab once), test the click, then epoxy P21 inside the PinSim, where the Dupont cables and the USB
      cable reach, no glue near the latch. Board: USB end under the two lips first, then the DEBUG end down to the click.

## Still to measure / decide

- ~~PinSim cable exit~~: fixed long cable through a ~21 mm hole in the centre of its back, Z ~20.6, aligned with the 25 mm U3 opening; it plugs straight into the PC (the cable garage was dropped).
- ~~What the PinSim stands on~~: it gets a bottom (S1); the bolted pair stands on 4 screw-on feet (PinSim front corners, U6 back corners).
- Screw-on feet: which face goes against the box (assumed 15 mm), and the rubber thickness under the screw head (assumed ~2; M3 x 12 suits 0.5..3).
- ~~PD trigger board~~: measured 2026-12-07 (spec, P7); socket through-holes flush underneath, wire entries ~2 above the PCB (photos 2026-12-08); test-fitted in the printed P7 2026-12-08, pins untrimmed.
- 10.1" panel: left/top border (active area assumed centred; thickness, ribbon, driver board and keypad measured 2026-12-01).
- Panel art for the screen face strips and the sides.
