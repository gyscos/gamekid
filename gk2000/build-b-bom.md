# Build B (GameKid 2000, PinSim screen unit) — shopping list

Draft 2026-11-26. Only what still has to be bought. Already owned and not listed:
- the PinSim controller box;
- Beelink S12 Pro;
- 10.1" panel + PCB800099 driver;
- 2x Adafruit 3070 enclosed speakers;
- spare 256 GB SSD;
- Voron and filament, Glowforge, table saw, miter saw;
- M3 heat-set inserts for the printed parts, and M3 hex screws (3D-printer stock);
- USB-C PD trigger board, DIP switch 5-20 V, screw terminal (AliExpress "PD/QC Decoy", up to 100 W; bought 2026-11-27, measured 2026-12-07 for P7). Set to 20 V: check the seller's DIP table and confirm 20 V with a multimeter before wiring the buck (**step 6**);
- PAM8403 amp boards with volume pot (Gebildet 3-pack, received 2026-11-30): B50K dual pot with click-off switch, ~5 mm thread, nut 10 AF, no anti-rotation tab (P3's pocket keys the board instead), no mounting holes, solder through-holes. Knob max ~18 mm dia (print one if none came with it) (**step 12 (knob P12 too)**);
- 12 V buck converter (owned, 2026-11-29): check it takes 20 V in and gives 5 A, UENPO 12 V, 58 x 25 x 20 over the ears (body 45), mounting holes 51 apart (4 mm U-notches), 130 mm leads at the ends: U6 has 2 laser-cut pilots (Ø2.0) at X 394.5 / 445.5, Y 75 for #4 x 5/16" pan head wood screws from above (**step 6**);
- 16 AWG wire from Romex offcuts (owned): solid core, so route it where it won't flex; the white conductor is unmarked, tag the + leads (**step 15**);
- DC plugs (owned): 5.5 x 2.5 for the PC, 5.5 x 2.1 for the screen driver board (both confirmed 2026-12-10), centre positive: check with a meter (red on the centre reads +12 V) before plugging in (**step 15**);
- 12 V -> 5 V buck converter for the amp (owned: Mini560-type 5 V fixed, ~20 x 15.5 mm). Its 4 corner pads are the VIN / GND / VOUT / GND terminals, not mounting holes: solder the leads, sleeve the board in clear heat-shrink and zip-tie it to an adhesive tie mount on U3's inside face (X ~140, above the PC; no printed mount). Leads: 26 AWG solid copper is enough on both sides (<= ~0.7 A at 12 V in, ~1.4 A peaks at 5 V out to the PAM8403, under 0.1 V drop over these lengths); the lever connectors take 0.08-2.5 (4.0) mm2, so a single 26 AWG (0.13 mm2) end clamps: tug-test it (**step 15**);
- headphone jack with switching contacts (owned, measured 2026-12-08: M8 x 4 thread, round slotted nut 9.9 x 2, body 10.5 x 9 x 13). Lugs (beeped with the cable's plug in, 2026-12-09), seen from the lug end with the 2 switch lugs on the right: **bottom = tip (left, blue wire), top = ring (right, yellow), left = sleeve (ground, red)**; the 2 right lugs are the normally-closed switch contacts: **bottom right = left switch (to amp L), top right = right switch (to amp R)** (each beeps with its tip / ring lug while no plug is in). Wires from the jack to the amp input (now to the isolator's input), as soldered (user, 2026-12-16): **yellow = ground (sleeve), green = left, red = right**. These are not the PC cable's colours: there yellow is right and red is ground. Amp ground to the left (sleeve) lug (**step 12**);
- headphone cable to cut into the PC audio lead (owned; enamelled Litz wires, tin them in a solder blob before soldering or testing). Its colours, checked with a meter on 2026-12-09, don't follow the usual convention: **tip (left) = blue, ring (right) = yellow / copper, sleeve (ground) = red** (**step 15**);
- front USB-A panel socket (owned) (**step 12**);
- HDMI cable (owned); full-size at both ends, a long one coils behind the PC (**step 15**);
- 1/4 in veneered plywood boards (owned): 5 boards: 4 for the unit (boards 1-4), 1 for S1 + the U8 test coupon (board 5). W1 is cut on its own from another, plainer plywood (hidden; ~5-6.4 mm, pick a flat piece). Measure the real thickness before the laser files (shell `t`, S1 `bottomThickness`) (**step 1**);
- cleats in pine (owned, 2026-11-29): rip straight-grained, knot-free 12 x 12 strips (~1.4 m: back cleats 1.35 m). Pilots for softwood: 5/64 in (2 mm) for the #6 back panel screws; don't overtighten, and harden the U7 pilots with a drop of thin CA since U7 comes off for service (**step 8**);
- wood glue (owned);
- 2 x Wago 221-413 style 3-way lever connectors (owned; not Wago brand, rated 0.08-2.5 (4.0) mm2), one for +12 V and one for ground: each takes the buck's lead and feeds the PC, the screen driver and the 5 V buck; glued side by side to U6 (hot glue or foam tape, not epoxy) (**step 15**);
- 4 screw-on rubber feet 18 / 15 x 5 mm (ordered 2026-11-29): 18 face against the box, M3 recess on the 15 floor side. On arrival, measure the rubber under the screw head and the recess, to confirm the M3 x 12 button heads (PinSim front corners into the P2 inserts, U6 back corners through-bolted) (**step 4 (PinSim front), 6 (U6 back)**);
- USB-C PD chargers (65 W recommended; 45 W works but is tight under load) and battery banks with 20 V PD output.

Prices are rough USD street estimates (late 2026, typical Amazon/AliExpress), not quotes. Many small parts come in multi-packs, hence the pack prices.

## Electronics

| Item | Qty | Est. price | Notes |
|---|---|---|---|
| **Subtotal** | | **$0** (all owned) | |

## Hardware

Screw policy (user, 2026-11-28; US-sourced hardware):
- **Drives: hex or Torx only**, no Phillips or slotted.
- **Into an M3 heat-set insert or a printed part: M3** (button head ISO 7380 or countersunk ISO 10642, hex). These
  come from the owned 3D-printer stock, topped up with one M3 hex button-head assortment kit if short.
- **Into or through wood: imperial.** Torx wood screws (#4 x 5/8" pan head, #6 x 5/8" flat head 82 deg); the
  #8-32 socket head joint bolts. Exception: the U6 foot bolts stay M3 (through wood) because the feet's recess is
  sized for an M3 head; a #6-32 button head (~6.9 mm head) probably won't fit it.
- **Hand countersinks in wood use an 82 deg bit** (U7 only). U6 and S1 have plain holes: every M3 screw up through
  U6 into a printed part is an **M3 x 10 button head** (heads clear the floor on the 5 mm feet by >= 3.35 mm).

| Item | Qty | Est. price | Notes | Step |
|---|---|---|---|---|
| M3 hex screws, button head (ISO 7380) + countersunk (ISO 10642), 6-20 mm, with nuts and washers | owned stock (+1 button-head kit if short) | $0-12 | speakers, cups (countersunk), P14 into W1 (countersunk) | 10 (cups), 11 (speakers), 13 (P13, P14) |
| M3 x 10 button head (ISO 7380, hex), up through U6 | 9 | (stock) | P5 cradle (2 into the front inserts, 2 into M3 nuts in the back rail: tip flush with the PC's underside), P6 (2), P7 (2): plain 3.4 holes in U6, 4 mm in each M3 x 5 x 4 insert | 6 |
| M3 x 6 button head (ISO 7380, hex) | 4 | (stock) | P1: encoder board onto the tray's inserts (or 4 x M2.5 x 6 hex / Torx self-tapping if the board holes are under 3.2) | 4 |
| M3 x 12 button head (ISO 7380, hex) | 4 | (stock) | the 4 rubber feet: 2 through the PinSim's front feet + S1 into the P2 inserts, 2 through the U6 back feet + U6 | 4 (PinSim), 6 (U6) |
| M2 machine screws (~5.5-6 long) + M2 hex nuts, supplied with the NFC reader (they held its acrylic covers) | 4 + 4 | (included) | NFC reader onto the 4 posts on P17's back wall, from inside the cabinet, a nut under each head as a 1.6 spacer: the tips then go 2.3-2.8 into the 1.6 x 4 pilots (they cut their own thread). The board is 1.6, so the screw may reach at most 5.6 past its top without a spacer: the pilot's end is 0.6 from the cartridge's slot | 19 (retrofit) |
| M3 nuts + M3 washers (7 mm OD) | 2 + 2 | (stock) | U6 foot bolts, inside on U6 | 6 |
| M3 x 10 button head (ISO 7380, hex) | 2 | (stock) | S1 back corners into the P2 inserts (no feet there) | 4 |
| M3 heat-set inserts, Voron-style Ø5 x 4 (pockets Ø4.7) | 8 | (owned) | 4 in P1, 4 in P2; on top of those for P7 and the other holders, and 4 in the carrier arms on P4L / P4R (W1), 8 for the speakers | 2 |
| #8-32 pronged T-nuts (3 or 4 prongs; barrel <= 6.4 OD, <= 11 long; flange ~18-19, e.g. 23/32" x 1/4" tall) + #8-32 socket head cap screws, **2 x 3/4" (low pair) + 2 x 1" (high pair, through the P8 bolt blocks)** (9/64" hex; driver blade >= 150 mm) + #8 fender washers | 4 + 2 + 2 + 4 | $6-8 | rigid PinSim joint: T-nuts pulled into the PinSim back panel with a screw and washers (no hammering), screws from inside the unit through U3 and the P15 spacers | 3 (T-nuts), 9 (1" as locating pins), 17 |
| Wood screws, Torx flat head 82 deg: #6 x 5/8" (T15) for the back panel | 8 | $5-8 | back panel into the hardwood cleats (pilot ~2.5 mm, no inserts) | 18 |
| Wood screws, Torx pan head (T10): #4 x 5/8" + #4 x 5/16" | 1 + 2 | (with the above) | P5c clamp bar pad into the back bottom cleat (5/8"; or a hex-socket self-tapper M3 x 8-12 + M3 washer); buck converter into U6 from above (5/16") | 14, 6 |
| M3 x 10 button head (ISO 7380, hex) | 4 | (stock) | W1 carrier plate into the 4 inserts of the carrier arms on P4L / P4R (3.4 holes in W1) | 13 |
| Zip ties, small + a velcro cable strap | pack | $5 | PinSim cable; the 5 V buck and its lead onto adhesive tie mounts; the screen lead on adhesive tie mounts (W1's back face by the driver's DC jack, low on U3); none on P7 | 15 |
| Adhesive zip-tie mounts 20 x 20 mm (screw-hole type) | ~9 | $2-4 | place by hand: PinSim button harness (~4, encoder to the buttons); the 5 V buck on U3's inside face (X ~140, above the PC); 2 for the screen lead (W1's back face above the driver's DC jack; low on U3's inside face); along the Wago -> 5 V buck lead as needed. Epoxy dab on raw ply | 4, 15 |
| Grosgrain ribbon, ~20 mm wide | ~10 cm | $1-3 | U7 pull tab: glued to U7's inside face above the bottom-edge notch, wrapped round the edge | 18 |
| **Subtotal** | | **~$20-35** (low end: M3 screws all from stock) | |  |

## Materials

| Item | Qty | Est. price | Notes | Step |
|---|---|---|---|---|
| ASA filament, ~350 g | part of a spool | $10 | all printed parts | 1 |
| 5-min epoxy (plastic-rated, e.g. J-B Weld PlasticWeld; owned) | 1-2 syringes | $6 each | every printed part glued to wood, **one part per mix** (2-3 min working time): P1, the 4 P2 corners, P3, P4L / P4R (glue lip only, none in the moat; dry-fit the ridge in the cutout first), the 3 P8 blocks and 4 P9 blocks (step 9, after U4); inserts if needed | 4, 5, 9 |
| Hot glue, standard sticks (owned; not high-temp: ASA softens near 100 deg C) | a few sticks | (owned) | fills P7's rear bay around the PD trigger board's terminal block, and a dab on each end of the filament pin; isopropyl helps release it | 6 |
| 1.75 mm filament offcut, PLA or PETG | ~60 mm | (owned) | P7's cross pin behind the PD board (rear stop), cut flush both sides | 6 |
| #8-32 hex nut + washer | 2 | (stock) | temporary clamps for the P8 bolt blocks while their epoxy sets (step 9) | 9 |
| Thin foam tape (1 mm EVA) | 1 roll | $6 | screen gasket; a ring round each speaker's cone recess (gasket between P4L / P4R and the speaker) | 11, 13 |
| Finish: hardwax oil (optional) | 1 | $15-25 | after engraving | 2 |
| **Subtotal** | | **~$30-55** (~$30 without the finish) | |  |

## Power notes

- Cable: any USB-C to USB-C cable rated for 60 W or more (3 A). Most chargers come with one.
- Any USB-C PD charger or battery bank that offers 20 V works. 65 W is comfortable: the PC peaks around 30 W, the screen
  takes ~6-8 W and the amp a few W. A weak source or a cheap cable just means the trigger never gets 20 V and the
  unit stays off; nothing is damaged.
- BIOS "power on after AC loss": plugging in the USB-C cable is the power button; shut down from the OS.
- Battery banks: a 20,000 mAh (~74 Wh) bank gives roughly 2.5-3 h of play at a typical 20-25 W. Plugging another device
  into the same bank can make it renegotiate and drop the output for a moment, which resets the PC: keep the bank's
  other ports free while playing.

## Power input options (for further units)

The unit runs on a 12 V bus (the two lever connectors on U6) that feeds the PC, the screen driver and the amp's
5 V buck. Pick the inlet per unit; `onshape/laser_boards.py --power-inlet` cuts U7 and U6 for it (boards 1 and 3
change, the others are the same):

| | `usb-c` (this unit) | `dc-jack` |
|---|---|---|
| Buy | PD trigger board (set to 20 V) + 20 V -> 12 V 5 A buck (~$12-15) | panel-mount 5.5 x 2.1 jack with a pigtail, M8 thread at least 8 long (5.1 ply + nut), 18-20 AWG leads (~$2-3) |
| Print | P7 | nothing |
| U7 / U6 | 19 x 17 hole, "20V"; P7's 2 screw holes and the buck's 2 pilots in U6 | Ø8 hole (`--dc-jack-hole-mm`: measure the jack), "12V"; U6 without those 4 holes |
| Wiring | trigger -> buck -> lever connectors | pigtail -> lever connectors; leave ~25 cm of slack, or open the levers, to lift U7 off |
| Wall power | USB-C PD charger with 20 V, 65 W (~$20-35) | 12 V 5 A adapter, 5.5 x 2.1, centre positive (~$12-15) |
| Battery bank | any bank with 20 V: 20 V x 3 A = 60 W, ample | USB-C PD -> 12 V 5.5 x 2.1 trigger cable (~$6-10) and a bank that lists 12 V (optional in PD: many offer only 5 / 9 / 15 / 20 V); 12 V x 3 A = 36 W, see below |

- `dc-jack` on a 3 A bank: the Beelink's own adapter is 12 V 3 A, but here the screen (~6-8 W) and the amp (~1 W)
  share it. The N100 is set to 20 W sustained and 25 W bursts (read on gk2000, 2026-12-14) and reviews measure the PC
  alone peaking near 33 W, so the unit can reach ~40 W in a demanding Steam game; a bank that cuts out on overload
  resets the PC. Retro games stay far below (~15-20 W for the unit). For 3 A banks, cap the N100 to 15 W
  sustained, 20 W bursts (`software/README.md`, "Power limit").
- A 19 V laptop adapter's 5.5 x 2.5 plug also fits a 5.5 x 2.1 jack: hence the engraved "12V".

## Total

**About $50-90**, or ~$50-65 without the finish and with all M3 screws from stock.
