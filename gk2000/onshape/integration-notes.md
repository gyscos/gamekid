> **Part numbers below are historical.** The parts were renumbered on 2026-12-01 in assembly order (see the spec's "Part labels" note for the old -> new table); some stems here were also partly renamed on that day.

# Build B — integration notes (agent reports and cross-part decisions)

## I/O plates (done 2026-11-26)
- Part Studio "IO plates" `e38aee700745d11edf26ada8`, feature `FAlXRDn5VGq8WXF_0`.
- Feature Studio "IO plates FS" `a402c0ff13aee43f388607ff`, type `ioPlates`.
- Source: `io_plates.fs`.
- P6: plug + 3 mm rear flange (9 mm total), crush ribs.
  - Layout: USB-A bottom centre, jack top left, pot top right.
  - USB ears on the front into M3 inserts.
- P7: keystone in a 1.8 mm latch web, flange 12/5, 2 M3 through-bolts.
- Print: flange down, no supports.
- Cross-part actions:
  - [sent to shell] U7 needs 3.4 holes at X 358 / 402, Z 45; vents clear of X 353..407; IEC clear of X 407 and the right cleat.
  - [sent to speakers] right speaker parts stay above v 49 for u 370..460.
- **Open: P6 retention.** Default: crush ribs + flange glued (CA/epoxy) to the back of U4. Jack/pot nuts only clamp the plate's own web. Alternatives: small visible bolts through U4, or a tongue from W1 (but W1 is notched there).
- Measure later: USB ear pitch/body, jack thread (M6 vs 1/4"-36), PAM8403 pot body/bushing/tab, knob diameter. The default layout is tight (knob to USB flange ~2 mm).

## Screen stack (done 2026-11-26)
- Part Studio "Screen stack" `ae49490a927ecfb81e99f25b`, feature `FvwgHVq7hN1kau9_0`.
- Feature Studio "Screen stack FS" `dab041f9002581b40a7f3d5d`.
- Source: `screen_stack.fs`. 63 parameters; pass all of them when adding the feature through the API.
- Parts:
  - P4: 251.5 x 156.5, u 115.6..367.1, v 15.25..171.75; pocket with corner reliefs; back lip 3.8 mm overlapping the panel by 6; ribbon notch u 214..250; backlight corner notch; 4 M3 inserts.
  - W1: cleat screws at u 12 / 470.6, v 60 / 160; oversize 5.5 holes for P4 so the panel can be aligned by eye (only ~0.65 mm margin around the active area).
  - P5: U-shaped base, board 105 x 68 assumed, components facing the back opening; world Y 32..76, Z 124..217.
  - REF LCD / driver / keypad bodies.
- evCollision clean against its own parts.
- Print: P4 flat on its W1 face (pocket up); P5 flat on its W1 face.
- TODO after the speakers report:
  - shrink W1's speaker cutouts from 64 x 108 to the real footprint (~40 x 80 for the 30 x 70 x 17 enclosed speakers);
  - un-merge the right cutout from the I/O notch, so the W1 strip at u 447..476 is no longer hanging.
- Shell agent: the carrier cleats are 9 x 12. Use wood screws there rather than M4 inserts.
- Measure: panel size/thickness/borders/ribbon; PCB800099 size, holes and connector edges; keypad.
  - Check whether the driver board powers on by itself (if not, the keypad must be reachable from outside).

## Shell (done 2026-11-26)
- Part Studio "Shell" `28cff2dab7d966d3864464da`, feature `FMziimpNurTH6ve_0`.
- Feature Studio "Shell FS" `bc4b7de27a81586037bb59e0`, type `arcadeShell`.
- Source: `shell.fs`. 13 bodies, no overlaps.
- Joints:
  - Sides to U3/U4/U5/U6: 90 deg fingers (front 3, screen 5, top 3, bottom 5).
  - U3-U6: 13 fingers.
  - U4-U5 (110 deg): angled fingers standing ~2.2 mm proud, meant to be sanded flush. **Problem: sanding goes through the veneer on a visible edge** -> ask the user.
  - U3-U4 (160 deg): butt joint, so U3 is 96.25 tall (hidden wedge groove).
- Size deviations: U4 is 182.2 long, U5 is 90.6 deep (U4 + U5 still fit one board: 272.8).
- U7: IEC centre (437.5, 40), screws at X 417.5 / 457.5; P7 bolt holes at X 358 / 402, Z 45; intake slots end at X 343; 8 M4 holes.
- Pending batch for the shell agent:
  - `backGap` 0.3;
  - back fasteners: M3 inserts (pilot ~4.5-5) in the 12 x 12 cleats instead of M4 (a 6 mm pilot leaves 3 mm walls);
  - exhaust vents dodge the top cleat screws;
  - U6 holes once the holders/docking report;
  - top-front joint per the user's choice;
  - front/back I/O: direct-mount holes + engraved back pockets if the user picks that (P6/P7 dropped).

## Holders (done 2026-11-26)
- Part Studio "Holders" `1f018fe5740a5f1e908a59b2`, feature `FjXBEabNgESlYdf_0`.
- Feature Studio "Holders FS" `b58d7b4cb3639997e76b771a`.
- Source: `holders.fs`. 56 parameters.
- P1 cups: 4 M3 countersunk bolts each, from outside. Side panel holes 3.4 at (Y 55 / 115, Z 38 / 94).
- P8: PC raised on rails (Z 10..49), front piece + back rails, clamp bar.
  - The back leg is wood-screwed into the bottom back cleat at (161, 138).
  - U6 holes: (121.5, 10.5) (200.5, 10.5) (121.5, 124.5) (200.5, 124.5).
- P9 floor cradle: U6 holes (344.5, 25.5) (435.5, 25.5) (344.5, 84.5) (435.5, 84.5).
- P13: tie anchor on the bottom back cleat at X 300; C clip on U6 at X 280..290, Y 64.5..86.
- Conflicts found and decisions:
  - The PC +X plug room (X 212..262) clashes with the P10 garage.
    - [sent to docking] narrow channel at Y 6..14 from the opening; coil bay X 264..330, Y 6..95.
  - The adapter's inlet has no room on the floor (26 mm free at +X; -X faces the garage).
    - DECISION: move the 12 V adapter to the right side wall, vertical, at about X 444..476, Y 80..130, Z 110..230, with the C13 lead from the IEC inlet below.
    - P9 must be redone as a wall cradle bolted through U2 (countersunk, like the cups) -> resume the holders agent.
    - Then the U6 P9 holes go away.
  - Keep the shell's bottom-cleat M4 holes away from X 161+-8 and 305+-5 (currently 123.65 / 358.95: OK).

## DECISION 2026-11-26: direct-mount I/O, P6 / P7 dropped
- User: counterbores are done by hand with a Forstner bit (drill press + depth stop); the laser only cuts the through holes and scores a guide circle on the back.
- U4, replacing the 70 x 34 opening:
  - USB-A screw-ear panel-mount extension: rect cutout + 2 x M3 bolt holes ~30 apart (params);
  - 3.5 mm switched jack: 6.2 hole + back counterbore ~14 dia, leaving ~2.5 mm of wood;
  - volume pot: 7.2 hole + optional anti-rotation tab hole + back counterbore ~20 dia, leaving ~2.5 mm.
  - All in a row around v 27, within u 372..452, v 8..46 (clear of the right grille v >= 50 and the right carrier cleat u >= 464.6).
- U7: RJ45 as a screw-ear panel-mount extension (rect cutout + 2 M3 holes), not a keystone (a rectangular pocket can't be Forstner-drilled). Remove the P7 opening and bolt holes; the vents may extend again.
- The "IO plates" tab becomes obsolete (tabs can't be deleted with this API key; rename it "IO plates (obsolete)").

## Speakers (done 2026-11-26)
- Part Studio "Speakers" `83fdef4609f099a1b2b5bd6a`, feature `FqcFCi3sRJqhZbp_0`.
- Feature Studio `e6fce72088677a4b6376c39a`. Source: `speakers.fs`.
- P2 grille:
  - stadium trim lip 52 x 96, 1 mm proud (front, v 47..143);
  - honeycomb face;
  - plug into the 46 x 90 opening;
  - 4 posts with M3 inserts at (+-12, +-32).
- P3: clamp plate 60 x 92 x 4 at n 6..10. The speaker flange screws through P3 into the grille posts (M3 x 10 from behind) and clamps the board.
- Speaker body at n 10..27, v 60..130.
- Print: grille front face down (fits the Photon); P3 speaker side down.
- Resin grille: epoxy the inserts or tap M3 instead of heat-set.
- Cross-part:
  - [sent to screen stack] W1 speaker cutouts shrink to 40 x 80, so the right one no longer merges with the I/O notch.
  - Direct-mount I/O row must stay at v <= 44 on the front (grille lip starts at v 47 at u 389..441). Use row v ~24, knob <= 18 dia.

## REVERSED 2026-11-26: keep the printed P6 / P7 (user: "a glued-in printed face is fine, whichever is easier")
- They are already modelled and the shell already has their openings and holes, so this means no rework and no Forstner step.
- P6 is glued in (CA/epoxy on the flange + crush ribs). P7 stays the keystone frame with 2 M3 bolts.
- The direct-mount plan above is void.

- Screen stack: W1 speaker cutouts are now 40 x 80 (v 55..135); separate from the I/O notch with a 5 mm strip; collision checks clean.
- Assembly 1 now holds every Part Studio (whole-studio instances at identity; parts are modelled in place). Render with `onshape/asm_render.sh OUT.png AZ EL`.

## Docking (done 2026-11-26)
- Part Studio "Docking" `2e4e56e885a829a8e57587e0`, feature `F3OVOgEOV6Y48cY_0`.
- Feature Studio `bdfe591badf1e2c53e694952`. Source: `docking.fs`.
- Parts: P11 hooks (1.6 mm plate in the gap, 3.5 mm tongue, 3 mm tip); P12 receivers (catch wall in compression, lead-ins); P10 garage (gutter + bay + coil post + socket at X 297, Z 55).
- Docking: lift the PinSim back ~3.5 mm, push, lower. Simulated fit checks pass.
- Holes needed (-> shell batch):
  - U3: 4 x 4.5 at (80, 80) (120, 80) (362.6, 80) (402.6, 80), countersunk by hand on the front face;
  - U6: 4 x 3.4 at (269.1, 18.7) (324.9, 9.7) (269.1, 84.9) (324.9, 84.9).
- PinSim mod: 4 x 4.5 holes at X 100 / 382.6, Z 69.25 / 87.25, light countersink on the outside. Hook hardware: M4 x 12 countersunk + nut inside.
- Issues:
  - The socket body reaches Y ~115 behind the bay; the C clip clashed -> [sent to holders] move the clip.
  - **UX: undocking means reaching the plug inside the unit (U7 off).** Ask the user how often they undock. Option: a bigger U3 opening (~60 x 40) with the socket just behind it, reachable once the PinSim is moved away.
  - The garage bolt heads under U6 need feet clearance.

## User changes (2026-11-26, later)
- **Speaker grilles laser-cut in U4** (4.0 holes, hex pitch 6, in the 46 x 90 stadium zone; 2 alignment holes at (0, +-31.18)).
  - P2 dropped. P3 = speaker mount glued behind the pattern, with pins into the alignment holes and M3 inserts for the speaker.
  - [sent to speakers]; shell must replace the grille openings with the pattern (batch).
- **Front I/O moved LEFT**: P6 opening centre (67.4, 27).
  - [sent to IO plates, screen stack (W1 notch -> lower left), speakers (constraint mirrored)]; shell must move the U4 opening (batch).
- IO plates: P6 moved, bbox X 27.4..107.4, Y 3.5..24.5, Z 99.9..140.4.
  - Layout: jack u 48.4, USB u 67.4 (bottom), pot u 86.4.
  - Clears the left cleat, the left cup and the speaker (v <= 47). P12 (Z 69.5..87, Y 6..17.3) is clear of the P6 bodies (Z >= 106 at Y 30).
  - P7 holes and IEC already handled in the shell (IEC nut ~7.3 mm from the P7 flange).
- Screen stack: W1 I/O notch moved to the lower left (params `ioU0` 0 / `ioU1` 112.6). The backlight lead now drops below W1 (v < 15) at the lower right; add a wire notch if needed when building.
- Holders v2: feature id is now `FZiL8ie5AoDj76E_0` (re-added).
  - P9 wall cradle on U2: adapter at X 441.1..473.1, Y 81..131, Z 130..250, inlet facing down at Z 130 (42 mm plug room).
  - P1 cup bolts now (Y 47 / 123, Z 38 / 94).
  - P13 C clip at (365, 80.8); tie anchor wood-screwed at (245.3, 138).
  - Floor P9 holes removed.
- [sent to shell, batch 1]: U4 grille perforation + I/O left; U3 receiver holes; U6 P8 / P10 / P13 holes; U1/U2 cup holes; U2 P9 holes; backGap 0.3; M3 back inserts; vents vs screws.
- Pending the user: top-front joint; U3 opening size (undock UX).
- Speakers v2: P2 dropped. P3 speaker mount 60 x 92 x 8 at n 6..14, glued (0.5 relief), 2 pins 3.6 into the alignment holes, 4 M3 inserts (24 x 64), cone cutout 28 x 60. Grille-hole reference sketch: 89 holes per side. Mount bottom v 49. Clear of W1 (n 15). Print speaker side down.
- USER 2026-11-26:
  - Undocking at most once a year, so the P10 garage stays as is (unplug with U7 off).
  - Top-front edge: no fingers; mitre (55 deg each, table saw tilt 35 deg, laser to the long point then bevel by hand) + 4 printed P15 mitre glue blocks.
  - [sent to shell with batch 1]
- Shell batch 1 + mitre DONE: 17 bodies, no overlaps. Mitre blocks at X 22..62, 70..110, 372.6..412.6, 420.6..460.6 (P4 blocks the middle). Grille perforation 89 holes per side. All holes added. backGap 0.3, M3 back fasteners.
- P6 jack: PJ-324M (user pick). jackWebT 1.6 (thread 3.5: web + nut leaves ~0.4, no washer); pocket 12.4 x 9.6, open at the back; potWebT stays 2.5.
- P6 jack default -> PJ-341 (M8 x 0.75, 4.5 thread, 2.0 nut, body 10.6 x 9 x 13 + 4.5 lugs; NC switches on tip and ring). [sent to IO plates]
- P6 now PJ-341: hole 8.2, web 2.0, pocket 11.4 x 9.8; jack position unchanged; clearances OK.
- USER 2026-11-26: **no cable garage**: the PinSim cable plugs straight into the Beelink's +X port. P10 removed [sent to docking]; new P16 floor cable spool [sent to holders]. Shell: remove the P10 U6 holes and add the P16 holes once known.
- Front USB: the user is considering a snap-in flush-mount USB 3.0 socket. [sent to IO plates: `usbStyle` enum SNAP_IN default / SCREW_EAR_REAR]
- IO plates: `usbStyle` enum (SNAP_IN default: 22 x 18 cutout, 2.0 web, clip room 3; SCREW_EAR_REAR with FRONT_CSK / REAR_INSERTS). Jack (43.4, 34), pot (89.4, 34), pot pocket 14 x 14. Plate bbox unchanged. All USB dims are guesses until measured.
- Docking v3: P10 removed; feature id now `FQf2nK6N3TyaPnW_0`; P11/P12 unchanged. U3 receiver holes already in the shell. Shell batch 2: remove the 4 P10 U6 holes; add P16 holes (pending holders).
- Holders: P16 cable anchor (C clip, cable 4.5 assumed) at X 216..226, Y 6.5..14.5; U6 hole (221, 10.5). [sent to shell batch 2: remove P10 holes, add P16]
- Shell batch 2 done: U6 has 6 countersunk holes (P8 x4, P13, P16). No overlaps.
- IEC: user picked the CERRXIAN pre-wired C14 panel mount (screw ears) -> down-angle C13, 0.3 m. Matches the U7 cutout 27.5 x 20 + 2 holes 40 apart (verify on arrival). The right-angle C13 into the downward-facing adapter inlet saves plug room.
- USER 2026-11-26: Ethernet dropped for build B. P7 removed [sent to IO plates]; U7 rear I/O opening and holes removed [sent to shell batch 3]; BOM updated. Handholds and mitre blocks kept for now (no answer).
- IO plates: P7 deleted; the tab now holds only P6.
- Shell batch 3 done: U7 rear I/O removed; intake vents extend to X 400; 52 slots; vent clearance check covers the IEC cutout too.

## USB-C PD power (2026-11-27)
- Power chain is now: panel-mount USB-C extension (screw ears) in U7 -> PD trigger board (20 V) -> sealed 20 V -> 12 V 5 A buck converter lying on U6 -> DC leads to the PC and the screen driver. The IEC C14 inlet, the internal 12 V adapter and its P9 wall cradle are gone.
- Shell (`shell.fs`, feature `FMziimpNurTH6ve_0`, same id; Shell FS microversion `12573e082c8f795400c8f8cd`, instance namespace `...::mb21068c9e3c183dee1b82b6e`; 82 parameters, 17 bodies, status OK):
  - U7: IEC cutout replaced by the USB-C inlet at the same centre. Parameters renamed `iec*` -> `inletWidth` 12.5, `inletHeight` 6.5, `inletX` 437.5, `inletZ` 40, `inletScrewSpacing` 28, `inletScrewDiameter` 3.4 (cutout X 431.25..443.75, Z 36.75..43.25; screws at X 423.5 / 451.5). **Placeholders: check against the bought extension before cutting.** Vent clearance check still covers the cutout and screw holes (nearest intake slot edge X 403 -> 18.8 mm to the left screw hole).
  - U2: P9 cradle holes (`U2_CSK_HOLES`) removed; U1 and U2 now carry the same 4 P1 cup holes.
  - U6: 2 through-slots for the buck converter ears (M3 from below, nuts inside, plain slots, no countersink), along X at Y 100: `buckSlotY` 100, `buckSlotLength` 20 (bolt travel between end-arc centres; slot outer length = length + width), `buckSlotX1` 390, `buckSlotX2` 450, `buckSlotWidth` 3.4. Bolt centres can sit anywhere in X 380..400 and 440..460 (spacing 40..80).
  - New generic `checkSlotClearance` (either slot orientation) replaces `checkVentClearance`; U6 slots must stay >= 4 mm (`U6_SLOT_CLEARANCE`) from the countersunk U6 holes (at head diameter), the side/front panels and the back bottom cleat. Current: P13 hole (365, 80.8) ~19 mm, back cleat (Y 132) ~30 mm, right side inner face ~15 mm.
  - The shell does not model feet: the slot bolt heads (~2 mm under U6, at X 380..460, Y ~100) need foot clearance.
- Holders (`holders.fs`, feature `FZiL8ie5AoDj76E_0`, same id; instance namespace `...::m493e9271e6c73cfba4cf8791`; 58 parameters, status OK, no warnings):
  - P9 removed (cradle, 2 clamp bars, "REF 12V adapter", parameters `adY adZ adL adW adT plateT plugRoom`). Group "Cradles (P8, P9)" renamed "Cradle and clamp (P8)".
  - New "REF 12V buck converter" (reference only, lies on U6): `buckX` 395, `buckY` 75, `buckLX` 50, `buckWY` 50, `buckH` 25 -> X 395..445, Y 75..125, Z 6..31.
  - The feature warns if the converter runs into the right side panel or the back bottom cleat, and (with reference bodies shown) if evCollision finds it interfering with any other holders body.
  - Measured gaps: P1 R cup 14.6, P13 C clip 25.0, back cleat 7.0, right side panel 31.6. Bounding-box scan of every other tab (shell, IO plates, screen stack, speakers, docking): nothing near the converter, the U6 slots or the space behind the U7 inlet.
- FS gotcha: `type` is a keyword, so `clash.type` (evCollision result) silently breaks compilation (empty featurespecs); use `clash["type"]`.
- Renders: `renders/v4_usbc_back.png` (assembly, az 135 el 25), `renders/v4_usbc_bottom.png` (U6 slots, az 150 el -50), `renders/v4_usbc_holders.png` (Holders tab).

## U7 graded triangle vents (2026-11-27)
- Shell (`shell.fs`, feature `FMziimpNurTH6ve_0`, same id; Shell FS microversion `d1dbc8889f498a2b5fc206db`, instance namespace `...::m20732166e7825961f8a71ace`; 86 parameters, 17 bodies, status OK): the U7 vent slots are replaced by the graded triangle tiling picked from `vent_preview.py` (`triangles(zone, side_mm=18, graded=True, web_mm=3.5)`), same algorithm in FeatureScript (`ventTriangles`).
- Parameters (group "U7 back"):
  - `ventStyle` enum `VentStyle` (TRIANGLES default / SLOTS). SLOTS keeps the old slots (`ventWidth` 6, `ventPitch` 15, shown only in that mode): 52 slots, identical to before.
  - `triangleSide` 18, `triangleWeb` 3.5, `triangleEdgeScale` 0.3 (shown only for TRIANGLES): fade = 1 - (1 - edgeScale) t^2 on the centroid's X.
  - `intake*` / `exhaust*` now mean **vent zone bounds** (every vent shape lies inside), not slot-centre ranges: intake X 37..403, Z 20..70; exhaust X 37..445.6, Z 200..248 (X defaults moved from 40/400/442.6 so the slots are unchanged).
- Result: 252 triangles (intake 120, exhaust 132, 3 rows per band), open area 100.2 cm2 (measured on the U7 outer face, matches the preview). Triangle sides 4.1 (smallest, intake band ends) to 11.9 mm (middle).
- Clearance check (`checkClearance`, renamed from `checkSlotClearance`) now handles polygons too (edge / vertex distances, overlap detection); U6 buck slots use the same function. Nearest vent to a hole: 8.9 mm (top cleat screw at X 123.65); 33.6 mm to the USB-C inlet cutout. Limit `ventHoleClearance` 5.
- All 252 triangles go into the existing single U7 sketch + one extrude + one boolean. Regen time isn't exposed by the API: the update call (including Part Studio regeneration) took ~2-5 s.
- Render: `renders/v5_triangle_vents_back.png` (assembly, az 180 el 15).

## P17 USB-C inlet insert (2026-11-27)
- Replaces the USB-C panel-mount extension: a printed cradle (P17) holds the PD trigger board itself, its USB-C receptacle in a nose that pokes through a plain U7 hole, face flush at Y 150. Cradle bolted to U6 (not to U7), fills a gap in the bottom back cleat. P17b clamp strap holds the board down. No XT30: terminals wire straight to the buck converter.
- New feature "USB-C inlet (P17)" `FUEpPIQfvlliWAq_1` (type `usbcInlet`) in the IO plates Part Studio `e38aee700745d11edf26ada8`, next to P6 (`FAlXRDn5VGq8WXF_0`, unchanged). Source: second feature at the end of `io_plates.fs` (own helpers, `inlet*` prefix). IO plates FS microversion `3cbbf5803e7f2cdb6e2e7c5c` (= both instance namespaces). 49 parameters; status OK, no warnings.
- Parts: "P17 USB-C inlet insert" X 428.5..450.6, Y 106.3..150, Z 6..26.6 (8.6 cm3); "P17b inlet clamp" X 432..450.6, Y 132.5..140.5, Z 19..29.5. Reference envelopes (`showBoard`, default on): REF PD trigger PCB / USB-C receptacle / DIP switch / screw terminal block / bottom components.
- Final inlet: receptacle axis **X 437.5, Z 20** (moved down from 40: low on U7, base on U6). **Outside-visible face 18 x 13.2** (nose) in a **U7 hole 19 x 14.2** (X 428..447, Z 12.9..27.1). No U7 screws or countersinks.
- Shared parameters (same names/defaults in the shell and P17): `inletX` 437.5, `inletZ` 20, `inletNoseWidth` 18, `inletNoseHeight` 13.2, `inletBoltY1` 132, `inletBoltY2` 118.5, `inletCleatGapLeft` 9.5, `inletCleatGapRight` 13.6. Shell only: `inletHoleClearance` 0.5, `inletEdgeClearance` 6 (min wood, checked).
- Board parameters (defaults; measure on arrival): `pcbLength` 25, `pcbWidth` 11, `pcbThickness` 1.6, `pcbMargin` 1, `usbWidth` 8.94, `usbHeight` 3.26, `usbLength` 7.35, `usbOverhang` 0.5, `usbAxisAbovePcb` 0.8, `topHeight` 7, `bottomHeight` 1.5, `terminalWidth` 11, `terminalDepth` 7.5, `terminalHeight` 10. Face: `recess` 1, `overmoldWidth` 13, `overmoldHeight` 7.5, `faceChamfer` 0.5, `usbClearance` 0.15, `sillLength` 1. Cradle/clamp: `boardFit` 0.2, `wallThickness` 2.4, `backstopHeight` 1.2, `backstopLength` 1.5, `backstopRamp` 3, `clampOffset` 12, `clampWidth` 8, `clampThickness` 3, `clampPreload` 0.2, `insertDiameter` 4.2, `insertDepth` 6, `screwClearance` 3.4, `tailLength` 12.5, `tieWidth` 5.5, `tieHeight` 2.4. Frame: `backY` 150, `backThickness` 6, `floorZ` 6, `cleatTopZ` 18, `cleatDepth` 12.
- Design notes:
  - Pull-out: inside the 13 x 7.5 overmold counterbore (depth = recess) the web in front of the PCB edge is only `usbOverhang` (0.5) thick whatever the recess; the brief's "overhang + recess >= 1.2" only holds outside it (1.5). A 1.0 sill under the PCB front edge stiffens that web (no bottom components in the first 1 mm of the board). Plug-in: PCB rear edge on 2 rail bumps.
  - Clamp: 1-screw strap, preloaded cantilever (feet 0.2 into the PCB margins; evCollision skips that pair on purpose).
  - Print: face down, no supports; checked on the print STL: the only steep down-facing areas are the counterbore web bridge (64.6 mm2), the tie tunnel roof (2.4 span), horizontal insert holes and the bumps' stop faces (2 x 1.2 x 1.2). The 45 deg lead-ins mean the cleat gap is only filled at Y <= 136.6 under the nose. 43.7 tall on a ~130 mm2 first layer: brim / mouse ears advised.
- Shell (`shell.fs`, `FMziimpNurTH6ve_0`, Shell FS microversion / namespace `cc0ae6fc4d4f27e67e2c6e88`, 90 parameters, status OK): removed `inletWidth/Height/ScrewSpacing/ScrewDiameter` and the inlet screw holes; U7 hole from the nose params (`inletHole`), checked >= `inletEdgeClearance` from U7's edges (`u7EdgeStrips`) and still in the vent check; bottom back cleat split into "W2 Cleat back bottom L" (X 6..428) and "W2 Cleat back bottom R" (X 451.1..476.6); U6 countersunk holes `u6CskHoles` = holder holes + P17 (437.5, 132) and (437.5, 118.5), also used for the buck slot clearance check; `buckSlotY` 100 -> 75.
- Holders (`holders.fs`, `FZiL8ie5AoDj76E_0`, Holders FS microversion / namespace `7ef4208fa142677404a86451`): `buckY` 75 -> 50: REF 12V buck converter now X 395..445, **Y 50..100**, Z 6..31. Status OK (no collision warnings).
- Clearances (bounding boxes across all tabs + construction): P17 to bottom cleat pieces 0.5 each side; to U7 hole 0.5 per side; sits on U6; right side cleat 14.0; right side panel 26.0; P1 R cup 5.4 (Z; cup starts at Z 32) / P17b 2.5; buck 6.3 (Y: 100 vs 106.3); buck to P1 R cup 6.6 (X), to P13 C clip 25; nearest intake vent 30.4 from the U7 hole (vent_preview.py geometry); U7 hole to U7 bottom edge 6.6. Buck slots (Y 75) keep >= 4 from every U6 hole (shell check). Nothing but U7 itself lies behind Y 144 except the nose (constant section), so U7 still lifts straight off.
- Assembly 1: added instances P17, P17b, W2 Cleat back bottom R, REF 12V buck converter, REF PD trigger PCB / USB-C receptacle / DIP / screw terminal (identity transforms). Note: the assembly holds per-part instances, not whole studios; several are stale (P7, P9, P10, REF 12V adapter, P2 grilles); P15 mitre blocks are not instanced.
- Renders: `renders/v7_p17_back.png` (U7 lower right, az 180 el 10), `v7_p17_back_close.png` (inlet face in U7), `v7_p17_inside.png` (from inside, board refs shown), `v7_p17_pocket.png` (empty pocket, rails, bumps, tail, clamp), `v7_p17_inside_top.png`, `v7_p17_iso_rear.png`.
- Exports (`exports/build-b/`): `P17_usbc_inlet_insert{,_print}.stl`, `P17b_inlet_clamp{,_print}.stl` (installed frame / print orientation, mm).
- Document microversion after this work: `63cc008402a700a751b292c4`.

## P17 reworked for base-down printing + board photo (2026-11-28)
- User approved: P17 prints **base down** (installed orientation, U6 face on the bed). The face-down 45 deg tapers are gone; the cradle fills the whole bottom-cleat gap up to Y 144 again (full U7 stop, 0.5 to each cleat piece).
- The nose can't print flat-bottomed base down (its underside would be a 6 mm cantilever over U7's wood), so it has a **chin**: underside slopes down 6.3 over U7's 6 mm thickness (46 deg) from the face's bottom edge. The U7 hole clears it, so ~6.8 mm of chin shows below the face inside the hole. New shared parameter `inletNoseChin` 6.3 (shell + P17). To keep >= 6 mm of wood under the hole, the inlet moved up and slightly left: **receptacle axis X 435, Z 26** (was 437.5, 20). **U7 hole 19 x 20.5**: X 425.5..444.5, Z 12.6..33.1 (6.3 wood below, 27.9 to the nearest vent). Face still 18 x 13.2. Cleat pieces now X 6..425.5 and 448.6..476.6; U6 bolts (435, 132) and (435, 118.5).
- Openings: counterbore corners cut at 46 deg (flat roof 10, mirrored at the bottom), board tunnel roof corners cut likewise (flat roof 10), receptacle opening keeps its 9.24 flat roof; face chamfer is now a ruled cutter (0.5 on the face, 0.48 deep, `inletFaceChamfer`) following the octagonal counterbore. Insert holes vertical (U6 from below, clamp from above).
- Board photo (top-mount receptacle, SOIC-8 + legs under the board): `usbAxisAbovePcb` 0.8 -> 1.63 (top-mount), `bottomHeight` 1.5 -> 2.0; new `railStart` 7 (rails start behind the receptacle's legs; full-width relief in front); the sill is now optional (`sillLength` 1, 0 = none) and only between the receptacle legs (usbWidth / 2 - 1). Rails = `pcbMargin`, bumps = `backstop*`: all retunable.
- Print check on the exported print STLs (script: facets with normal z < -0.7 above the bed, grouped): P17 has only flat roofs: counterbore 10.0 x 0.52, board tunnel 10.0 x 4.5 (anchored on 3 sides), receptacle opening 9.24 x 0.5, zip-tie tunnel 5.5 (16.2 long), 2 U6 insert hole ends 4.2. P17b (top down): none.
- P17 on the bed: footprint 22.1 x 37.7 (bbox; ~680 mm2), height 26.6; overall 22.1 x 43.7 x 26.6. P17 X 426..448.1, Y 106.3..150, Z 6..32.6; P17b X 429.5..448.1, Y 132.5..140.5, Z 24.2..34.7.
- Clearances: cleat pieces 0.5; P1 R cup 3.5 (P17 and P17b, in X); right side cleat 16.5; buck 6.3 (Y); U7 hole 0.5 around the nose + chin.
- IDs: IO plates FS / both IO plates feature namespaces `a0ec08523bd5134460e2f704`; Shell FS namespace `92fdbe7cc37b42f108e3f6ba` (91 parameters); all OK. The P17 assembly instance broke when the part regenerated and was re-added (P17b / REF instances survived). Document microversion `40cad62d81ffe45c25e4fdc9`.
- Re-exported `exports/build-b/P17_usbc_inlet_insert{,_print}.stl` (print = installed orientation, centred) and `P17b_inlet_clamp{,_print}.stl`; re-rendered all `renders/v7_p17_*.png`.

## P17 printed on its back (2026-11-28, later)
- User: print P17 with the rear end (Y 106.3 face) on the bed and the outer face (Y 150) on top; base-down (chin) and side printing ruled out. Redesigned around that; `inletNoseChin` removed from both features.
- Shared values changed: **inletZ 21** (was 26; inletX stays 435), **inletNoseHeight 16** (was 13.2: with the top-mount receptacle and 2.0 bottom parts, a 13.2 nose left only 1.1 mm under the board relief). **U7 hole 19 x 17**, X 425.5..444.5, Z 12.5..29.5 (6.2 wood below, 27.9 to the nearest vent). **Visible face 18 x 16.** Unchanged: U6 bolts (435, 132) / (435, 118.5); cleat gap X 425.5..448.6 (left 9.5, right 13.6).
- Geometry: the body is one U-channel prism from Y 144 to the rear end (left wall flush with the nose, rails and relief run to the end, no tail step), right shoulder with a 45 deg rear taper, 45 deg lip from the wall tops up to the nose top, 45 deg corbels narrowing the channel under the nose roof to 10, plain rectangular counterbore (corner chamfers removed), face chamfer 45 deg. Sill: `sillLength` flat + 45 deg ramp, new `sillWidth` 7 (between the receptacle legs, 0 = none). Bumps: stop face up in print, ramp 22 deg. Insert holes are horizontal teardrops peaked towards the face. Zip tie: 2 floor slots + tunnel under the floor (the channel walls now run to the end).
- Print check (`*_print.stl`, rotated so -Y is down; facets with normal z < -0.7 above the bed): sloped faces all at 45.0 deg (max |nz| 0.708): shoulder taper, lip + corbels, sill ramp, 3 teardrop peaks. Flat roofs: nose roof 10.0 x 6.1 between the corbel tips (Y 144); PCB front-edge web (Y 148.5) 11.4 x 7.5 region minus the opening and the sill = pieces <= 2.2 wide beside the sill, the PCB stop strip as a 1.45 mm ledge off the sill, 1.08 beside the opening; zip tie tunnel + slots roof (Y 114) spans <= 2.4. P17b (top down): none.
- Bed: 231 mm2 U-shape (17.1 x 20.7), print height 43.7, part 22.1 x 23 x 43.7 -> brim advised.
- Clearances: cleat pieces 0.5; P1 R cup 3.5 (X) and 3.0 (Z, P17 top Z 29); P17b to cup 2.3 (Z); buck 6.3; right side cleat 16.5.
- Clash warnings: evCollision results are plain maps, so `getProperty` on `clash.targetBody` failed inside the feature (only when a clash existed, which is why it never showed before); `warnInletClashes` now checks named targets one by one. Verified with a deliberate clash (clampOffset 20 -> "P17b inlet clamp collides with REF screw terminal block"). The Holders feature has the same latent pattern (`buildReferences`).
- IDs: IO plates FS namespace `9c8f5378c9697da5985415e3` (P6 + P17, both OK), Shell FS namespace `9f4df680ce3b829dac8de897` (90 parameters, OK). P17 assembly instance re-added again (part regenerated). Document microversion `35194a3a5591d746f8134903`.
- Re-exported `exports/build-b/P17_usbc_inlet_insert{,_print}.stl` (print = on its back) and `P17b_inlet_clamp{,_print}.stl`; re-rendered `renders/v7_p17_*.png`, plus `v7_p17_print_orientation.png` (rear end / bed side).

## U7 wood screws, optional pull tab, Holders warnings (2026-11-28)
- Shell (`shell.fs`, Shell FS namespace `51b6fb1fbdfb730f8fee209e`, 96 parameters, OK; Holders FS namespace `ea87a095b11f99a878a89e17`; document microversion `a8ccfffb6a7b2444904ca406`): U7 fasteners are now countersunk 3.5 x 16 (#6) wood screws into the hardwood cleats. `screwClearance` 3.4 -> 4.0, new `screwCskDiameter` 7.2 (90 deg, `cskAngle`, outer face, via `cutCountersinks`); cleat pilots `screwPilotDiameter` 2.5 / `screwPilotDepth` 12 replace `insertPilotDiameter` / `insertPilotDepth` (M3 insert pilots gone). Screw positions unchanged: top/bottom cleats X 123.65 / 358.95 (Z 255.44 / 12), side cleats X 12 / 470.6 at Z 75.86 / 191.58. New check `screwEndDistance` 15: every screw on the bottom cleat stays >= 15 from a piece end. Countersink edges are >= 6.97 from the nearest vent (top-cleat screws).
- Pull tab: implemented but **off** (user reconsidering; maybe a top pusher instead): `pullTabWidth` 0 = none (planned 22), `pullTabX` 241.3, `pullTabNotch` 1.5, `pullTabCleatGap` 30. With it on, U7 gets the notch at its bottom edge and the bottom cleat a 30 gap (tested: pieces 220.3 / 169.2 / 28, screw end distances >= 66.5). Bottom cleat pieces are now built generically from the gaps (`bottomCleatPieces`) and named with their length ("W2 Cleat back bottom 1 (419.5 long)", "... 2 (28 long)").
- Top-cleat pusher spot X 241.3, Z 255.44 (cleat back face, Y 144): free; nearest screws 117.65 away, nothing else there.
- Holders (`holders.fs`): P13 tie anchor X is now a parameter `tieAnchorX` (default 240, unchanged position). Warnings fixed: they were reported on sub-operation ids (`id + "buck"`, `id + "ref"`...) and never showed on the feature, and reading the name of a clashing body failed inside the feature. All 11 `reportFeatureWarning` calls now use `topId(id)`; the buck clash check goes body by body and labels the other body by name or, failing that, by its centre. Tested with buckX 340: "REF 12V buck converter collides with the holders part centred at (365, 75, 12)" (the C clip); back to buckX 395: OK, no warnings. Docking / screen stack / speakers may have the same sub-id warning issue (not checked).
- Render: `renders/v9_back_screw_csk.png` (countersunk screw at (123.65, 12)), `renders/v7_p17_back.png` re-rendered.

## Rigid PinSim joint: 4 hidden #8-32 bolts replace the hooks (2026-11-28)
- User: the PinSim and the unit are bolted rigidly (lifting either lifts both). P11 hooks and P12 receivers removed, with their U3 slots and countersunk receiver holes.
- Docking (`docking.fs` rewritten, same type `buildBDocking`, feature `FQf2nK6N3TyaPnW_0`, Docking FS namespace `ba606b8210d4efd355b32fb2`, 41 parameters, status OK, no warnings).
  - Per bolt: #8-32 socket head cap screw 3/4" (9/64" hex) + washer 16 OD on U3's inside face, U3 4.6 hole, **P11 docking spacer** (printed ring 16 OD x 2, bore 6.8 = T-nut barrel 6.4 + `spacerBoreClearance` 0.4, so the 2 mm of barrel sticking out of the PinSim back fits inside it), PinSim back 6.4 hole, #8-32 four-prong T-nut (barrel 6.4 x 8, flange 19 x 1.5) pulled in from outside with a screw and washers.
  - Bolts (X, Z): high **(100, 69.25) (382.6, 69.25)** (old hook bolt holes; the 87.25 row would put the 19 mm flange into the PinSim's top panel, ~90 underside at the back, and the washer within 1 mm of U3's top); low **(26.3, 25) (456.3, 25)**, centred in the 18..32 Z window between the bottom back cleat and the P1 cups.
  - Parts: "P11 Docking spacer high L / high R / low L / low R"; with `showRefs`: REF PinSim back panel, REF U3 front, and per bolt "REF #8-32 screw", "REF washer", "REF #8-32 T-nut". `showDriverPaths` (off) adds 6 mm "REF driver path" cylinders from the head to Y 150 (built last so part ids don't shift).
  - Parameters: frame (`sheetT`, `gap`, `unitW`, `unitDepth`, `u3Height` 96.25, `cleatSize`), PinSim (`pinsimBackT`, `panelH`, `pinsimBottomT` 6, `pinsimSideT` 6.35, `pinsimTopInnerZ` 90, `screwTipRoom` 10, cable hole), layout (`jointBoltHighX/Z`, `jointBoltLowX/Z`, `jointBoltClearance` 4.6, `edgeMargin` 2), hardware (`screwDiameter` 4.17, `screwLength` 19.05, head 7 x 4.2, washer 16 / 4.6 / 1.6, `tnutHoleDiameter` 6.4, `tnutBarrelDiameter` 6.4, `tnutBarrelLength` 8, `tnutFlangeDiameter` 19, `tnutFlangeT` 1.5, `driverDiameter` 6), spacer (`spacerOD` 16, `spacerBoreClearance` 0.4).
  - Warnings (all collected and reported once on the feature id; the old file reported against sub-ids `id + "hookL"` / `id + "rcvL"`, so they never showed): barrel longer than PinSim back + gap (hits U3), spacer ring < 4, clearance hole / washer bore not larger than the screw, thread engagement < 1.5 D, screw tip past `screwTipRoom`; per bolt: T-nut flange vs PinSim bottom / sides / top / cable hole, washer vs U6 / sides / U3 top / cable opening, driver line vs the U7 cleats; evCollision (INTERFERE / containment) of each spacer, T-nut, screw and washer against the REF panels and each other, checked target by target (screw-in-T-nut and barrel-in-hole contacts left out on purpose). Tested: `tnutBarrelLength` 9 -> barrel warning + "T-nut ... collides with REF U3 front" x4; `jointBoltLowZ` 12 + `jointBoltHighZ` 87.25 + `screwDiameter` 7 -> flange / washer / driver / collision warnings; defaults restored -> OK.
  - Stack: the default 8 mm barrel ends exactly at U3's outer face (6 + 2): zero margin, warning above that. A 3/4" screw engages all 9.5 of T-nut thread and ends 1.95 past the flange; 5/8" would still give 8.3 (> 1.5 D).
- Shell (`shell.fs`, Shell FS namespace `387f39a2cfa10936a3c2b3de`, 94 parameters, OK): `dockSlotWidth/Height/X/Z`, `dockBoltOffset/Diameter/CskDiameter` removed; U3 gets 4 plain holes from `jointBoltPositions` (`jointBoltHighX` 100, `jointBoltHighZ` 69.25, `jointBoltLowX` 26.3, `jointBoltLowZ` 25, `jointBoltClearance` 4.6). Checked on the body: 4 cylinders of 4.6 at the bolt positions.
- Clearances against the real bodies of every tab (evDistance from each screw axis, U3 and U7 excluded): low L 7.0 bottom back cleat, 8.3 left side cleat, 15.0 P1 L cup, 19.0 U6; low R 7.0 bottom cleat piece 2, 8.2 P17, 8.3 right side cleat, 8.4 P17b, 11.3 buck converter, 15.0 P1 R cup; high L 22.6 Beelink, 27 U4, 30.7 P6, 47.7 P8 front; high R 27 U4, 36 W1, 40.2 buck converter. So a 6 mm driver envelope keeps >= 4 mm everywhere; the cable path (U3 opening X 226..256 -> Beelink +X port, P16) and the bottom finger joints (washers 11 above U6, 12.3 from the side panels) are far away. Driver: 138 mm from the head top (Y 11.8) to U7's outer face, so a >= 150 mm blade.
- PinSim internals (from its SVGs, https://www.thingiverse.com/thing:4396382): side panels 6.35 thick, back panel tabs into them at Z 19.6..39.2 / 58.8..78.4 (the SVG back panel is 95 tall, the side profile 98.23; the bottom panel is not in the SVGs, assumed 6). T-nut flanges: low 9.5 above the bottom panel and 10.45 from the side panels; high 11.25 below the top panel underside; nearest buttons (X 367.6 / 403.6, ~17 forward of the back panel at their nuts) clear of the 1.95 screw tip. Unknown: anything the user mounted inside (encoder board, wiring) near the 4 flange spots.
- Assembly 1: deleted the stale Docking instances (P10, P11 hooks, P12 receivers, REF PinSim back, REF U3, REF U6 strip) and the broken Holders instances (P1 x2, P8 x3, P13 x2, REF Beelink, all with no part); added P11 spacers x4, REF PinSim back panel, the 12 REF hardware bodies, P1 x2, P8 x3, P13 x2, P16 and REF Beelink. U7 was removed for the render and re-added. Still broken from earlier changes (obsolete parts): P2 x2, P3 clamp plates x2, P7, P9 x2, REF 12V adapter; not instanced: P15 x4, P3 speaker mounts, REF bottom components.
- Exports: `exports/build-b/P11_docking_spacer{,_print}.stl` (print: flat, 16 x 16 x 2, 164.5 mm2 first layer, print_check: no overhangs). Deleted `P11_docking_hook.stl`, `P11_docking_hook_print.stl`, `P12_hook_receiver.stl`, `P12_hook_receiver_print.stl`.
- Drilling template: `exports/build-b/pinsim_drill_template.laser.svg` (1:1, 492.6 x 170 mm; red cut: outline 482.6 x 98.3, 4 x 6.4 holes, the PinSim's double-D cable hole for alignment; blue score: crosshairs, 19 flange circles, bottom / side panel lines; 50 mm scale bar; notes). Generator `pinsim_template.py`.
- Renders: `renders/v10_dock_bolts.png` (assembly from behind, U7 off, driver paths shown), `renders/v10_dock_bolts_iso.png` (az 155 el 22).
- Document microversion `291df4ce2bc89fc4798d8ddb`.

## P19 encoder tray + S1 PinSim bottom / P20 corner pieces (2026-11-28)
- Docking tab now has 3 features from the one "Docking FS" (contents = `docking.fs` + `encoder_tray.fs` + `pinsim_bottom.fs` concatenated; FS namespace `09b4812427f3cdc074f8523a`, all 3 features on it): "Build B docking" `FQf2nK6N3TyaPnW_0` (code unchanged, OK), "P19 encoder tray" `FugRh0yq1vfX50N_1` (type `encoderTray`, 69 params, OK, no warnings), "PinSim bottom" `FKhoAxmGUP0HN8a_2` (type `pinsimBottom`, 45 params, OK, no warnings). Spec: "P19 encoder tray" and "S1 PinSim bottom + P20 corner pieces" sections.
- P19 (coordinator changes during the task: USB-B envelope; then glued to the PinSim back panel instead of screwed to its floor): board centre (303, 53) on the back panel inner face, tray X 255..351, Z 30..84, 9.2 deep; receptacle top 20.6 / plug envelope 22.6 into the PinSim (Y -30.6), USB end towards -X; plug envelope X 224..259, Z 45..61. Clearances: high R T-nut flange 22.1, top panel underside 6, cable hole 6.1, plug to nearest lip 2.5. Warnings tested: BOLT_FROM_BELOW / WOOD_SCREW (through-panel warning, geometry builds), trayX 370 (flange), trayZ 60 + trayX 330; M2_5 builds clean.
- P20 corner pieces print on their front / back-wall face, not bottom down: bottom-down the 24 mm ledge would be an unsupported overhang (the panel occupies the space under it, so no gussets), and top-down the closed corner skin would roof the relief pocket with 2 free edges. On their side only 45 deg faces remain once the relief's far wall along the side wall is ramped at 45 deg (relief reaches v 19 at the top, u <= 7.5 only) and the insert hole is a teardrop.
- Edge clips: built and checked (front X 241.3, back X 180: left of the cable hole, 38.8 away), then dropped by the user (corners only; foam tape on S1's long edges if they rattle). `edgeClips` is off by default; their STLs were deleted and the SVG has no edge notches.
- Back corner pieces are 2.0 below the low T-nut flanges (Z 13.5 vs 15.5); 1.65 with a 6.35 panel. Raising `ledgeT` or `bottomThickness` past that triggers the flange warning (limit `flangeClearance` 1.5).
- Unknowns: the U6 feet are not modelled in the shell (foot marks on S1 chosen here: X 45 / 437.6, Y -117.2 / -42, 20 dia); the Z position of the PinSim's 1/4" corner sticks (6.35 x 50 in its SVG) and of the user's thin ledge strips; the real back panel thickness (docking model 6, ply likely 6.35: S1 then floats 0.35 further from the back wall, absorbed by the clearances). Measure the PinSim's inside (469.9 x 142.85 expected) before cutting S1.
- Checks without the eval endpoint (throttled, Retry-After ~2.5 h): feature states via GET features, deliberate-violation tests (WARNING expected), and on the exported meshes (whole Part Studio as one zip of STLs, 1 call): no interferences (manifold3d booleans), contacts piece/wall/S1 = 0, gaps as above.
- Inside a feature, `getProperty(NAME)` of another feature's body fails silently (the T-nut name check never fired), so P19 marks its tray with attribute `pinsimKeepout` and the bottom feature queries `qHasAttribute`; the T-nut flanges are checked analytically.
- Exports: `exports/build-b/P19_encoder_tray{,_print}.stl`, `P20_corner_piece_A{,_print}.stl` (front L / back R), `P20_corner_piece_B{,_print}.stl` (front R / back L), `pinsim_bottom.laser.svg` (4 corner notches, 4 holes). Print check: P19 flat roofs only 2-wide grooves and 4-wide tie tunnels (ok), walls < 2.4 only the 1.6 locating lips; P20 corner: 45 deg slopes only, bed 328 mm2.
- Renders (local z-buffer renderer from the STLs, no API): `renders/v11_p19_tray.png`, `renders/v12_pinsim_bottom.png`.
- Assembly 1 not updated (no instances added for P19 / S1 / P20).

## P17 roof without free corners + straight zip tie tunnel; P13 tie anchor bridge shortened (2026-11-28)
- User saw unsupported corners near the top of P17 (printed on its back). Findings on the old print STL:
  - Nose roof (print z 37.7, Y 144): a 10 x 6.1 flat bridge between the two corbel tips. Its two long edges were free: the Z 22.9 edge hangs over the receptacle tunnel, which runs on up through the nose, and the Z 29 edge is the outer top of the nose, with nothing under it inside the channel. The corbels' top 0.7 mm also floated: they start 0.7 behind U7's inner face, but the lip under them drops away at 45 deg, so the corbel bases above Z 28.3 hung in air. That left the bridge's top corners unsupported.
  - PCB stop web (z 42.2, Y 148.5): ledges <= 1.6 around the opening, but the opening's corners hung over the tunnel, which is 1.08 wider each side than the opening.
  - Zip tie tunnel + slots (z 7.9): short 2.4 roofs, but two sharp 90 deg turns for the tie.
- Fix (`io_plates.fs`, feature "USB-C inlet" `FUEpPIQfvlliWAq_1`):
  - Nose roof: corbels removed. Above the tunnel the channel cut is now a prism whose walls converge at 45 deg (gable): full width 11.4 behind Y 141.05 (`dRoof`, 0.3 clear of the top components envelope from Y 141.65 at half-width 4.5, and of P17b), ridge at Y 146.75 (`dRoofApex`) inside the nose. The in-channel part of the lip stays (45 deg in Z), so there is no flat face between the channel and the nose any more. Cost: a V notch in the nose top from Y 146.75 to Y 144 (5.5 wide at U7's inner face), inside the U7 hole. The face ring, opening, counterbore and PCB stop are unchanged. New warning if the ridge comes within 1.2 of the PCB stop.
  - PCB stop web: 45 deg wedges beside the receptacle above the PCB (from the opening's sides, |x| 4.62, out to the walls, Z 19.67..22.93, Y 148.5 -> 147.42) hold the web up to the opening's sides. The PCB slot, the leg relief and the sill are unchanged.
  - Zip tie: slots and the U path are gone. There is a **straight tunnel along X** under the floor, Y 108.7..112.2 (`tieWidth` 3.5) x Z 11.07..13.07 (`tieHeight` 2.0), with a 1.0 high 45 deg peak towards the face. It is open at both side faces (X 426 / 443.1), with a 2.4 floor bar above it and 2.4 behind it. Over it, the walls and rails are cut down to the relief floor (Z 15.47) for the tie and wires. In front, a 45 deg ramp brings the walls back to full height at Y 123.4, behind the PCB rear end (Y 123.5) and the terminal block. Behind, a 2.4 full-height stub keeps the 231 mm2 bed contact. Tie path: push straight through, then up both side faces, over the wire pair, closed on top; the head (~5 x 4 x 6) sits on the wires in the open channel. Clearances outside the side faces: P1 R cup 7.4 in X and starts at Z 32 (the tie is at Z 11..15.5); buck converter 8.7 (Y 100); bottom cleat pieces are at Y >= 132. Bolt-2 insert to tunnel peak: 1.6. New warnings: tunnel over the bumps, ramp starting beside the board. `INLET_TIE_SLOT_MM` and `INLET_MAX_BRIDGE_MM` removed.
  - Instance parameters set: `tieWidth` 5.5 -> 3.5, `tieHeight` 2.4 -> 2.0 (also the new defaults). **No shared parameter changed; the shell and the U7 hole are untouched.**
- Status: IO plates FS microversion `c9e21d9a54ba5b6f97937a01`, P17 instance namespace `...::m7d88a621abe317924eaa182e` (51 params), status OK, no warnings. The built-in clash checks (P17 vs every REF board body, P17b vs P17) pass. The P6 feature keeps its old namespace (unchanged source).
- Print check (`P17_usbc_inlet_insert_print.stl`, on its back): 9 plain 45 deg slope regions; one flat roof, the PCB stop web at z 42.2 (29.1 mm2, width 2.2, reach 1.6, all edges held except the opening's bottom edge). The nose roof and tie tunnel roofs are gone. Volume 10.50 cm3 (was 11.04); size and bed contact unchanged (22.1 x 23 x 43.7, 231.3 mm2).
- P13 (`holders.fs`, Holders feature `FZiL8ie5AoDj76E_0`, Holders FS microversion `f967dd6029fc053bfdc5349e`, namespace `...::m313b8de34a5f30d6595423e3`, 60 params, OK): the tie anchor bridge and tunnel exit ended 0.5 from U7's inner face (Y 143.5), with no room for the tie loop. New parameter `tieBridgeBackGap` 5.5: the bridge now spans Y 132.5..138.5 (6 long, 2 walls of 2 around the 5.5 tunnel); the base and screw are unchanged (Y 132.5..143.5). Warnings: bridge back closer than `tieT` + 3 (= 5.2) to U7; bridge shorter than the tunnel width. Default 5.5 instead of the suggested 4.5 because 4.5 < tieT + 3 would trigger the new warning. print_check: bridge 5.5 x 6.0, anchored both ends, ok.
- Exports: `exports/build-b/P17_usbc_inlet_insert{,_print}.stl` (print = rotated about X, rear end on z 0, centred), `P13b_cable_tie_anchor{,_print}.stl`. P17b unchanged (not re-exported). Assembly instances of P17 / P17b / P13 still resolve (part ids RCBD / RnCD / RRCD).
- Renders (matplotlib from the STL): `renders/v7_p17_fix_roof.png` (sections through the gable at Z 25 / 28, x = 0, behind the PCB stop; print-orientation views with down-facing faces in red), `renders/v7_p17_fix_tie.png` (tail sections at x = 0 / 7, section through the tunnel with the tie path, wires and head; print views).

## U7 pull tab on, P13 tie anchor moved, U6 feet (2026-11-28)
- Shell (`shell.fs`, feature `FMziimpNurTH6ve_0`, Shell FS microversion `a6347d110ae4dcda5e5e029c`, namespace `...::m0c66416b8d23dc0761a12d0f`, 101 parameters, OK, no warnings):
  - **Pull tab on**: `pullTabWidth` default 22 (instance set to 22). U7 notch 22 x 1.5 at X 230.3..252.3; bottom cleat in 3 pieces: "W2 Cleat back bottom 1 (220.3 long)" X 6..226.3, "2 (169.2 long)" X 256.3..425.5, "3 (28 long)" X 448.6..476.6. Screw end distances: (123.65, 12) 102.65, (358.95, 12) 66.55 (>= 15).
  - Removal (user's method): ribbon (~10 cm grosgrain, ~20 mm) glued to U7's inside face above the notch, below the intake vents (Z ~8..19), wrapped round the bottom edge. Screws out, pull the ribbon: the bottom swings out first, the top pivots on the top cleat; ~240 mm below the pivot the hole comes straight off the P17 nose (< 0.2 mm Z shift over the 6 mm nose, 0.5 clearance). Spec: "U7 back panel".
  - **U6 feet**: new group "U6 feet": `footX` 45, `footFrontY` 40, `footBackY` 110, `footBackRightY` 92, `footDiameter` 20, `footHeight` 3, `footClearance` 3. Same treatment as S1: 20 dia circles scored on the underside (the laser score is not in the model) + "REF foot" bodies Z -3..0, built last so the other bodies keep their ids. The shell throws if a foot comes within `footClearance` of a U6 countersunk hole (head diameter), the side / front panels or the back cleat strip; the buck slots must stay 4 from the feet.
  - **Clash resolved**: at (437.6, 110) the back right foot covered P17's countersunk bolt (435, 118.5). Moved to (437.6, 92): 5.5 from the buck slot edge (Y 76.7), 4.3 from P17's footprint (Y 106.3), 13.2 from the bolt countersink. Other feet: >= 23.4 from any U6 hole / slot, >= 24 from the outline (mesh check).
- Holders (`holders.fs`, feature `FZiL8ie5AoDj76E_0`, Holders FS microversion `3ec5895ec7e086fef21e1a7c`, namespace `...::m0893961beada24c6d117fef3`, 60 parameters, OK, no warnings): **`tieAnchorX` 240 -> 266** (default and instance). The anchor was at X 240..260.1, inside the new cleat gap. Now X 266..286.1 on cleat piece 2, screw at (271.3, 138): body 9.7 from the gap end (X 256.3), screw 15.0 from the piece end (same rule as the U7 screws), 72.9 from the U7 screw at X 358.95. Right side chosen because the tie holds the 12 V lead running along the back from the buck converter (X 395..445) to the PC's +X side (X 212; plug room to 262); the left side would sit behind the PC, off that path. `tieBridgeBackGap` 5.5 unchanged.
- Docking tab: unchanged, all 3 features OK.
- Mesh checks (exported STLs, manifold3d): P13 has no interference with any shell body or P17; feet do not overlap U6 or P17.
- Exports: `exports/build-b/P13b_cable_tie_anchor{,_print}.stl` (print = installed orientation, centred; 20.1 x 11 x 7.2, unchanged shape). Shell STLs only exported to the scratchpad for the render.
- Render (local z-buffer from the STLs): `renders/v13_pulltab_feet.png`.
- Assembly 1 not updated: the shell's bottom cleat became 3 bodies, U7 changed topology, and the feet are new, so its shell / P13 instances may need re-adding.
- API calls: 7 (2 FS uploads, 2 feature updates, 1 Docking feature list, 2 STL exports). No 429.

## P19 zip-tie strip removed (2026-11-28)
- User: ties right next to the encoder's plugs don't help; the button harness gets stick-on / glue-on tie mounts placed by hand along its run (BOM: adhesive zip-tie mounts 20 x 20, ~4, epoxy dab on raw ply).
- Docking tab, "P19 encoder tray" `FugRh0yq1vfX50N_1`: instance parameter `tieCount` 3 -> 0 (feature update only, namespace unchanged `ebdfe591badf1e2c53e694952::m09b4812427f3cdc074f8523a`). Status OK, no warnings.
- **FS not re-uploaded**: local `encoder_tray.fs` default `tieCount` is 0, the uploaded Docking FS default is still 3 until the next upload (the instance value is 0 either way).
- Tray now 96 x 46 x 9.2: X 255..351, Z 30..76 (was 30..84), board centre unchanged (303, 53). Clearances: top panel underside 14 (was 6), high R T-nut flange 22.1, plug to nearest lip 2.5, cable hole unchanged; S1 24.0 (mesh distances from the exported STLs).
- Exports: `exports/build-b/P19_encoder_tray{,_print}.stl` (print = base down: (X - 303, Z - 53, -Y - 8), centred, bonding face on z 0). Print check: 96 x 46 x 9.2, 14.44 cm3 (was 17.24), bed 3448 mm2; only flat roofs are the 5 glue grooves (2 wide, ok); walls < 2.4 only the 1.6 locating lips. Tie tunnels gone.
- Other Docking features not re-checked via the API (P19 only shrank, away from S1 and the T-nuts).
- API calls: 2 (1 feature update, 1 Docking STL zip export). No 429.

## 4 screw-on rubber feet for the bolted pair; screw policy (2026-11-28)
- User: the bolted PinSim + unit pair (~307 deep) stands on 4 screw-on rubber feet (truncated cone 18 floor / 15 top x 5, M3 head recess; assumed 15 face against the box, ~2 rubber under the head, both to confirm), only at the outer corners: PinSim front corners + U6 back corners. Each box alone tips when unbolted (accepted). Spec: "Feet: 4 screw-on rubber feet for the bolted pair", "S1 PinSim bottom + P20 corner pieces"; render `renders/v14_four_feet.png` (underside + section X 22.1).
- PinSim bottom (`pinsim_bottom.fs`, feature `FKhoAxmGUP0HN8a_2`, namespace `ebdfe591badf1e2c53e694952::m87b5432c0d4e8d7429f7cce5`, 46 params, OK, no warnings): feet centred on S1's front screws (22.1, -135.1) / (460.5, -135.1), M3 x 12 button head foot -> S1 -> P20 insert; tip Z 10 (2.0 short of the insert hole bottom, 4 engaged, roof 1.5). All 4 S1 holes plain 3.4 (back 2: M3 x 10 button head, tip Z 10). Removed `footInsetX/Y`, `footDiameter`, `footHeight`, `cskDiameter`; new `footBaseDiameter` 18, `footTopDiameter` 15, `footThickness` 5, `footRubber` 2, `footScrewLength` 12, `backScrewLength` 10, with warnings (tip vs hole bottom, engagement < 3, head vs recess, foot over the notch / collar or outside). REF feet are cones; they no longer touch the P20 collar sand allowance (mesh: 4.1 radial gap). P20 STLs unchanged (identical volume, bounds, triangle count): not re-exported. `pinsim_bottom_svg.py`: no foot circles, no countersink guides; `exports/build-b/pinsim_bottom.laser.svg` regenerated.
- Shell (`shell.fs`, feature `FMziimpNurTH6ve_0`, namespace `ebc4b7de27a81586037bb59e0::m7bc1ba833fa0f0623d9babb0`, 102 params, OK): old 4-foot layout removed (`footX`, `footFrontY`, `footBackY`, `footBackRightY`, `footDiameter`, `footHeight`). New group "U6 back feet": `footBoltX` 22, `footBoltY` 125, `footBaseDiameter` 18, `footTopDiameter` 15, `footThickness` 5, `footWasherDiameter` 7, `footClearance` 3, `footNutClearance` 1. U6 gets 2 x 3.4 holes at (22, 125) / (460.6, 125) (in `u6Cuts`, verified on the exported mesh). Checks: `checkFootBolts` (foot vs countersunk holes at head diameter and the buck slots: `footClearance`; washer vs panels / back cleat: `footNutClearance`); the buck slot check is unchanged. `u6KeepOuts` now = countersunk holes + `u6PanelStrips`. Washer 3.5 from the bottom back cleat, 12.5 from the side panels, 8.5 from P17; right foot 14.0 from P17's bolt countersink, 39.3 from the buck slot. The deliberate-violation tests of the new checks were skipped to save API calls.
- Docking FS re-uploaded (docking.fs + encoder_tray.fs + pinsim_bottom.fs): the uploaded `tieCount` default is now 0 too. "Build B docking" and "P19 encoder tray" keep their old namespaces (code unchanged).
- Screw policy (user): hex / Torx drives only; M3 into inserts / printed parts (ISO 7380 button head, ISO 10642 countersunk); imperial Torx flat head 82 deg into wood (#4 x 1/2", #4 x 5/8", #6 x 5/8" for U7), #8 Torx pan head for W1 (4.5 holes), #8-32 SHCS joint unchanged; U6 foot bolts stay M3 (recess). Hand countersinks in wood with an 82 deg bit (modelled cones stay 90 deg); U6 countersinks optional (button heads clear the floor by >= 3.3 on the 5 mm feet). Spec, parts and BOM updated.
- API calls: 8 (2 FS uploads, 2 feature updates + 2 rejected with HTTP 400 for a wrong body type, 2 STL zip exports). No 429.

## P20 insert moved towards the corner, through hole, feet the right way up (2026-11-28)
- Goal: shorten the lever from each front foot to the epoxied P20 collar (less peel on the epoxy).
- "PinSim bottom" `FKhoAxmGUP0HN8a_2` (`pinsim_bottom.fs`; Docking FS re-uploaded = docking.fs + encoder_tray.fs + pinsim_bottom.fs, FS microversion `4e2115bbfa7023953f2c50bb`; feature namespace `ebdfe591badf1e2c53e694952::m70e01b3894a5c83d7895f21c`, 48 params), status **OK, no warnings**. "Build B docking" / "P19 encoder tray" code unchanged, namespaces not bumped.
  - New parameter `cornerInsertOffset` 11.2 (insert centre from both inner wall faces, on the diagonal; was the derived (cornerRelief + ledgeSize) / 2 = 15.75). Screws/feet now at (17.55, -139.65) (465.05, -139.65), back (17.55, -19.2) (465.05, -19.2): 17.55 from the side / front outer faces, 17.2 from the back outer face. Lever to the glued collar faces 15.75 -> 11.2.
  - Limits, both now feature warnings: P20 insert wall >= `MIN_PIECE_WALL` 1.6 to the corner relief (the relief's 45 deg far wall reaches v 11.2 from Z 5.7, inside the insert pocket's Z range, so the wall is the plain u gap s - 2.1 - 7.5) -> s >= 11.2, **governs**; S1 MDF web >= `MIN_PANEL_WEB` 3 to the notch (7.8 square diagonal) -> s >= 11.12. Actual: insert wall 1.60 (mesh section), 2.0 around the 3.4 section; S1 web 3.11 at all 4 holes (mesh section). The old ledge-middle insert wall check (`ledgeSize`) is replaced.
  - Hole: insert pocket 4.2 x `insertDepth` 6 from the ledge underside (Z 6..12), then a 3.4 (`screwClearance`) through hole to the ledge top (Z 12..13.5), each with its own 45 deg teardrop peak. `MIN_INSERT_ROOF` -> `MIN_INSERT_SHOULDER` (>= 1 of clearance hole above the pocket; warning also if the clearance hole is not smaller than the pocket). `MIN_TIP_GAP` and the "tip near the hole bottom" warning are gone.
  - Screw checks: engagement >= 3 for all 4 corner screws; tip >= `minClearance` below the PinSim top panel underside (new shared parameter `pinsimTopInnerZ` 90 at the back panel, parallel to the side walls' top edge: ~57.5 above the front corners, ~87.2 above the back); the screw from S1's top to its tip (M3 major dia, temporary body) >= `minClearance` from every solid other than S1 / P20 (T-nuts, #8-32 screws, P11, P19, REF walls / flippers). Max lengths (mesh + top panel): **front ~M3 x 55 through a foot, back ~M3 x 85**; nearest modelled bodies to the screw surface: front walls 9.7, flippers 59; back T-nut flange 8.2, #8-32 screw tip 8.7. Any M3 x 16 / 20 / 25 / 30 is fine. The deliberate-violation test of the new screw check was skipped (API quota); the probe code runs on every regeneration (probes always built), and the feature is OK.
- **Feet are the other way up** (user): 18 face against the box, 15 on the floor, head recess on the floor side. Parameters renamed `footBaseDiameter` / `footTopDiameter` -> `footBoxDiameter` 18 / `footFloorDiameter` 15; the REF cone has 18 at Z 0. Foot span 8.55..26.55 from the outer faces (8.55 inside the outline). The "foot over the notch / collar" warning is removed (the foot now covers the S1 notch and the P20 collar / skin bottom on purpose: it bears partly on the glued piece once the 0.3 sand allowance is sanded flush; REF foot vs P20 overlap 5.9 mm3 = that allowance); "foot past the outer faces" kept. `renders/v14_four_feet.png` shows the foot upside down (left as is).
- Shell (`shell.fs`, U6 back feet): its checks (foot vs countersunk holes and buck slots, and the buck slot check) already used the 18 diameter (`footBaseDiameter`), now the face against U6, so the clearances stand. **Fixed locally only, not uploaded** (API quota): REF cone flipped (18 at Z 0) and parameters renamed `footBoxDiameter` / `footFloorDiameter`. The next shell upload + namespace bump picks them up (defaults 18 / 15).
- Mesh checks (Docking zip): no overlaps besides REF foot / P20 sand allowance and the pre-existing REF wall corners.
- Exports: `exports/build-b/P20_corner_piece_A{,_print}.stl` (front L), `P20_corner_piece_B{,_print}.stl` (front R); print = same convention as before ((x - cx, -(z - 6.6), y - ymin), front-wall face on the bed, centred). `pinsim_bottom_svg.py` (`CORNER_INSERT_MM` 11.2) -> `exports/build-b/pinsim_bottom.laser.svg` regenerated (4 holes moved).
- print_check (A and B): 30 x 13.8 x 30, 4.58 cm3 (was 4.60), bed 327.8 mm2, 3 plain 45 deg slopes (ramp + 2 teardrop peaks), no flat roofs. Walls < 2.4: 1.6..1.8 insert wall to the relief (by design), ~2.0 around the 3.4 section, 1.17 slivers beside the teardrop tips / shoulder step (backed by the ledge), 2.2 bottom skin (unchanged).
- Render: `renders/v15_corner_insert.png` (section X 17.55: foot 18 face up, S1, P20 stepped hole, insert, M3 x 12, M3 x 20 outline).
- API calls: 3 (1 FS upload, 1 feature update with states, 1 Docking STL zip). No 429.

## P20: thicker insert wall, tall front corner pieces (2026-11-28)
- Why: the bolted pair stands on the PinSim's 2 front corners, so all the PinSim's weight (and a kid on it) goes foot -> S1 -> P20 ledge + collar bottom -> epoxy -> walls through the 2 **front** P20 pieces; the back ones only hold S1 up.
- "PinSim bottom" `FKhoAxmGUP0HN8a_2` (`pinsim_bottom.fs`; Docking FS re-uploaded = docking.fs + encoder_tray.fs + pinsim_bottom.fs, FS microversion `9a56ad73d2326d9060a9343c`; feature namespace `ebdfe591badf1e2c53e694952::md93d858c36bc2451827e70f3`, 50 params), status **OK, no warnings**. "Build B docking" / "P19 encoder tray" code unchanged, namespaces not bumped.
- **`cornerInsertOffset` 11.2 -> 12.1** (all 4 pieces): back-piece insert wall to the relief 1.60 -> **2.50** (12.1 - 2.1 - 7.5; 2.9 around the 3.4 section), mesh sections 2.50 / 2.90. Lever foot -> glued collar 12.1 (+0.9). S1 web 3.11 -> **4.38** at all 4 holes (mesh). Screws / feet at (18.45, -138.75) (464.15, -138.75), back (18.45, -20.1) (464.15, -20.1); foot 18 face spans 9.45..27.45 from the outer faces (inside the outline). `pinsim_bottom_svg.py` `CORNER_INSERT_MM` 12.1, `exports/build-b/pinsim_bottom.laser.svg` regenerated (holes match the mesh).
- Insert wall check: warning below `TARGET_INSERT_WALL` 2.4, **regen error below `MIN_PIECE_WALL` 1.6** (hard minimum), computed per piece kind (back: ramp relief; front: capped relief). The clip insert check keeps its 1.6 warning.
- **Tall front pieces**: new parameter `frontCollarTop` 28: both collar legs of the front pieces run Z -0.3..28 (back pieces unchanged at 13.5, under the T-nut flanges). Printed on the front-wall face like before. Above the ledge the side-wall leg would hang over the relief pocket, and the old 45 deg ramp (v = 7.5 + Z - 2) would have eaten that leg completely above Z 24.5, so the front pieces get:
  - a **diagonal gusset** (new parameter `gussetWall` 2.5: inner face at u + v = 15 + 2.5 sqrt(2) = 18.54, Z 6..28) that the side-wall leg prints on;
  - the relief's far wall **capped at u + v = 15** (a 45 deg roof in print, anchored on the gusset). The relief still covers the 7.5 square over the full height (open at the top); the cap also makes the front insert wall **4.41** (nearest relief point = its corner (7.5, 7.5)).
  - checks (feature): `frontCollarTop` below the ledge top -> error; gusset past the collar legs; collar tops within `minClearance` of the top panel underside at the front wall (Z 54.7: 26.7 clear); a front screw poking out above the ledge within `minClearance` of the gusset (gap 2.5 to the screw surface).
  - Docking model (mesh `min_gap`): front pieces 42.7 from the flipper bodies, nothing else within 100. Back pieces: 2.0 to the low T-nuts (unchanged). Overlaps: only REF foot / P20 sand allowance (1.65 mm3) and the pre-existing REF wall corners. No old ledge strips near the front corners (user). No glue grooves on the bonding faces (there were none).
  - **Glue area per front corner 589 -> 1141 mm2** (front wall 328 -> 654, side wall 262 -> 487; x 1.94). Back pieces keep 589.
- **4 STL shapes** (`exports/build-b/`, installed + `_print`): `P20FL_corner_front`, `P20FR_corner_front`, `P20BL_corner_back`, `P20BR_corner_back`. Old `P20_corner_piece_A/B{,_print}.stl` deleted. Print orientation: front-wall / back-wall glue face on the bed (front: (x - cx, -(z - cz), y - ymin); back: (x - cx, z - cz, ymax - y)), centred in X.
- print_check `--walls`: front 30 x 28.3 x 30, 7.21 cm3, bed 654 mm2; back 30 x 13.8 x 30, 4.58 cm3, bed 328 mm2. All: 3 plain 45 deg slopes (ramp or cap + 2 teardrop peaks), no flat roofs. Walls < 2.4: 2.2 skin, 1.2 teardrop-tip / shoulder slivers (as before); back pieces also a 0.9..2 tongue where the ramp meets the ledge underside (same ramp as before; in v15 it merged with the 1.6 insert wall in the section listing).
- Render: `renders/v16_tall_front_corners.png` (iso of front L + a back piece from inside and from the wall side; section X 18.45 through the front L screw axis).
- API calls: 5 (2 FS uploads, 2 feature updates, 1 Docking STL zip). The first update regenerated with ERROR: the new insert-wall check divided by zero on a degenerate (zero-length) edge of the capped relief section; fixed (`segmentDistance` handles it) and re-uploaded. No 429.

## Batch v17: round U3 opening, narrow W1 on U4 cleats, stepped bridges, P3 glue grooves, U6 button heads (2026-11-28)
- **U3 cable opening** (`shell.fs` + `docking.fs`): 25 dia circle at (241.3, 20.6) on the PinSim's 21 mm hole; `usbWidth` / `usbHeight` (shell) and `openW` / `openH` (docking) replaced by `usbDiameter` 25 in both, `usbZ` 20 -> 20.6 (default and instance). Docking's REF U3 cut is a cylinder and the washer check is circle-to-circle (washers >= 170 away). Mesh: hole centre (241.30, 20.60), r 12.49..12.50. Circle Z 8.1..33.1: **2.1 of U3 above U6's top**; the whole circle sits over a U6-owned finger of the U3/U6 joint (X 222.7..259.9), so that 2.1 strip rests on the finger end (new shell check: >= `U3_MIN_WEB_MM` 2, throws). P16 (X 216..226): 2.8 from the circle in X-Z (was 0.3 from the 30 x 20 rectangle); holders.fs had no check on the rectangle. Spec "U3 front face" no longer mentions the P10 garage / USB-A socket.
- **W1 + carrier cleats** (`screen_stack.fs`, `shell.fs`): side-wall carrier cleats removed; 2 cleats 12 x 9 x 103 glued to U4's back at u 100.5..112.5 / 370.1..382.1 (`carrierCleatU` 106.5 mirrored), v 55..158 (instance values set: V0 55, V1 158, screws v 65 / 148, pilot 3.2). Gaps from the meshes: P3 3.10, P4 3.05 each side (P3 u <= 97.4 / >= 385.2, P4 u 115.55..367.05); 5.8 below the P15 blocks (v 163.8 on U4's back), 8 above P6 (v <= 47). W1 narrow: u 100.5..382.1 x v 15..172 (281.6 x 157), flush with the cleats' outer faces; speaker cutouts gone; ribbon slot kept (P4's ribbon notch + P5); **lower-left corner notch kept** (u < 112.6, v < 50): W1's edge at 100.5 is inside the I/O keep-out where the amp board hangs on the pot (the requested u 104..378 would not reach the screws, which sit on the cleats' centrelines at 106.5 / 376.1). Screen stack checks (warning): cleat gaps to P3 / P4 >= 1.5, P4 / P5 / cleats inside W1, screws >= 8 from the cleat ends, screw tip >= 1 from U4 and >= 5 in the cleat. **Screws #8 x 1/2"** (not 3/4": 19.05 > W1 6 + cleat 9, the tip would hit U4 by 4; 5/8" by 0.9): 6.7 in the cleat, tip 2.3 from U4. P5 unchanged on W1 (76 / 94.6 from the side edges). Laser files from `w1_svg.py` (same numbers as the FS defaults): `exports/build-b/w1_carrier_plate.laser.svg` (front face up), `exports/build-b/w1_cleat_jig.svg` (1/8" MDF body + plug registering in the screen window; usage in the spec's "Screen stack").
- **P6 stepped bridges** (`io_plates.fs`, `ioPlates`): new `layerHeight` 0.2; `cutSteppedBridges` adds per hole a layer-1 slot (hole width, wall to wall along the pocket's shorter side) and, for round holes, a layer-2 square; `checkRoofLayer` warns if a roof is off a layer boundary. **`potWebT` 2.5 -> 2.6** (roof 6.5 -> 6.4; default and instance); jack web 2.0 (roof 7.0) and USB web 2.0 unchanged. Pot tab (off) and the FRONT_CSK snout / ear holes are handled too. Snap-in clip roofs (3 x 18 at z 7, STL (-14, -1) / (11, -1)): no hole in them, the cutout spans the full pocket height, so they are plain 18 mm bridges along y anchored at both pocket ends (kept).
- **P17** (`usbcInlet`): `tieWidth` default 0 = no zip tie (instance set to 0): tunnel and the cut-down walls / ramp gone, walls and rails full height to the rear end; tie warnings only when a tie exists. Bed contact 231.3 mm2 (unchanged). PCB stop: one-layer stepped bridge over the receptacle window (`layerHeight` 0.2 here too; the window runs wall to wall across the PCB slot at Y 148.5..148.7; wedges now start exactly at the stop face). Volume 10.50 -> 11.24 cm3.
- **P3** (`speakers.fs`): `glueRelief` replaced by a flat land over the zone + `moatWidth` 1 / `glueGrooveDepth` 0.5 / `glueGrooveWidth` 2 / `glueGroovePitch` 7 (13 open-ended grooves along u); insert check uses the groove depth (1.5 in front of the inserts). Volume 28.10 -> 28.86 cm3.
- **U6 without countersinks** (`shell.fs`): `U6_BOLT_HOLES` / `u6BoltHoles` plain 3.4; new `u6HeadDiameter` 5.7 for the foot and buck-slot clearance checks (right foot now 14.6 from P17's bolt head). Side-panel (P1) and U7 countersinks unchanged. holders.fs / io_plates.fs had no geometry assuming a head from below; all U6 screws M3 x 10 button head: 4 mm in the inserts (pockets 6), P8 back rail into nuts with the tip flush with the PC's underside.
- **Holders** (`holders.fs`): `peakedHole` / `teardropInsertPocket` (45 deg peaks both ways along X); P16 and P13 C clip insert pockets peaked; **P13 C clip** gets an insert (8 tall screw boss 1 clear of the ring; it had a top countersink through a 3 mm base); **P8 clamp bar printed on its side** (X face on the bed, 1174 mm2, no brim), its 3 holes peaked (the head bore stays: the #4 head sits 8 above the cleat); **P1 handhold cups printed on their back** (closed end on the bed, 3593 mm2): no cavity bridge; cavity reshaped (`cavityR` 12 -> 15, default and instance; closed end = R14.5 scoop `endRadius`, replacing `endChamfer` / `endFillet`); 45 deg flange support (solid to the boss ends, then a ~13.3 frustum clipped to the flange outline, `flangeSupportTaper`). Finger room 22 unchanged; volume 46.96 -> 68.94 cm3; mesh gaps: back side cleat 1.0, all else >= 13. Section render `renders/v18_cup.png`. (An intermediate fillet-only fix was uploaded first and superseded.)
- Shell REF feet: the local flip / rename (`footBoxDiameter` 18 at Z 0, `footFloorDiameter` 15) is now uploaded (mesh: 18.00 at Z 0, 15.00 at Z -5).
- IDs (all OK, no warnings): Shell FS mv `832c4f72b7aed4183236b196`, feature ns `...::m63bf6edd4db23b7f17efd26c` (103 params); Docking FS `5fe372d18acc161a687c5167`, "Build B docking" ns `...::m6772bdd770fcc73f234a2509` (P19 / PinSim bottom not bumped); Screen stack ns `...::m91a3a0ad38bf54b92f2eb2d2` (65); IO plates FS `760fa3d7072bed7d339dd402`: P6 ns `...::m268791859ac4d1f0340cb848` (58), P17 ns `...::m5e5ccdf8609702d260958756` (52); Speakers ns `...::m7632b5629c888a9668bab292` (33); Holders FS `e14ca851a77144c20f78c6a8`, ns `...::m06fc89305303dfce56f1b395` (59). Document microversion `643be853403abd76de14f63b`. Assembly 1 not updated (W1, cleats, U3, P3, P8 clamp, P13, P16, P1 regenerated with new topology: their instances may need re-adding).
- Exports (`exports/build-b/`, print transforms recovered from the old file pairs): `P6_front_io_plate`, `P17_usbc_inlet_insert`, `P3_speaker_mount` (L), `P13a_cable_clip_c`, `P16_cable_anchor`, `P1L_handhold_cup/R` (installed + `_print`; new print transform: closed end on the bed, z = -X for L / +X for R), `P8c_pc_clamp_bar` (new print transform: (Y, Z, X), X face on the bed). Screen stack not exported (W1 is laser-cut from the SVG; P4 / P5 unchanged).
- Checks (`print_check.py --walls --slicer`, thresholds 40 and 30, all 21 print files): see the final table in the batch report. P1 (on its back): supports-off clean, supports-on clean at 30; at 40 it flags the 4 hip corners of the 45 deg flange support (35 deg hip lines between two 45 deg faces), judged OK. Clean with supports on: everything else except P6 (stepped-bridge layer-2 strips 0.8 / 3.4 wide and the square corners: anchored, by design), P17 (45 deg lip at z 37.6 at 40 only; the window step's 1.08 x 3.56 layer-2 bridges show as overhang perimeters beside the z 42.2 bridge) and the P20 back pieces (not in this batch: a free overhang zone at z 11.6, worth a look).
- Render: `renders/v17_screen_unit_batch.png` (behind U4 without / with W1, U3 opening vs the PinSim hole, P6 jack / pot and P17 window sections).
- API calls: 30 (11 FS uploads, 11 feature updates, 2 evalFeatureScript (1 rejected with HTTP 400), 6 STL zips). The extra uploads came from 2 failed holders attempts, the P17 window step and the P8 / P1 follow-ups. Holders failed twice first: non-contiguous op ids (boss added after the cuts), then a non-manifold union (boss face tangent to the ring). No 429.

## Batch v19: U3 finger under the cable opening, short P17 tail, capped P20 back reliefs (2026-11-28)
- **U3/U6 front-bottom joint** (`shell.fs`, "Arcade shell" `FMziimpNurTH6ve_0`): the count of this joint only is now `fingerCountAround`: the odd count nearest `fingerTarget` (35) whose U3-owned (odd-index) segment covers the cable circle's X range with >= `U3_FINGER_MARGIN_MM` 3 each side; throws if none. `fingerSegments` = `equalFingers(count)` with the old nearest-odd count for the other joints (unchanged). Result **15 x 32.17** (was 13 x 37.12): U6 owns the 2 ends, the middle finger **X 225.21..257.39 is U3's**, 3.59 beside the circle each side. The web check uses `u3BottomUnder` (Z 0 under a U3 finger, U6's top under a U6 one): **8.1 of U3 below the opening** (was 2.1). Mesh: U3 fingers at X 32.17..64.35, 96.52..128.69, 160.87..193.04, 225.21..257.39, 289.56..321.73, 353.91..386.08, 418.25..450.43; U3 reaches Z 0 at X 241.3; hole Z 8.1..33.1. Re-checked: the U6 front holes (P8 front 121.5 / 200.5, P16 221, all Y 10.5) keep 2.8 to the joint line Y 6 whoever owns the segment (unchanged worst case); everything standing on U6 (P8 cradle front, P13 / P16 clips) is behind U3's inner face (Y 6), so the finger layout doesn't reach it; feet are at the back corners; the low joint bolts (26.3, 25) / (456.3, 25) sit over U6's end fingers and 16.7 above the joint top (washers 11 above U6), unchanged; the I/O area is on U4.
- **P17 short tail** (`io_plates.fs`, "USB-C inlet" `FUEpPIQfvlliWAq_1`): `tailLength` 12.5 -> **0.5** (default and instance; lower bound 6 -> 0), `inletBoltY2` 118.5 -> **122** (default and instance, in P17 and the shell). Body Y **118.3..150** (was 106.3), print height **31.7** (was 43.7), bed contact **231.3 mm2** (unchanged U-section, brim), 8.46 cm3 (was 11.24). Bolts (435, 132) / (435, 122), 10 apart; rear insert pocket Y 119.9..125.0 at Z 8 (mesh): **1.6** to the rear face (bolt-in-base check now has a 1e-9 tolerance for the exact minimum). PCB stop on a layer boundary (151 layers). Wires leave the terminal (d 19..26.5) over the open rear end; 18.3 to the buck converter (Y 100). Shell: U6 hole moved to (435, 122) (mesh); `checkFootBolts`: right foot 13.9 from that head (>= 3), buck slots far. print_check: same zones as v17 shifted 12 down (stop-web bridge z 30.2 with the window-step perimeters beside it; support-on 45 deg lip at z 25.6), walls < 2.4: the 1.6 clamp insert wall and the 2.2 face rim, as before.
- **P20 back pieces** (`pinsim_bottom.fs`, "PinSim bottom" `FKhoAxmGUP0HN8a_2`): the relief cap (u + v = 2 `cornerRelief` = 15) now applies to all 4 pieces (gusset still front only: on the back pieces it would sit inside the ledge). `reliefGap` / `insertWall` lose the `isCapped` flag; one insert-wall check for all pieces. Back insert wall 2.5 -> **4.41** (mesh 4.41 / 4.81); back glue 589 -> 598 mm2; volume 4.58 -> 4.82 cm3; height 13.5, strip pocket 7.5 square, T-nut clearance 2.0 unchanged. Before upload, a local manifold3d model of the old back piece reproduced the old checker results exactly (4.585 cm3, same zones), and the capped one came out clean. print_check (exported back L / R): **supports-off clean** (the free 4.1 mm perimeter at z 11.6 and the 0.92 tongue are gone); supports-on only a 2.1 x 0.5 contact at z 11.6 = the 0.5 mm stub where the ramp still meets the ledge underside next to the side-wall collar (u 3..3.5), anchored on the collar: fine.
- IDs (all **OK**, no warnings): Shell FS mv `b4c5c6e824d56599ade9aec3`, feature ns `ebc4b7de27a81586037bb59e0::m36b22ace742d733484363252` (103 params); IO plates FS mv `d3ff8f0ef42aab28f47e090e`, P17 ns `ea402c0ff13aee43f388607ff::mbe79a24ebc04f5784f2c8c7b` (52; P6 not bumped, code unchanged); Docking FS mv `4d5280d2ac1bc27ae2069964`, PinSim bottom ns `ebdfe591badf1e2c53e694952::m37be623db716e5a44bfb006a` (50; Build B docking / P19 not bumped, code unchanged). Document microversion `cf24c0c9c9f8f95e7f90d56c`. Assembly 1 not updated (U3, U6, P17, P20 back have new topology).
- Exports (`exports/build-b/`): `P17_usbc_inlet_insert{,_print}.stl`, `P20_corner_back_{L,R}{,_print}.stl` (same print transforms as before: P17 rear end on the bed, P20 back-wall face on the bed). P17b unchanged.
- Render: `renders/v19_batch.png` (U3/U6 joint front view at the opening with the old fingers dashed; P17 from +X, old outline dashed; P20 back L sections, old vs capped).
- API calls: 9 (3 FS uploads, 3 feature updates with states, 3 STL zips: IO plates, Docking, Shell for the U3/U6 mesh check). No 429.

## P1 cups: rim + insert lobes instead of the full flange, mouth flush with the slot; one-sided hole peaks (2026-11-28)
- **P1** (`holders.fs`, `buildHandholdCups` + new `mouthTool` / `insertLobe` / `stadiumRegion` / `extrudeRegion`; `flangeSupportTaper` and `rectRegion` removed). Printed on the back as before (closed end on the bed, same print transform).
  - Panel side: the 92 x 68 flange and its full support are gone. Now a **2 mm rim** around the cup (`flangeSide` reused as the rim width; plate `flangeT` 4, then a 45 deg chamfer 0.5 into the cup wall) and **one lobe per insert**: a stadium of `bossDia` (default and instance **9 -> 11** = old boss + 2) from the bolt towards the nearest point of the cup outline, straight X 6..14 (insert 6 + `BOSS_FLOOR` 2; insert wall 3.4, new warning < `MIN_INSERT_WALL` 2.5), then an oblique loft sliding 1 mm towards the cup per mm of depth until its trailing end is 0.5 inside the cup outline (X 28.8 < 31). Bolt positions unchanged ((Y 47 / 123, Z 38 / 94); `flangeExt` now only sets the bolt rows).
  - **Mouth flush with the side slot** (coordinator / user requests): at X 6 the cavity is the slot stadium + 0.2 (`MOUTH_SLACK`; mesh within 0.014). The slot faces continue for a 1 mm land (`mouthLand`), then an R6 concave fillet (`mouthRadius`, new params, defaults used) into a 45 deg flare. Tool (`mouthTool`): stadium prism (slot + 11) chamfered back to the slot outline at X 9.49, the land extruded back from that face to X 5, unioned, junction filleted; intersected with the cavity box. Sides / bottom (0.8 step): the flare ends on the fillet arc (~30 deg) at the cavity wall. The convex ridge where the hook-side flare meets the end scoop (Z 84.3, 12 deep) is not rounded.
  - Hook room, ceiling at Y 85 vs depth behind the panel (original / now): 0..1.5: 85 / 76.2, 4: 85 / 77.0, 7: 85 / 79.7, 10: 84.8 / 82.7, 12: 84.3 / 84.3, then identical (16: 82.2, 20: 77.8). Full height Z 85: original over ~8 mm (the R14.5 scoop starts 7.5 deep), now never (peak 84.3 at 12 deep). Hook room >= 6 above the slot top (Z >= 82): original 0..16.2 deep, now 9.3..16.2. An uploaded intermediate (45 deg flare straight from the slot edge, no land / fillet) reached Z 84.9 at 9 deep and Z 82 at 5.8. To win hook room back: raise `hookRise` or `cupDepth`, or a smaller `mouthRadius` (the flare starts land + 0.41 x radius behind the panel).
  - Volume 68.94 -> **50.31 cm3** (47.70 with the plain 45 deg mouth; the mouth wedges add ~5.5). Bed contact 3592.6 mm2 (unchanged). **Panel contact 3248 -> 2409 mm2** (the slot-to-cavity band at the mouth is now solid and bears too). Walls < 2.4: none; cup wall stays 3 (the cavity only shrank). Mesh gaps: back side cleat 1.00, bottom cleats 14.5 (lobes reach Z 32.5), R cup to the buck converter 14.59.
  - Warnings (feature `FZiL8ie5AoDj76E_0`): none. New / reworded: lobe wall, support past the closed end, rim / lobe into the back cleat, rim / lobe down to the bottom cleats, cup too shallow for the mouth land / fillet / flare (error).
- **One-sided hole peaks**: `peakedHole` / `teardropInsertPocket` take the print up-direction (`upDir`) and add a single 45 deg peak towards it (round below). All 3 users print with their -X face on the bed (P8 clamp bar z = X - 151, P13 C clip z = X - 360, P16 z = X - 216), so `upDir` = +X for the P8 clamp bar holes (bolt, screw, head bore), the P13 C clip insert and the P16 insert. Mesh check in the print files: profile -r .. +r sqrt(2) along +z (3.4: -1.70 / +2.40; 6.6: -3.30 / +4.67; 4.2: -2.10 / +2.97). Volumes 22.17 -> 22.25 (P8 clamp), 1.41 (P13 C), 0.75 -> 0.76 (P16).
- Checks (`print_check.py --walls --slicer`, thresholds 40 and 30): P1 L / R: supports-off no overhang perimeters, no bridge zones; supports on: no support needed at 40 and 30. Geometric pass: 6-7 plain 45 deg slopes, 3 "flat roof" regions at the lobe supports whose only roof is a 0.1 mm2 sliver at z 17 (the 0.01 overlap between the straight boss and the oblique loft), rated ok, and "steep overhang" regions on the hook-side flare (697 / 737 mm2, steepest 45.6-45.7 deg: facets of the 45 deg cone / fillet tessellation) plus two 0 mm2 slivers at z 21: all judged noise. P8 clamp / P13 C / P16: no support needed at 40 and 30, supports-off clean; their bridge zones (P8 peak tips / head seat, P13 / P16 ring and peak tip closing) are the same as before.
- IDs: Holders FS `b58d7b4cb3639997e76b771a` microversion `1ac57d03209e4409686675e0`, feature `FZiL8ie5AoDj76E_0` namespace `eb58d7b4cb3639997e76b771a::m62713bf5a6fba6877100ac64` (61 params, OK). Document microversion `50b1dfce28ad5957b0109107`. Assembly 1 not updated (P1, P8 clamp, P13 C, P16 regenerated with new topology: their instances may need re-adding).
- Exports (`exports/build-b/`): `P1L_handhold_cup/R`, `P8c_pc_clamp_bar`, `P13a_cable_clip_c`, `P16_cable_anchor` (installed + `_print`, same print transforms as the previous files).
- Render: `renders/v18b_cup.png` (print-orientation iso from above / below; sections Y 85 (mouth land, fillet and flare on the hook side) and Y 47 (lobes + oblique supports), original cup dashed).
- API calls: 6 (2 FS uploads, 2 feature updates, 2 STL zips): the second round added the land + fillet requested after the first upload. No 429.

## P1 cups: R3 mouth fillet, R6 fillet on the mouth ridge (2026-11-28)
- **P1** (`holders.fs`, `buildHandholdCups` + new `roundMouthRidge`; new param `ridgeRadius`, new const `RIDGE_FALLBACK_STEP`). Everything else unchanged (rim + lobes, insert backing, 3 mm walls, 22 mm finger depth, bolt positions, print transform).
  - **`mouthRadius` 6 -> 3** (default and instance). R3 rather than 2-2.5: on the sides / bottom (0.8 step) the cavity wall then cuts the R3 arc at ~43 deg, just before the 45 deg flare. With R2-2.5 a 0.1-0.3 mm strip of flare would be left along the whole side, and the ridge fillet would have to consume it. R2 would only gain ~0.4 more hook room.
  - **Ridge fillet R6** (`ridgeRadius`, default 6, set on the instance by the namespace bump). After the `flush` intersection, `roundMouthRidge` fillets the edges between mouth-tool faces and cavity-block faces (block, corner round, scoop). It leaves out the tool's outer end plane X 5. These edges form one closed, tangent-continuous loop: on the hook side, flare into the end scoop; on the sides / bottom, R3 arc into the wall. Onshape filleted it directly at 6 mm. Fallback: retried 1 mm smaller, with a warning, if rejected. R6 is the largest radius that leaves the Z >= 82 range intact (analytic: R8 would shrink it to 8.6..16.0). On the sides / bottom it rounds a ~43 deg turn: at most 0.44 mm of extra material, X ~8.3..10.7.
  - Hook room, ceiling at Y 85 vs depth behind the panel (previous R6 mouth with sharp ridge / now; mesh, matching the analytic profile): 2: 76.3 / 76.4, 5: 77.7 / 79.0, 7: 79.7 / 81.0, 10: 82.7 / 83.2, 12: 84.3 / 83.6, then identical (16: 82.2, 20: 77.8). Peak 84.4 sharp at 11.7 deep -> **83.6 smooth at 12.1 deep**. Hook room >= 6 above the slot top (Z >= 82): **9.3..16.3 -> 8.1..16.3 deep**. Kink along the ceiling: 32.8 deg -> none (largest slope step 5 deg per 0.05 mm sample, from tessellating the R3 arc).
  - Volume 50.31 -> **49.77 cm3**; bed contact 3592.6 mm2, panel contact 2409 mm2, mouth at X 6 = slot + 0.2 (Hausdorff 0.014), insert walls 3.39, back cleat 1.00, bottom cleats 14.5, R cup to the buck converter 14.59: all unchanged. P8 clamp / P13 C / P16 from the same export: identical volumes and bounds.
  - Print (closed end down): the ridge fillet turns from the 45 deg flare (facing down) to the scoop, which near the ridge faces slightly up. So it is never steeper than 45 deg.
- Checks (`print_check.py --walls --slicer`, L and R): **supports-off: no overhang perimeters, no bridge zones**. Supports on: no support needed. Walls < 2.4: none. Geometric pass: 8-9 plain 45 deg slopes; 3 "flat roof" regions at the lobe supports (0.1 mm2 sliver at z 17, as before, ok); one "steep overhang" region on the hook-side flare, z 17.1..22.1, 501 mm2 (was 697), steepest 46.5 deg; two 0 mm2 slivers at z 22.7. Every facet steeper than 45.2 deg is a zero-area sliver (7.2 mm2 total, previously 9.7): noise.
- IDs: Holders FS `b58d7b4cb3639997e76b771a` microversion `e7df16eb98528f44e54cf5c1`, feature `FZiL8ie5AoDj76E_0` namespace `eb58d7b4cb3639997e76b771a::mfe637189819851214e36e209` (62 params, **OK, no warnings**). Document microversion `18a2308a8866d1863764702f`. Assembly 1 not updated (P1 has new topology; its instances may need re-adding).
- Exports: `exports/build-b/P1_handhold_cup_{L,R}{,_print}.stl` (same print transform). NAS: `P1L_handhold_cup.step` / `_R.step` replaced (Holders STEP translation, then `orient.py` restricted to P1). Check against the new `_print.stl`: rigid fit rms 0, bbox within 0.0018, volume -0.026 %. NAS copies are byte-identical to the checked files (sha256). Other NAS files untouched.
- Render: `renders/v18c_cup.png` (section Y 85, full and hook-room zoom, previous profile dashed).
- API calls: 6 (1 FS upload, 1 feature update, 1 STL zip, 1 STEP translation, 1 translation listing after 22 s, 1 download). No 429.

## v20: enlarged side handholds, slot 90 x 36, finger room 30 (2026-11-28)
- Targets from handhold ergonomics (NIOSH: optimal cut-out >= 38 high x 115 long; Drury & Pizatella 1983: 30-50 mm hand
  clearance). User approval: as long as the structure stays sound and nothing conflicts.
- **Slot** (`shell.fs` `handholdLength` / `handholdHeight` / `handholdY`, `holders.fs` `slotL` / `slotH` / `slotY`;
  defaults and instances): 80 x 28 at (85, 62) -> **90 x 36 at (80, 62)**, Y 35..125, Z 44..80 (mesh: U1 / U2 slot
  area 2960.6 = the ideal stadium within 1.3 mm2). Height 36 (target ~36); Z centre kept at 62. **Length limited by the
  150 side depth**: the slot end has to stay >= 25 from the back edge (Y 150) and its cup rim (6 outside the slot)
  1.0 in front of the back side cleat (Y 132), which both put the back end at Y 125; the front end at Y 35 leaves 29 to
  the U3 joint. Centre moved forward 85 -> 80 for that. 115 long is impossible here.
- **Panel margins** (new shell check, throws: `HANDHOLD_MIN_EDGE_MM` 25 to the U3 / U6 joint strips and the back edge
  via `sidePanelEdgeStrips` + `checkClearance`; `HANDHOLD_MIN_CSK_MM` 8 to the bolt countersinks): front 29 (was 39),
  back edge 25 (was 25), U6 joint 38 (was 42), U4 inner face 38.2. Slot to the 3.4 bolt holes: lower 12.6 (was 11.1),
  upper 22.5; to the 6.8 countersinks 10.9 / 20.8. Holes to the edges: >= 25.3. The 25-30 rule is met at the joints and
  edges; slot-to-bolt-hole stays ~12.6 (set by the cup layout: bolts 6 outside the cup wall), more than before.
- **Bolt holes / inserts in sync**: shell `SIDE_CSK_HOLES` (a constant, now documented as mirroring holders) =
  (37, 34) (123, 34) (37, 101) (123, 101); holders derives them from `slotY` -+ `cupBoltSpacing` / 2 (76 -> **86**) and
  Z = cup wall -+ `flangeExt` / 2. Mesh: U1 / U2 holes 3.40 at (37.00, 33.99) (123.00, 33.99) (37.00, 100.99)
  (123.00, 100.99), countersinks 6.78 on the outer faces; P1 L / R insert pockets 4.20 at (36.99, 34.00) (36.99,
  101.00) (122.99, 34.00) (122.99, 101.00). The holders slot annotations now name the matching shell parameters.
- **P1** (`holders.fs`, defaults and instance): `cupDepth` 25 -> **33** (finger room 22 -> **30**), `hookRise` 8 ->
  **11** (hook room above the slot top 9 -> 12, scaled with the depth). Mouth profile, radii (`cavityR` 15,
  `endRadius` 14.5, `mouthLand` 1, `mouthRadius` 3, `ridgeRadius` 6), walls 3, rim 2 + lobes 11, 45 deg supports, print
  orientation unchanged. Bounds L: X 6..39, Y 29..131, Z 28.5..106.5 (R: X 443.6..476.6). Mouth at X 6 = slot + 0.2
  (Hausdorff 0.017). Volume 49.77 -> **70.51 cm3**; bed contact 3593 -> 5111 mm2; panel contact 2409 -> 3115 mm2; print
  102 x 78 x 33.
  - Hook-side ceiling at Y 80 (mesh; an analytic model with the R6 ridge as a 2D opening matches within 0.09 and
    reproduces the previous profile exactly): depth 2: +0.4, 5: +3.0, 8: +6.0, 10: +8.0, 12: +10.0, 15..18: +11.8, 20:
    +11.3, 24: +9.2, 28: +4.8 above the slot top. Peak **+12.0 at 16.5 deep** (was +7.6 at 12.1); >= +6 from 8.0 to
    27.2 deep (was 8.1..16.3); >= +9 from 11.0 to 24.3. hookRise 12-13 would add only ~0.9-1.6 more at the peak.
- **Clearances** (mesh, `v20/clear.py`: signed distances both ways against every cached studio mesh, new Shell and
  Holders): back side cleat **1.00** (L / R, unchanged), bottom back cleats 12.86, U7 13.0, **buck converter 9.00**
  (right cup over its top; was 14.59), P17 14.19, PD terminal block 13.61, P17b 17.24, DIP switch 19.87, U4 22.35, U6
  22.5, U3 23.0, low joint screw 22.7 / washer 24.9 / spacer 32.3 / T-nut 33.6, P6 23.6 (left), REF feet 28.5, P20 back
  43.95, P3 48.4; P8, P13, P15, P16, P19, W1 / screen stack further. Low joint bolt driver lines (X 26.3 / 456.3, Z 25
  along +Y): 10.8 from the axis to the lower lobe supports (was 13.8). Feature checks (rim / lobe vs back cleat 131 <=
  131.5, vs bottom cleats 28.5 >= 18.5, support end X 28.8 < 39, buck collision): no warnings.
- **Assembly note (doc only)**: round the slot's top (bearing) edge on the outer face by hand, ~R2-3, and seal it
  (spec "Side handholds", parts list U1 / U2).
- Unchanged by the shell update (mesh, volume + bounds): every shell body except U1 / U2 (185.51 -> 180.17 cm3 each);
  every holders body except P1 L / R.
- Checks (`print_check.py --walls --slicer`, L and R): **supports-off: no overhang perimeters, bridge infill in 0
  zones**; supports on: no support needed. Walls < 2.4: none. Geometric pass: 20-22 plain 45 deg slopes, 2 "flat roof"
  regions at the lobe supports (0.1 mm2 sliver at z 25 = the boss / loft overlap, ok, as before) and one "steep
  overhang" region on the hook-side flare, z 20.3..30.1, 1143 mm2 (was 501: the flare is longer), steepest 47.6 deg,
  area-weighted mean 44.7 deg. Facets steeper than 45.5 deg: 4.7 mm2 (L) / 3.3 mm2 (R) in total, largest 1.4 mm2 at 46.1
  deg (tessellation of the R3 mouth fillet at the slot ends): noise.
- IDs (both **OK, no warnings**): Shell FS `bc4b7de27a81586037bb59e0` microversion `adcba4fa59d49a42a2d9dc1d`, feature
  `FMziimpNurTH6ve_0` ns `ebc4b7de27a81586037bb59e0::m88dd771da0bb5c0dc3b3d84c` (103 params); Holders FS
  `b58d7b4cb3639997e76b771a` microversion `2bf50ffaa5139093f02ac7c8`, feature `FZiL8ie5AoDj76E_0` ns
  `eb58d7b4cb3639997e76b771a::m0a16b92ca1dab1730c53f447` (62 params). Document microversion `c8d02dde5c1f9da66f48bb99`.
  Assembly 1 not updated (U1, U2, P1 have new topology; their instances may need re-adding).
- Exports: `exports/build-b/P1_handhold_cup_{L,R}{,_print}.stl` (print: closed end on the bed; L (x, y, z) = (80 - Y,
  Z - 67.5, 39 - X), R = (Y - 80, Z - 67.5, X - 443.6)). NAS: `P1L_handhold_cup.step` / `_R.step` replaced (Holders
  STEP translation `6b0ba2d0c88902c41be8c578`, then `orient.py` restricted to P1): rigid fit rms 0 / 1e-6, bbox within
  0.0018, volume -0.023 %; NAS copies byte-identical (sha256). Other NAS files untouched. `concept_render.py`
  BUILD_B_UNIT handhold updated to 90 x 36 at (80, 62).
- Render: `renders/v20_handhold.png` (U1 outer face, old slot / holes dashed; section Y 80 with the previous cup at its
  Y 85 dashed; right side from inside with 3D gaps to the back cleat, bottom cleat, buck converter and P17; section
  Y 75 through the buck converter).
- API calls: 9 (2 FS uploads, 2 feature updates with states, 2 STL zips (Holders, Shell), 1 STEP translation, 1
  translation status after 22 s, 1 download). No 429.

## P7 USB-C inlet: measured PD board, putty-fixed, P7b clamp dropped (2026-12-07)
- **Board measured** (user, caliper + 2 photos; ~ = read from a photo): PCB 28 x 11 x 1.25, bare strip 0.8 under each
  long edge, none on top; top-mount receptacle ~8 long, centred, **the PCB sticks out ~0.4 ahead of its mouth**; rear
  receptacle legs ~8.6 behind the PCB front edge near the long edges; 3-way DIP switch (sliders move across the board),
  body ~8.8..18.2 behind the front edge, ~10.6 wide, top 5.45 above the PCB, slider tops 7.0; terminal block flush with
  the rear edge, ~7.7 deep, 10.25 tall, flat front face; underneath SOIC-8 + small parts, DIP / terminal pins ~3 / ~3.7
  untrimmed (the test fit showed no trimming is needed).
- **Why no web:** with the PCB ahead of the mouth, a stop web in front of the PCB edge sits inside the overmold's
  footprint and would stop the plug ~0.5 + 0.4 short of the mouth. `usbOverhang` may now be negative: `g.web` =
  max(usbOverhang, 0); with no web the PCB front edge sits at the counterbore floor and the opening, window step,
  wedges and stop-face layer check are skipped. The mouth is at `g.dMouth` = dPcbFront - usbOverhang.
- **Why putty, not a clamp** (user, 2026-12-07): the user commits one board to the build (wired, 20 V set and checked,
  then fixed with their 2-part epoxy putty). Putty can't wick into the socket, fills gaps and keys mechanically. An
  intermediate clamp design (strap on the DIP body beside the sliders, rear face against the terminal block) was
  written but never uploaded. A pocket under the board was dropped: the board slides in from the rear over the
  bumps (the socket can't tilt under the nose roof), so putty under it would be ploughed off.
- `io_plates.fs`, "USB-C inlet" `FUEpPIQfvlliWAq_1`: P7b (`buildInletClamp`), its insert and the clamp parameters
  (`clampOffset`, `clampWidth`, `clampThickness`, `clampPreload`, `screwClearance`) removed; right shoulder =
  cleat-gap filler (`inletCleatGapRight` - 0.5 = 13.1, to `dCleatEnd`); new **putty keys** (`puttyKeyWidth` 3,
  `puttyKeyDepth` 2): one dovetail prism across both walls and the shoulder at the wall top, centred on the terminal
  block, 45 deg flanks (front flank = 45 deg overhang on the back-printed part); new DIP parameters (`dipFront` 8.8,
  `dipBack` 18.2, `dipWidth` 10.6, `dipBodyHeight` 5.45; `topHeight` 7 = slider tops) feed the nose gable limit and
  the REF bodies "REF DIP switch body" / "REF DIP switch sliders" (replacing "REF DIP switch / top components").
  New warnings: block under 1.5 above the walls, keys longer than the block, keys reaching the PCB. Part renamed
  **"P7 USB-C inlet"** (P7a -> P7, single part). Instance values set: pcbLength 28, pcbThickness 1.25, pcbMargin 0.8,
  usbOverhang -0.4, usbLength 8, railStart 9.5, terminalDepth 7.7, terminalHeight 10.25, sillWidth 0, topHeight 7.
- Result: status **OK, no warnings**; namespace `ea402c0ff13aee43f388607ff::m547c2893ce6dcbb6622839f8` (53 params);
  P6 not bumped. P7 X 426..448.6, Y **115.4**..150, Z 5.16..29; 9.92 cm3; print 22.6 x 23.84 x **34.6**, bed 240 mm2.
- Checks: `print_check.py --walls --slicer`: flat roofs = the 2 flat-topped U6 insert teardrops and the counterbore
  floor over the relief (11.4 x 1.4, anchored on both walls); supports-off overhang perimeters only beside those
  bridges; a small bridge zone at the nose gable apex (z 30.6, d 3.9); walls < 2.4 = the key lips (wedges) and the 2.0
  face rim. `install_check.py`: 0 problems (the board now slides in clear, no snap needed).
- Exports: `exports/build-b/P7_usbc_inlet{,_print}.stl` (print transform = the old P7a one, dropped to z 0); refs
  `REF_PD_DIP_switch_body` / `_sliders` (old `REF_PD_DIP_switch_top_components` removed), the other REF_PD meshes
  regenerated; P7a / P7b STLs removed. Print STEP via orient (P7 only) + label_parts ('P7' cap 7 on the U6 face).
- shell.fs: comments / annotation names P7a -> P7 locally only (not uploaded: no geometry change).
- API calls: 6 (1 FS upload, 1 feature update with states, 4 for the IO plates STEP export).
- **Cleat gap narrowed** (user: cleats not cut yet; the wide right side only held the clamp insert):
  `inletCleatGapRight` 14.1 (instance; parts list said 13.6) -> **9.5** in P7 and the shell (default and instance;
  both FS re-uploaded, shell.fs carrying only comment / annotation-name / default changes). P7 X 426..444 (18 wide,
  flush with the nose), 8.40 cm3, same print zones. Shell: only `W2 Cleat back bottom 3` changed (now 32.9 long,
  X 444.5..477.44); every other shell body identical (volume + bbox) to the previous export, so the local shell.fs
  matched Onshape. Shell feature ns `ebc4b7de27a81586037bb59e0::md19d99b66a700044313d7cb3` (100 params, OK); P7 ns
  `ea402c0ff13aee43f388607ff::m0fad78382b8c3b8e0389e94a` (OK). `exports/build-b/shell.step` replaced; install_check
  0 problems. API calls: 11 (2 FS uploads, 2 feature updates, 7 for the io_plates + shell STEP export).
- **Drop-in board, full-length notched rails** (user asked about the front; full-resolution underside photo):
  receptacle legs at 1.9..3.7 / 6.0..8.0 behind the PCB front edge, pads 0.2..1.9 from the long edges, tab ends
  ~1.6 below. They sit in the rail lane, so sliding the board in from the rear (all versions so far) drags them along
  the rails; install_check missed it (legs not modelled, 10 mm3 snap allowance for the bumps). `io_plates.fs`:
  `g.isDropIn` (= no web) opens the channel on top through the nose from dPcbFront (face ring = `recess` 1.0) instead
  of the 45 deg gable; rails from the front with notches (`tabFrontStart/End`, `tabRearStart/End`, `tabInner`,
  `tabDepth`, `tabClearance`; `railStart` removed; `g.railSegments`, added after the cuts with a 45 deg taper at
  each rear end); REF "REF receptacle legs" (4 boxes) in the clash check. Status OK, no warnings; ns
  `ea402c0ff13aee43f388607ff::me0de160fe94e39be97ed1594` (59 params). P7 8.05 cm3, same bbox. install_check: PD
  board removed straight up (snap allowance and `PD_BUMP_SNAP_MM3` gone), legs included: 0 problems. print_check:
  new flat roof = face bar over the open channel (11.4 x 4.2 at z 33.6, bridged between the nose walls); no other
  new zones. NAS `P7_usbc_inlet_x1.step` and `renders/p7_inlet.jpg` updated; parts list / NAS README step 6 and BOM:
  press down (optionally onto hot glue in the relief), then the glue / putty strap; hot glue preferred
  (replaceable). API calls: 12 (3 FS uploads, 3 feature updates, 4 STEP export ... incl. an intermediate rail-only
  upload + export).
- **Final: roof back, tilt-in, continuous-lane rails with notches, front lip** (user: legs keep 0.8 from the edges; a
  lip so the underside isn't visible through the face; tilt the board in to keep a stronger nose; keep the notches).
  `io_plates.fs`: `tabOuter` 0.8 + `pcbMargin` 0.6 (rails clear the legs; `isRailNotched` = `notchRails` (default
  true) or legs in the lane), `frontLip` 0.8 (full-width box under the PCB front strip, added after the cuts),
  `roofClearance` 0.5 (`zNoseRoof`), `openTop` (default false) selects the drop-in nose, `backstopHeight` 0.8
  (default and instance). Status OK, no warnings; ns `ea402c0ff13aee43f388607ff::me7eb041a80806c8e6da5fab3`
  (64 params). New `onshape/inlet_tilt_check.py` (manifold sweep of slide + rotation about the PCB front bottom edge):
  clear for 2.5-4 deg from 9 mm back (installed overlap 0.022 mm3 = touching faces). install_check: PD board path
  back 10 then up, `PD_TILT_SNAP_MM3` 10: 0 problems. print_check: no new zones beyond the lip's rear-face bridge
  (10 x 2.3). NAS `P7_usbc_inlet_x1.step`, `renders/p7_inlet.jpg` (6 views incl. sections of the tilt-in) updated.
  An intermediate continuous-rail + lip upload with the open top was exported to the NAS and then superseded.
  API calls for these last rounds: 3 uploads, 3 updates, 18 for STEP exports.
- **Straight slide-in instead of tilt-in; printable putty keys** (user: the tilt path only matters if sliding isn't
  possible; the key's front flank starts in mid-air). `backstopHeight` 0.8 -> **0.3** (default and instance) so the
  board slides flat under the 0.5 roof clearance (new warning if bumps >= roofClearance - 0.1); `inlet_tilt_check.py`
  removed; install_check: PD board path lift `PD_BUMP_LIFT_MM` 0.35 then 40 back, no snap allowance: 0 problems.
  Keys: front face flared 45 deg, rear undercut `INLET_KEY_UNDERCUT_DEG` 60, `puttyKeyWidth` 3 -> **2.5** (default and
  instance); `g.dKeyFront` / `g.dKeyRear` / `g.keyUndercut` / `g.keyLength`; warnings for keys longer than the block
  or not wider at the bottom. Status OK, no warnings; ns `ea402c0ff13aee43f388607ff::m3f9609331e56148eec59cb49`
  (64 params). print_check: the earlier supports-on zone at the key flanks and the tiny bridges beside them are gone;
  walls < 2.4 now list the undercut lip tips (0.8). NAS `P7_usbc_inlet_x1.step`, `renders/p7_inlet.jpg` updated.
  API calls: 1 upload, 1 update, 4 STEP export.
- **Glue pockets instead of through-notches; symmetric P7; chained fillets** (user, from the slicer preview: the
  angular notches print poorly, the notch needn't go through the wall, a vertical rear face would do, fillets look
  inconsistent). `puttyKeys` cut replaced by one pocket per wall (`puttyKeyL` / `puttyKeyR`): the (z, d) profile
  (square rear, 45 deg front) intersected with an (x, z) dovetail profile (new helper `inletPrismXZ`), open on top
  and towards the channel, skin outside. New param `puttyKeyLength` 6; `puttyKeyWidth` now the pocket width into the
  wall (1.5, default and instance); `INLET_KEY_UNDERCUT_DEG` -> `INLET_KEY_DOVETAIL_MM` 0.5 + `INLET_KEY_MIN_SKIN_MM`
  0.9 (warning). `wallThickness` 2.4 -> 3.3 (default and instance): right wall flush with the nose, so the shoulder
  merges into it and the part is symmetric (mirror difference 0.02 mm3, tessellation). `roundInletEdges` fillets
  chains: each side's top edge over the nose, the 45 deg lip and the wall top in one opFillet (the lip's sloped edges
  were never rounded); no tail edges when the shoulder doesn't step. Status OK, no warnings; 65 params; ns
  `ea402c0ff13aee43f388607ff::ma405367c2bb7d16b228cad85`. install_check 0 problems; print_check: no zones at the
  pockets. Render `putty.py` now builds the strap as the slab minus P7 and the block. NAS `P7_usbc_inlet_x1.step`,
  `renders/p7_inlet.jpg` updated. API calls: 2 uploads, 2 updates, 8 STEP export.
- **Flush socket through-holes** (user photo of the underside: the socket's 4 through-holes don't protrude, only
  the DIP and terminal pins do). `tabDepth` 1.6 -> 0.2 (solder; REF legs are now thin pads), `notchRails` true ->
  false (default and instance): continuous rails from the PCB front edge, no front relief. Status OK, no warnings;
  ns `ea402c0ff13aee43f388607ff::mdb32814d585ebf0f571990b0`. install_check 0 problems; print_check unchanged
  (8.76 cm3). NAS `P7_usbc_inlet_x1.step`, `renders/p7_inlet.jpg` updated. API calls: 1 upload, 1 update, 4 STEP.
- **P7 redesigned from scratch as a slide-in sleeve (2026-12-08)** (user: the insert design kept going in circles;
  an independent agent designed it again from the fixed U7 hole and U6 holes only, without the old model). Closed
  sleeve: T-slot nose (PCB edge flush with U7's outer face), DIP rails as hold-down and DIP face as forward stop,
  open-top terminal bay; rear stop first an M3 cross screw, then (user: no extra purchases) a 1.75 mm filament
  cross pin; hot glue fills the rear bay. Adopted: `onshape/p7_inlet.py` (build123d) writes P7 (installed, print
  STL + STEP), `p7_inlet.step` (P7 + board, labelled) and `ref/REF_PD_*.stl`. Onshape: the `usbcInlet` feature
  instance deleted from the IO plates Part Studio and its code (and the 2 constants only it used) removed from
  `io_plates.fs`, uploaded; studio OK (only `ioPlates` left). `orient.py` / `label_parts.py` drop P7 (labelled by
  the script, rear face); `u6_layout.py` reads `p7_inlet.step` from the exports (`LOCAL_STEPS`); install_check:
  board path `Move(Y_NEG, 40)`, `PD_BUMP_LIFT_MM` removed: 0 problems. Shell unchanged (hole and gap already fit:
  0.3 per side; the cleats now stop U7). User photo: the terminal block's wire entries start ~2 above the PCB, so
  the pin (0.25 above) and the glue (1 above) clear them. NAS `P7_usbc_inlet_x1.step` = `P7_usbc_inlet_print.step`;
  `renders/p7_inlet.jpg` = the agent's contact sheet. API calls: 1 feature delete, 1 upload, 1 feature list.
- **P3 USB socket measured (2026-12-08)**: snap-in USB 3.0 extension (user calipers + photos). `snapCutW` 22 -> 26,
  `snapCutH` 18 -> 12.2, `snapWebT` 2 -> 1.4, `snapClipRoomU` 3 -> 1.5, `bezelW/H` 28 / 18 (defaults and instance;
  annotations no longer say "guess"). Status OK, no warnings (USB-jack pocket gap 1.8). P3 STLs regenerated from
  the new STEP (print transform from the previous pair), print_check: the clip-room roofs are 1.5 x 12.2 bridges
  anchored at both ends; install_check 0 problems; room behind: nothing within 84 mm past the strain relief.
  `orient.py` `load_solids` now also reads one-body STEPs (io_plates has only P3 since P7 left Onshape). NAS
  `P3_front_io_plate_x1.step` updated. API calls: 1 upload, 1 update, 4 STEP export.
- **P3 jack measured (2026-12-08)**: M8 x 4 thread, round slotted nut 9.9 OD x 2, body 10.5 x 9 x 13. `jackWebT`
  2.0 -> 1.6 (default and instance: nut fully on with 0.4 spare), `JACK_NUT_CLEAR_MM` 5.6 -> 6.0; pocket 11.4 x 9.8
  unchanged (0.45 / 0.4 per side). Status OK, no warnings. install_check's `headphone_jack()` box now measured
  (`JACK_WEB_MM`): 0 problems; behind P3 the jack and its lugs touch nothing (amp board included). P3 STLs, NAS
  `P3_front_io_plate_x1.step` regenerated. API calls: 1 upload, 1 update, 6 STEP export.
- **P7 test fit (2026-12-08)**: the printed sleeve takes the PD trigger board perfectly, with its DIP and terminal
  pins untrimmed (user). The trimming step is gone from step 6 (parts list, NAS README); spec and `p7_inlet.py`
  comments updated, geometry unchanged.
- **P5 corner arms (2026-12-08)**: the printed P5a / P5b arms did not hold the PC: they wrapped 3 onto the port
  faces, all within the PC's R ~3 corner rounding (user photos). `pcLipWrap` replaced by `lipWrapFront` 12 (both
  ends), `lipWrapBackA` 6.5 (P5a end of the back face: lower USB plug ~9-10 in, overlapping the arm's height) and
  `lipWrapBackB` 12 (P5b end: passes under the DC jack, 14.3 up). Holders FS uploaded; the feature update needed the
  namespace from the FS's featurespecs (the upload's sourceMicroversion is a document microversion and is
  rejected). Status OK. P5a / P5b STLs regenerated from the new STEP (print transforms of the previous pairs),
  labelled, NAS `_x1` files replaced; print_check unchanged (P5a's 1.6-1.8 insert walls as before);
  install_check 0 problems. API calls: 1 upload, 2 feature updates (1 rejected), 1 element list, 1 FS read,
  1 featurespecs, 14 STEP export (one Holders run).
- **P5c clamp bar redesign (2026-12-11)**: the leg's cleat screw (bottom of a 31.7 deep 6.6 bore, seat 8 above the
  cleat) could not be reached or reach the wood. New P5c from `p5c_clamp_bar.py` (build123d): solid leg, open
  3 mm pad on the cleat beside the bar (+X) with the screw at (180.25, 138.84); bar, tower bolt hole, leg and the
  1 mm felt gap unchanged. Exports regenerated (STL pair + print STEP), labelled 'P5c' on the bed face;
  print_check clean, install_check 0 problems (pad screw: 100 mm driver). `holders.fs` P5c is stale (not edited).
  Parts list (P5 row, hardware, step 14), BOM and spec ("P5c clamp bar") updated. No API calls. NAS not updated.
