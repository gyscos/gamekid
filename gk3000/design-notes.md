# Handoff: Desktop Arcade Cabinet — Onshape Design

**Project names (user, 2026-11-27):** build B (10.1" PinSim screen unit) = **GameKid 2000**; build A (15.6" ITX cabinet) = **GameKid 3000**. Pun on the Game Boy; name to be engraved on the back panels.

You (Claude Code, with Onshape access) are designing the enclosure for a small desktop/bartop arcade cabinet. This document captures decisions already made in a planning conversation. **Before modeling anything, confirm the "Open questions" section with the user** — several dimensions depend on parts not yet bought.

## 0. Two builds (DECIDED 2026-11-26) — read this first

Two cabinets share one design language: finger-jointed laser-cut shell, glued control panel, rugged features (6f), ginkgo engraving (6e) and the same power approach (6i). Presets are `BUILD_BIG` / `BUILD_SMALL` in `gk2000/concept_render.py`.

| | **A: big** | **B: small** |
|---|---|---|
| Size W x D x H | 482.6 x 320 x 353 mm | 360 x 300 x 303 mm |
| Screen | 15.6" 1080p **USB-C portable monitor** (touch optional; video over HDMI, power over USB-C) | user's **10.1" Pi display kit** (bare panel + Realtek HDMI/VGA/AV driver, 12 V jack; resolution TBD, 1280x800 assumed) (6h-bis) |
| Controls | **revised 2026-12-07 (6l): analog stick, 4-button diamond, shoulder buttons**; was `CLICKS_FRONT` (6d): stick, 3" trackball, L/R clicks, start/select, 6 buttons, side flippers | concept-v2 layout (6b): stick, start/select between, 6 buttons, side flippers; **no trackball** |
| PC | mini-ITX on the back panel: B550 + Ryzen 5 5600 + user's 2x8 GB DDR4, RX 6600 on a riser (6d-ter) | **start with the user's existing Intel N100 mini PC** (retro focus); later upgrade to a 680M-class mini PC (6800H/7735HS) via the same VESA mount |
| Power | IEC inlet -> SFX 450-600 W -> everything (6i) | IEC inlet -> one 12 V 5 A adapter -> DC Y-splitter -> Beelink S12 Pro (12 V 3 A) + screen driver; amp on PC USB 5 V |
| Cooling | 2x 92 mm exhaust on the upper back panel, GPU intake grille (6g) | passive low intake + high exhaust vents, optional 80/92 mm fan (6d-bis) |
| Hood / bumpers | 20 mm / 18 mm | 15 mm / 18 mm |
| Laser fit | sides rotated ~45 deg, 295 wide on a 12 in sheet with passthrough; 483 panels by passthrough (6h) | sides rotated 44 deg: 273 x 426, so they **fit the bed without passthrough**; 360 panels fit the bed from 12 x 20 pieces |
| Hand-cut plywood | bottom (removable service hatch), hidden plates | same |
| Open | touch yes/no (**depth 320 with fans inside: DECIDED**) | screen resolution (plug into a PC and read the native mode); mini PC vs Raspberry Pi 5 (retro only) |

**Build A timing (user, 2026-12-07): finished for Christmas 2027** (replaces "parts in early 2028", 2026-11-29). Plan, working back from Saturday 25 December 2027:
- **Until June 2027:** buy nothing. Optional, at leisure: settle the open layout choices (touch, depth and exhaust fans, power entry, bezel) and dry-run the SolidCraft -> laser SVG / print STL pipeline on a small part.
- **July 2027: platform check.** Re-price; look for a mini PC or APU that runs Tiny Glade at 1080p (it would drop the riser, cradle, PSU and fans, and the depth). Decide ITX + GPU vs mini PC by the end of July: the cabinet's depth depends on it.
- **August 2027: buy the parts that set dimensions** and lose little value: the 15.6" screen (touch or not), stick, buttons and encoder, speakers and amp, fans, riser. Measure them. Start watching used GPU prices.
- **September 2027: model in SolidCraft** around the measured parts and a GPU envelope (<= 230 long, <= 135 tall, 2 slots). Buy the plywood, measure it, cut a fit coupon (glued fingers ~4.45, dry slots 4.375 for 5.1 ply).
- **By mid-October 2027: buy the PC** (board, CPU, used GPU). Bench-test it at once, inside the return window; install the GK2000 software stack. Check the GPU in its printed cradle before the final prints.
- **October to early November: cut and print**, sand and finish the panels.
- **November: assemble and wire; software** (ES-DE, Steam, control mapping, covers). Black Friday (26 November 2027) only for extras, nothing on the critical path.
- **1-15 December: burn-in and buffer.** GPU under load for 1-2 h with the back closed (temperatures, fan curve), pull the power cable mid-game, kid-test the controls.
- **By 18 December:** done and hidden.
- For scale: GK2000 went from concept (23 November 2026) to built (4-6 December 2026) with a working pipeline, so this plan has about 3x margin.

Before buying, re-price and re-check the platform:
- AM4 / DDR4 is end-of-life, so new B550 ITX boards may be scarce by then; used ones and used RX 6600-class cards should be cheaper.
- RAM and SSD prices were ~2-4x normal in late 2026; check whether they have recovered.
- A mini PC or APU strong enough for Tiny Glade at 1080p would remove the riser, the GPU cradle, the SFX PSU and the exhaust fans. If one exists by then, it could drop the cabinet depth, so decide this before cutting any panels.
- All-new estimate in Nov 2026 prices: ~$1,100-1,700 (PC ~$765-1,175). With the owned RAM and SSD plus used PC parts: ~$700-950.

**Bumper look v2 (2026-11-26)**: the user found the blocky black caps odd. They are now rounded at the corner, 30 mm arms, wrapping 14 mm onto the panels, dark brown TPU; still 18 mm proud, so clearances are unchanged.

**Build B with mini-ITX instead of a mini PC (checked 2026-11-26)**: 348 mm inner width; free depth behind the 10.1" screen stack (30 mm assumed) is ~118 mm at z 50, 99 at z 100, 81 at z 150 and 69 at z 182, more than build A because the control panel is shorter.
- **APU only**: easy fit. Board on the back panel, cooler up to ~60 mm, SFX PSU under the rear left of the control panel.
  - On AM4 with the user's DDR4 the APU is a 5600G/5700G (Vega 7/8), only about half the 6800H's 680M.
  - The 8700G (780M) needs AM5 + DDR5.
  - So an AM4 APU build is slower than the mini PC.
- **ITX + low-profile GPU**: board (170) + I/O gap + LP card (182) side by side is 402 mm, too wide. It only fits with the **card lying flat on the floor** in front of the board.
  - Board in normal orientation, slot low; short riser; fans facing down through floor vents (the bumpers give ~18 mm of feet clearance).
  - Cards: RX 6400 LP (53 W, slot powered, PCIe 4.0 x4, so B550 only), RTX 3050 6GB LP (70 W), RTX 4060 LP (115 W).
  - Then the SFX PSU stays under the rear left of the control panel (x <= 137).
- Exhaust fans inside at depth 300: 92x25 fan top must be at z <= 276, so put the back seam at ~185 (fans z ~188-280) or use depth 310.
- Recommendation: mini PC stays best value for build B. ITX only if build B must also run heavier games.

**PC cost comparison (rough US street prices found 2026-11-26; user's main criterion is price; reuses the user's 2x8 GB DDR4)**:
- Mini PC 6800H 16 GB / 512 GB with Windows: ~$270-400 (deals ~$300). Graphics: 680M.
- ITX with integrated graphics: B550/A520 ITX ~$90-150, Ryzen 5 5600G ~$100-170 (stock cooler fits), picoPSU + brick or SFX ~$50-100, SSD ~$40. **~$300-400**, no Windows licence, and Vega 7 graphics at about half a 680M. Not cheaper, and slower.
- ITX + used GPU: board ~$110-150, Ryzen 5 5500/5600 ~$60-90, SFX ~$80-100, SSD ~$40, plus the GPU.
  - Used RX 6400 / GTX 1650 class (~$80-100): **~$400-450**, about 680M level or a bit above.
  - Used RX 6600 (~$180-200): **~$500-570**, about 2.5x a 680M.
- **OS: Linux, probably Bazzite (user, 2026-11-26)**, so a Windows licence is worth nothing.
  - Bazzite's "Deck" image boots straight into Steam Gaming Mode, which suits a cabinet, and Steam Input maps the arcade controls.
  - AMD graphics (680M, RX 6600) work best with it. Nvidia is fine too on current drivers (open kernel modules, 555+ for the gamescope session): the user's RTX 3080 runs Linux well (user, 2026-12-07).
  - Check that the mini PC's Wi-Fi chip has Linux support (MediaTek MT7921/7922 are fine).
- Barebone mini PCs (no RAM, SSD or OS): e.g. Minisforum UM680 Slim (6800H), seen at ~$219-240 (2025 prices, may be stale), plus a DDR5 SO-DIMM 16 GB and an SSD. That comes out roughly the same as a complete unit; RAM prices have been volatile.
  - The user's DDR4 desktop sticks **cannot** go in a mini PC (they need DDR5 SO-DIMM). Reusing them is an ITX-only advantage.
  - Used 6800H mini PCs (~$250-350) are another option.
- **Parts the user already owns (2026-11-26)**:
  - 2x 8 GB **DDR4 desktop DIMMs** (not SO-DIMM), so build A only.
  - Two **M.2 2230 NVMe SSDs** from a Steam Deck: **1 TB -> build A**, **256 GB -> build B** (or spare if the mini PC includes an SSD).
  - Many 2280 slots have no 2230 standoff, so budget a ~$5-10 2230->2280 adapter bracket.
- **RAM prices (late 2026 listings)**: a 16 GB DDR5 SO-DIMM is ~$120-250, e.g. [Crucial at Newegg ~$156](https://www.newegg.com/crucial-16gb-ddr5-4800-cas-latency-cl40-laptop-memory/p/N82E16820156290) and [Kingston at CDW ~$120](https://cdw.ca/product/kingston-ddr5-module-16-gb-so-dimm-262-pin-4800-mhz-pc5-38400/7067850). So **build B should be a mini PC sold WITH RAM** (complete or used), not a barebone.
- **Budget, build A PC** (reusing the RAM and 1 TB SSD):
  - B550 ITX ~$110-150 new / ~$80-120 used;
  - Ryzen 5 5600 ~$80-110 new / ~$60-80 used, with its stock Wraith Stealth cooler (54 mm, fits the ~60 mm limit; NH-L9a +$45 if quieter wanted);
  - used RX 6600 ~$180-200;
  - SFX PSU: **owned** (Cooler Master V650 SFX Gold, see below), $0;
  - PCIe 4.0 riser ~$25-45;
  - 2x 92 mm fans ~$15-40;
  - 2230 adapter ~$5-10.
  - **Total ~$470-600.** Screen (portable monitor, no touch) ~$50-100 on top.
- **Budget, build B PC**: complete or used 6800H mini PC with 16 GB included, **~$250-450** (check current prices). Keep its SSD or fit the 256 GB.
  - Extras: 12 V adapter for the screen driver ~$10; internal 2-way strip + IEC inlet ~$20-30.
  - The 10.1" screen is already owned.
- **Candidates seen by the user (2026-11-26)**:
  - Intel NUC Skull Canyon (i7-6770HQ, Iris Pro 580, 16 GB, 512 GB) at $300: **reject**. It is 2016 hardware with graphics at about a third of a 680M; worth ~$100-150 for retro-only use.
  - **Bosgame P6** (6800H, 24 GB) at **$426: reasonable**. With RAM prices high, even Vega-8 5825U mini PCs list at ~$390-460 (e.g. [Geekom A5 $390](https://slickdeals.net/f/19357779-geekom-a5-mini-pc-2026-with-amd-ryzen-7-5825u-16gb-ddr4-not-lpddr-512gb-nvme-ssd-2-5-sata-hdd-radeon-vega-8-graphics-windows-11-pro-8k-quad-display-390-15)), so stepping down saves nothing. Used is the main way to pay less.
- Used sources: eBay (check *sold* listings for real prices), Facebook Marketplace / Craigslist / OfferUp, r/hardwareswap and r/homelabsales, Amazon Resale (Warehouse) / Amazon Renewed, Newegg open-box, maker refurb stores.
  - Check: RAM and SSD included (not barebone), fan noise under load, and boot a Linux live USB to check Wi-Fi and graphics.
- **Build B starts with the user's N100 mini PC (DECIDED 2026-11-26)**: $0, upgrade later.
  - N100: 4 E-cores, 24 EU Xe iGPU, ~6-15 W, often single-channel RAM. At the 10.1" panel's low resolution it handles 8/16-bit, PS1, N64, Dreamcast, GBA/DS and most PSP, plus 2D indies. GameCube/PS2 are hit-or-miss. Tiny Glade is out.
  - OS: Bazzite works on Intel Xe. Batocera (retro-only, boots from USB/SSD) is a lighter alternative for this machine.
  - **Mount: a VESA 75/100 plate** (printed or laser-cut, bolted to the back panel or floor) using the mini PC's own VESA bracket, so a later 6800H-class box swaps in without changes.
  - Heat is trivial: passive low/high vents suffice.
  - Power: check the N100's input. If it is 12 V (common), one 12 V ~5 A supply could feed the PC, the screen driver and a 12 V amp. To keep the later upgrade simple (19 V bricks), stay with the planned inlet -> 2-way internal strip -> PC brick + 12 V adapter.
- Conclusion: **build B = mini PC** (cheapest for what a 10.1" low-res screen needs). **Build A = ITX + used RX 6600**, the only one of these with the GPU power for Tiny Glade at 1080p.
- Bumper render fix: each bumper is now one solid (`bumper_solid`), with no internal faces; both sides render alike.

**Build B parts list: `gk2000/build-b-parts.md`** (2026-11-26). It covers laser-cut panels, hand-cut wood, printed parts and bought parts. Added: a front I/O plate (USB-A, headphone jack that mutes the speakers, volume knob) and a rear RJ45 keystone. The back is split at z 150 into a lower panel (PC on VESA, IEC inlet, RJ45) and an upper panel (exhaust vents).

Build B reuses most of the original 360 mm plan (6b/6c, `layout_plan.py`), with the 10.1" panel in place of the 11.6".

## 0b. Build B revised: screen + PC unit docked behind the PinSim (2026-11-26)

User decision: build B is no longer a full cabinet. It becomes a **screen + PC unit** that docks behind the user's existing Mini PinSim Mini controller box, with the **10.1" panel + Beelink S12 Pro**. The PinSim stays usable on its own. Small modifications to the PinSim are allowed.
- PinSim measured from its SVGs (`PINSIM` preset in `concept_render.py`): 482.6 wide incl. tabs, 155.2 deep, front 60, back 98.3 (top at 13.9 deg); all buttons 30 mm (29.5 holes); stick centred at u 241.3, v 79.8; 2 buttons left of the stick; 6-button cluster on the right; flippers in the sides.
- Unit (`BUILD_B_UNIT`): front face 98.3 tall, matching the PinSim back, so the PinSim top runs into the screen face; 2 mm gap.
  - No control panel; screen face 180 mm at 20 deg; depth 150; height 267.
  - **No hood and no bumpers** (user, 2026-11-26): plain sides flush with the screen face, handholds low on the sides. Feet: none or thin pads, matching whatever the PinSim stands on, so both tops line up at the joint.
  - Combined footprint 482.6 x ~307.
  - Render: `docked_scene(PINSIM, BUILD_B_UNIT)`.
- **Width: full 482.6 (DECIDED 2026-11-26).**
  - **Boards are 12 x 19 in (305 x 482.6 mm), not 12 x 24** (user correction, 2026-11-26). 19 in = 482.6 mm, exactly the PinSim width: its panels use the board's full length, with the tab ends at the board's factory edges. Full width fits the Glowforge **without passthrough** and without sawing: every panel is <= 482.6 across (cut width ~495) and <= 279 deep.
  - Panels: back **one piece** 482.6 x 267; screen face 482.6 x 180; front 482.6 x 98.3; top ~482.6 x 88; bottom 482.6 x 150 (or plywood); sides 150 x 267.
  - 4 sheets: [back], [screen face + top = 268], [front + bottom = 248], [both sides side by side = 300 x 267].
  - Margin across is only ~6 mm per side, as on the PinSim. Front I/O (USB-A, headphone, volume) moves to the screen face beside the screen (the unit's front face is hidden by the PinSim).
- Docking proposal: 2 printed hooks bolted through the PinSim's back panel drop into slots in the unit's front face, so lifting the PinSim releases it. The PinSim's USB lead plugs into a USB socket on the unit's front face, low, in the gap.
- **Parts list: `gk2000/build-b-parts.md`** (rewritten for the unit, 2026-11-26): 4 laser boards, removable back, PinSim USB pocket, docking hooks.

## 1. Project summary

- One-player desktop arcade cabinet with a built-in screen, for a family (kids aged ~6 and up, plus adults).
- Fabrication: **laser-cut sheet panels** (main structure) + **3D-printed parts** (brackets, bezel, joints, mounts, small covers). Goal: easy assembly, minimal glue, serviceable.
- Software target: Bazzite (SteamOS-like Linux) with emulators (up to PS1/PS2) and retro Steam games.
  - **Update (2026-12-06):** GK2000 goes to Arch + ES-DE (kiosk session under gamescope, Plymouth splash with the GameKid screen image), main use SNES and PSX plus light Steam games; pinball is not the main use. Details: memory note / build-b docs when installed.
- 3D / PS2 games will use **Bluetooth gamepads**; the built-in panel is for arcade/2D games and menu navigation.
- Split-screen / 2-player panel: **out of scope**. A possible second identical cabinet later (netplay) — keep the design reusable.

## 2. Components to fit (confirm exact models with user)

| Component | Status | Notes |
|---|---|---|
| Mini PC | Likely used **Lenovo ThinkCentre M75q Gen 2** (Ryzen 5 PRO 4650GE/5650GE) | Tiny form factor, approx. 179 × 183 × 35 mm (verify). External laptop-style power brick (~65 W) also goes inside. Needs airflow: intake + exhaust paths, don't box it in tightly. |
| Screen | Not chosen | Target **10–12"** panel. Likely a bare LCD panel + HDMI driver board, or a portable USB-C/HDMI monitor. Need bezel opening, mounting, driver board placement. |
| Joystick | User owns one (digital 8-way, model TBD) | Possible future swap to Sanwa JLF / Seimitsu LS-32 — design a **swappable mounting plate** (printed adapter) rather than drilling the panel for one pattern. |
| Buttons | 6 action buttons (2 rows × 3) + Start + Select/Coin | Likely 30 mm and 24 mm snap-in. Snap-in buttons require **thin panel at the button holes (~1.5–5 mm, check part spec)**. Hole size depends on brand (commonly 28 mm or 30 mm; 24 mm buttons ~24 mm) — parameterize. |
| USB encoder | Zero-delay USB encoder board | Small PCB, mount inside near the panel. |
| Speakers + amp | TBD (see 6k) | Boxed pair beside the screen + amp (PAM8403 at 5 V or TPA3116 at 12 V); optional 3-4" down-firing woofer (2.1). Grille openings. |
| Front USB port | Required | Panel-mount USB extension for charging/plugging gamepads. |
| Bluetooth | Mini PC internal, optional USB dongle on short extension | Avoid metal plates near the PC/dongle. |
| Power | Single entry point preferred | E.g. panel-mount IEC inlet or one cable feeding a small internal power strip; power button accessible from outside (extend PC power button or rely on wake). |

## 3. Design constraints & starting values (all as Onshape variables)

Use a Variable Studio / top-of-Part-Studio variables so everything updates:

- `#sheet_t` — laser sheet thickness (default 6 mm plywood/MDF for structure; user to confirm)
- `#panel_t` — control panel top thickness at buttons (default 3 mm, or a thicker panel with counterbored button pockets)
- `#kerf` — laser kerf compensation (default 0.15 mm; user to confirm for their machine)
- `#print_clearance` — fit tolerance for printed parts (default 0.2 mm)
- `#screen_w`, `#screen_h`, `#screen_depth`, `#active_w`, `#active_h` — screen outer and active-area dims
- `#btn_hole_big` (default 30 mm), `#btn_hole_small` (default 24 mm), `#btn_pitch` (start ~38 mm centers; verify comfort)
- `#cab_width` — default ~320 mm (enough for a 1P panel and a 10–12" screen; recompute from screen width + side walls)
- `#panel_angle` — control panel tilt toward player, default ~10°
- `#screen_tilt` — screen tilt back from vertical, default ~10–15°
- `#printer_bed_x/y/z` — user's printer build volume (ask), used to split large printed parts

Ergonomics:
- Sized for **adults first**; kids will use a step stool/cushion. Cabinet sits on a table.
- Button layout: standard "Sega Astro City / Japanese" 6-button arc. Start/Select on the front edge or top-left, away from action buttons so kids don't hit them accidentally.
- Ball-top joystick; leave room around the stick for small and large hands.
- No sharp edges at the panel front (roundover or printed edge trim).

## 4. Structure approach (proposal — confirm with user)

- **Laser-cut:** two side profiles (the classic bartop silhouette), front, back/access door, top, bottom, marquee backing, screen mounting plate, control panel top.
- **Joining:** tab-and-slot / finger joints (consider the Onshape "Laser Joint" FeatureScript), plus **3D-printed corner brackets with heat-set inserts** so the cabinet can be disassembled. Avoid relying on glue.
- **3D-printed:** screen bezel (possibly in sections to fit printer bed), joystick adapter plate, encoder/driver-board standoffs, mini PC cradle/bracket, cable clips, speaker grilles, USB port bezel, optional marquee light diffuser frame.
- **Serviceability:** rear access door (hinged or magnetic) giving access to the PC, power brick, and encoder; control panel removable (screws or printed latches) for wiring and stick swaps.
- **Airflow:** vent slots low on the back/bottom (intake) and high on the back/top (exhaust); keep the PC's own intake/exhaust unobstructed.
- **Marquee:** optional backlit marquee at the top (LED strip + printed diffuser) — nice-to-have.

## 4b. Laser cutter: Glowforge (model TBD — ask)

- **File format:** the Glowforge app imports SVG and PDF for cutting/scoring reliably. DXF import exists but is reportedly limited to Premium subscribers and is known to reject some DXF variants. **Deliver SVG (preferred) or 1:1 PDF**, not only DXF.
  - Pipeline: export flat faces/sketches from Onshape as DXF → convert to SVG at true 1:1 scale (e.g. `inkscape` CLI or a small Python script with `ezdxf`) → verify a known dimension (include a 50 mm test square on each sheet).
  - Follow the user's laser colour standard (3d-print-modeling skill, laser.md "Colour standard"): 0.1 mm strokes `#ff0000` inner cuts, `#00a000` outlines (last step), `#0000ff` score; engrave = `#000000` evenodd fill, no stroke; `#b0b0b0` = ignored reference. Text as paths (the Glowforge ignores `<text>`). Name files `*.laser.svg` with `data-laser-thickness` (mm) on the root for laser-view thumbnails.
- **Bed size constrains part size.** Glowforge Basic/Plus/Pro take ~12" × 20" sheets (usable cut area a bit smaller, ~11" × 19.5"); the Aura is smaller. Confirm the model and cut area, set `#laser_bed_x/y`, and **split or orient any panel that doesn't fit** (side profiles and the top are the risky ones). The Pro's passthrough slot allows longer parts in one direction — ask if they have it.
- **Material thickness:** Glowforge handles ~1/4" (6 mm) sheet comfortably; plan structure around 3 mm and 6 mm stock.
- Nest parts per sheet and output one SVG per sheet, named by material/thickness.

## 5. Deliverables expected from the Onshape work

1. Variable Studio (or variables) as listed above.
2. Part Studio(s): laser panels, printed parts, simplified placeholder bodies for every component (PC, power brick, screen, driver board, stick, buttons, encoder, speakers).
3. Assembly showing everything in place — check interferences, cable paths, and that the panel can be removed.
4. **Laser files as SVG (1:1)**, nested per Glowforge sheet, with kerf handled consistently (keep the DXF too as a source copy).
   - Nest with `nestbolt` (installed 2026-12-06; usage and the v0.2.0 edge trap in the 3d-print-modeling skill's laser.md) and check the outline/hole colours and score/engrave paths survive its export.
5. **STL/3MF exports** for each printed part, oriented sensibly and split to fit the printer bed.
6. A **BOM**: sheets (size, thickness, quantity), fasteners (screws, heat-set inserts, magnets, hinges), electronics, cables.
7. A short assembly order (what to wire before closing which panel).

## 6. Suggested workflow

1. Ask the open questions below; record answers as variable values.
2. Build placeholder bodies for components using actual measured dimensions (or vendor CAD where available — many joysticks/buttons have published models).
3. Block out the cabinet silhouette around screen + panel ergonomics; review with the user (screenshot/rendering) **before** detailing joints.
4. Detail joints, mounts, vents, access door.
5. Do a cheap test: export one joint sample and a button-hole test strip for the user to cut/print and verify kerf, slot fit, and snap-in button fit.
6. Final exports + BOM.

## 6b. Confirmed answers (2026-11-23)

- **Laser:** Glowforge **Pro with passthrough**, **no Premium** → deliver SVG only (no DXF import).
- **Sheet stock:** MDF and plywood, both 1/8" and 1/4" on hand; can buy more. Structure in **1/4"** preferred. Actual thickness to be measured with calipers (nominal 1/4" varies).
- **Candidate main material:** user's veneered MDF-core "hobby project panels" (wood veneer both faces). Design for MDF-core strength: chunky tabs, no screws into edges, joints carried by printed brackets screwed through faces.
- **Proven joint:** user previously built a 1-player controller box (stick + 6-button arc + 2 top-left buttons + side button) from the same 1/4" veneered panels with **wide finger joints, ~30-40 mm fingers** — works well. Buttons are **screw-in (threaded body + large nut underneath)**, illuminated (4 terminals: switch + LED, quick-disconnect wiring) — no panel-thickness limit, 1/4" top is fine. Leave clearance for the nuts (~40+ mm across) between buttons and from walls, and ~50 mm depth under the panel for button bodies + connectors. Stick mounted with 4 screws directly through the 1/4" top. Reuse that joint style and hole sizes (ask for the original SVG).
- **Kerf:** unknown → include a kerf/slot-fit test coupon before the real cut.
  - **Lesson from GK2000 (2026-12-04):** its glued finger joints, cut with the snug kerf 0.75 measured for a hand-assembled project, went together but a bit tight. For GK3000's glued joints, leave ~0.1 mm total clearance per finger (compensate with ~0.65 for the same ply, or use the comb slot that slides on by hand without force; ~4.45 drawn for 5.1 ply). For dry, self-holding slots the calibration now uses 4.375 drawn (clr 0.025; 4.35 proved a little too tight, display shelf 2026-12-05).
- **3D printer:** **Voron 2.4 350** (~350 × 350 × 340 mm build volume), **ASA** preferred, anything OK.
- **Resin printer:** Anycubic Photon Mono X (~192 × 120 × 245 mm) — for small, fine, visible parts (speaker grilles, badges).
- **Concept renders:** `gk2000/concept_render.py` (PIL renderer, params at top). Feedback so far: compact/low-profile silhouette; no visible FDM parts unless well integrated; no long slot grilles (hex/pattern instead); one button per side panel (pinball flippers / L-R).
- **Decided (concept v2):** **360 mm wide, 11.6" 16:9 screen**, start/select (24 mm) **stacked between the stick and the 6-button cluster** (user: hands don't travel there), black **resin-printed flush speaker grilles** (oval, either side of screen), all other visible surfaces wood.
- **Scope:** completely **new cabinet** with its own control panel (not docking the existing controller box). **No hardware purchased yet** (stick, buttons, encoder, mini PC, screen) → design with parameterized placeholders. Screen target **~10"**. Buttons will likely again be screw-in with nut (same style as the existing box).

## 6c. Internal layout plan (draft, 2026-11-23) — `gk2000/layout_plan.py`

Rule: **nothing loose**. Every part sits in a printed (ASA) holder; holders bolt through laser-cut holes with M3 screws into heat-set inserts. No glue, no screws into MDF edges. Floor gets an M3 hole grid (20 mm pitch) in the equipment zone so holders can move when real parts arrive.

- **Control-panel module** (lifts out as one unit, one USB cable + 2-pin plugs for side buttons/LEDs): stick on a swappable printed adapter plate, 6 buttons + start/select (nuts), **encoder on printed standoffs under the CP right margin** (x 312-347).
- **Screen sandwich**: face board → LCD + 2 resin grilles (rear flange, flush front) → printed spacers/foam → **laser-cut carrier plate** (tabs into the side panels) → speaker boxes clamped between grille flange and carrier. One clamping system for screen + speakers, no screws into the face board.
- **Floor zone (under the screen slope, y ~145-235)**: PC PSU brick, 12 V screen PSU (if bare panel), HDMI/eDP driver board on standoffs, PAM8403 amp — each in a clip/cradle bolted to the floor grid.
- **Mini PC stands on edge against the back** (x 40-219, y 252-287, z 12-195), rear I/O facing up → cables reachable from the rear door, chimney airflow (intake low on fixed back strip, exhaust high on the door). Needs BIOS "power on after AC loss" (power button ends up at the bottom).
- **Rear**: fixed lower strip (IEC C14 inlet with switch+fuse, intake vents) + removable upper door (exhaust vents). Internal compact power strip feeds PC brick + screen PSU. Prefer pre-wired panel-mount IEC extension to avoid DIY mains wiring.
- **Front face**: panel-mount USB-A extension (x ~270-298). **Side panels**: one 30 mm button each (flippers / L-R), wired to the CP encoder via plugs.
- **BT dongle**: short USB extension, clipped under the top panel at the back (away from metal).
- **Cable management**: zip-tie slot pairs laser-cut in floor/sides + printed clips.

Open: bare panel + driver board (needs 12 V PSU) vs USB-powered portable monitor; mini PC model; CP retention (screws vs magnets vs front hinge); audio source (USB audio dongle vs driver-board audio out).

## 6d. Wide variant (candidate, 2026-11-24) — `WIDE` in `concept_render.py`

User's existing controller box is Jerware's "Mini PinSim Mini (Laser Cut)" (https://www.thingiverse.com/thing:4396382): top panel 482.6 mm (19") incl. tabs x 160 mm deep, front 60 mm, back ~95 mm, stick centred, 6-button cluster right, flipper buttons in the side panels. User says that width is fine, and it still fits the Glowforge bed without passthrough.

- W 482.6, 15.6" screen (active ~344x194, bezel opening 350x200), screen face 245 mm along the slope.
- 3" trackball (housing ~120 mm square, ~80-90 mm below the panel top) centred between stick and buttons (ball u 228, v 72); start/select side by side behind the ball (v 150); stick u 105, buttons from u 342.
- Interest in a **touchscreen** (Monument Valley, etc.): favours a USB-C portable touch monitor; consider 30-35 deg screen tilt and a rounded-over bezel edge.
- Trackball product link (Polycade 3") could not be fetched: get real dimensions before modelling. Reference: Ultimarc U-Trak needs an 82 mm hole, 3.2" (81 mm) screw spacing, designed for 17-19 mm panels, so a 6 mm panel needs a printed spacer to set ball height.
- **Side (flipper) buttons**: same spot as the PinSim box: centre 95.3 mm back from the front face, 45.6 mm below the top surface above it (`flipper_from_front`, `flipper_below_top`). On the 10 deg panel that is y 95, z ~61.
- **Mouse clicks (DECIDED 2026-11-24)**: `CLICKS_FRONT` with clicks 60 mm apart (click_du 30). Dedicated L/R click buttons (30 mm, dark caps). Layout: clicks in front of the ball (v 28, ball_u +-21), ball pushed back (v 112, housing ~v 52-172), start/select spread wide behind (ball_u +-80, v 150); panel_depth 185. Earlier alternative: row select | L | R | start behind the ball (`start_pos="click_row"`). Newest candidates (`SQUARE_A` / `SQUARE_B`): 4 buttons around the ball, L/R clicks at the front corners, select/start at the back corners; A = 160x120 rectangle on a 185 mm panel (ball v 96), B = 150x150 square on a 200 mm panel (ball v 103). Corner buttons must clear the ~120 mm housing: for a square layout, half-spacing >= 60 + nut radius / sqrt(2) (~75 mm for 30 mm buttons). Preferred wiring: the trackball's own click inputs if it has them (native mouse clicks, no remapping); otherwise an encoder that can send mouse buttons, with Steam Input as fallback.

## 6d-bis. Mini PC candidate (2026-11-24)

**KAMRUI Hyper H1** (user's likely pick): 129 x 129 x 51 mm, 65 W external brick, VESA bracket included. Likely variant: **Ryzen 7 6800H** (8C/16T, Radeon 680M, 45 W class, DDR5 SO-DIMM so RAM is upgradable). Heat: about 45-55 W inside a closed wooden box under load, so keep the low intake and high exhaust vents, and leave room for an optional quiet 80 mm exhaust fan on the rear door. Check the brick wattage on the actual listing (65 W quoted in some listings). Ports, as given by reviews and the manual (these sources disagree on the DP version):
- rear: 4x USB-A 3.2 Gen1, 2.5G LAN, HDMI 2.0, DP;
- front: 2x USB-A 3.2 Gen2, USB-C, 3.5 mm audio.
Rejected: Lenovo IdeaCentre Tower 08AKP10 (SFF, 89 x 291 x 340 mm, 8.2 L), which does not fit.
Placement: stands upright against the back wall on a printed cradle bolted to the floor grid (not to the removable rear door), ports facing sideways so both port sides stay reachable. Occupies about y 237-294, z 12-141, clear of the screen sandwich. Front ports can feed the internal USB devices (encoder, trackball, front USB extension). To check:
- BIOS "restore on AC power loss";
- whether the USB-C port does DP alt-mode and power out (decides if a USB-C portable monitor can run off it; otherwise HDMI plus a separate USB-C PD charger for the screen).

## 6d-ter. Mini-ITX alternative (sketch, 2026-11-26)

Being considered instead of the mini PC. Concept drawing: `itx_fit.py` (side section plus a view of the back wall). It fits the current 482 x 300 box, assuming the screen stack (face board, LCD, carrier) is about 30 mm deep. Free depth between the back of the screen stack and the back wall: about 104 mm at z 50, 85 at z 100, 67 at z 150, 49 at z 200 and 31 at z 250. Above z ~180 there is only room for the exhaust fans.
- **ITX board** (170x170) stands upright, parallel to the back wall, at x 16-186, z 12-182, components facing the player. The CPU cooler can be **at most ~47 mm** tall (Noctua NH-L9a 37 mm, Thermalright AXP90-X47); put the socket in the lower half of the board.
- **GPU via a riser** (PCIe 4.0 rated, shielded, 20-30 cm; drop to Gen3 in the BIOS if it is unstable) stands upright against the back wall at x 206-456, z 12-127, fans facing a vent grille in the fixed lower rear strip. Max size about 250 x 115 mm, 2 slots. A low-profile card (e.g. RTX 4060 LP, 182 x 69) is the easy option.
- **SFX PSU** (125x100x63.5) lies flat under the rear-left of the control panel (x 12-137, y 128-228), clear of the stick and the trackball.
  **Owned (user, 2026-12-01): Cooler Master V650 SFX Gold, model MPY-6501-SFHAGV**: SFX 125 x 63.5 x 100, 650 W, 80 Plus Gold, +12 V 54.1 A, modular cables, 92 mm fan on a 125 x 100 face. Plenty for a 65 W CPU plus a GPU up to ~250 W. Check the real unit and cable set (CPU 8-pin, PCIe 6+2, 24-pin length) when designing. Its fan face needs ~15 mm of free air: fan up if the control panel underside stays >= 15 mm above the PSU top (z 70), otherwise fan down over a floor vent (on feet or a grille). The amp and screen driver move to the floor at the right, y 140-225.
- **Heat**: an APU-only build is about 90 W. Adding a GPU brings it to about 200-250 W, which needs forced airflow: 2x 92 mm exhaust fans high on the rear door, intake through the grille behind the GPU plus low vents. A temperature rise of about 9 degrees C at roughly 50 CFM is fine for the LCD too.
- **Bonus**: the board's front-panel header can drive a real power button (an illuminated arcade button), so no AC-loss trick is needed.
- **The integrated GPU is not enough (user, 2026-11-26)**: Tiny Glade sometimes struggles on a Geekom A7 (7940HS, Radeon 780M). An 8700G APU has the same 780M, and the 6800H mini PC's 680M is weaker. If Tiny Glade matters, plan for a dedicated GPU: ITX board with a 65 W CPU (e.g. Ryzen 5 7600) plus a **low-profile card** on the riser (RTX 4060 LP, 182 x 69 x 40, about 115 W; or a newer low-profile model). Heat is about 180-200 W, so the 2x 92 mm exhaust fans are required, not optional.
- **Platform (user leaning, 2026-11-26)**: reuse the user's 2x 8 GB DDR4, so AM4 (B550 ITX plus a Ryzen 5 5600/5600X, 65 W) or Intel DDR4 (B660/B760 ITX DDR4 variant plus an i5-12400F class CPU). Prefer B550 over B450/A520 so the riser link runs at PCIe 4.0, since the RTX 4060 is x8 only. Cooler: NH-L9a-AM4 / NH-L9i-17xx (37 mm). Avoid hot CPUs such as the 5700X3D or a K-series under a 37 mm cooler. Check the RAM heatspreader height (it sits in the 50-85 mm gap).
- **GPU orientation and riser (DECIDED-ish 2026-11-26, user's layout)**:
  - Board on the left (x 16-186), **rotated 180 deg**: CPU and RAM low, with the most depth for the cooler (up to ~60 mm tall at z 30-125). The x16 slot ends up near the top-right corner (z ~160-168), and the I/O edge faces right with a ~50 mm gap for plugs.
  - GPU on the right, **upside down** (connector edge up) with its **fans facing the rear intake grille**, which puts its bracket at the top left, next to the board slot. LP card at z ~78-147.
  - Riser socket faces down above the card. Riser about **15 cm**, with the ribbon shifting sideways (45 deg folds).
  - The card sits on a printed cradle with its bracket screwed to a printed post, so the riser carries no load.
  - Card limits: height <= ~115 mm (top stays at z ~150), length <= ~230 mm, 2 slots.
  - Floor space under the card is free for the amp and screen driver.
  - Card candidates (user, 2026-11-26), checked against the rotated layout (card top at z ~150, so up to ~135 mm tall works; length up to ~230 mm):
    - **RX 6600** (preferred): about 132 W, 1x 8-pin, PCIe 4.0 x8 (wants B550). Sapphire Pulse 193 x 120 x 40 fits easily; ASRock Challenger ITX 179 x 124 x 40 is the most compact. Avoid long triple-fan models (Gigabyte Eagle ~280 mm).
    - **Alternatives around $180-230 used (2026-12-07, rough mid-2026 prices from memory, re-check in 2028)**:
      - RX 6600 XT / 6650 XT: +15-25 % over the RX 6600, 160-180 W, ~$170-200; only the compact models fit (PowerColor Fighter, ASRock Challenger ITX), many are 240-280 mm.
      - RTX 3060 12 GB: +5-10 %, 12 GB, DLSS, 170 W, ~$180-210; Gigabyte Mini ITX 170 mm, Zotac Twin Edge 224 mm.
      - RTX 3060 Ti: +35-40 %, DLSS, 200 W, ~$200-230; Zotac Twin Edge 225 mm. Best performance per dollar used, but ~70 W more heat than the 6600.
      - RTX 4060: about 3060 Ti speed at 115 W, LP versions exist; likely ~$150-200 used by 2028, probably the best fit for the cabinet's heat budget.
      - Skip the RX 5700 XT (225 W, old, often blowers) and Arc A750 (weaker under Linux).
    - **RX 580**: about 185 W, PCIe 3.0 x16. Sapphire Pulse 230 x 125 x 40 just fits (~10 mm to the side wall); Nitro+ models are too long. Roughly 2/3 of RX 6600 performance for more heat; Windows drivers are in AMD's legacy maintenance branch, while Linux Mesa is fine.
  - Note: with fans to the rear and the connector edge DOWN, the bracket would be on the RIGHT, far from the board, so do not use that orientation.
- **Rejected (2026-11-26)**: rotating the board 90 deg so the slot sits at the bottom right. The I/O would face the floor, so the board would need lifting about 45 mm to leave room for plugs, which pushes its top edge (24-pin, often the RAM) to z ~225, where only ~40 mm of depth remains. The riser would still need a fold, because the slot would be vertical and the GPU socket horizontal.
- **Exhaust fans (2026-11-26)**: at depth 300 there is no room for them inside. The screen-back wedge leaves too little depth above the board and GPU (board top z 182, but a 92x25 fan plus 10 mm clearance needs its top at z <= 238), and the fans first drawn at z 238-330 were wrong. **Proposal: depth 330 mm.** Then 2x **Noctua NF-A12x25 PWM** (120 mm, chromax.black optional) fit high on the rear door at z ~200-320 (a 120x25 fan's top edge must be at z <= 320). Alternatives: NF-A9 (92x25) or slim NF-A9x14 / NF-A12x15. Air needed is about 1.76 x W / dT, roughly 45 CFM for 250 W at dT 10 C, so two A12x25 at about half speed are enough.
  - **Option kept open (user, 2026-11-26): stay at depth 300 and mount 2x NF-A9 PWM (92x25) on the OUTSIDE of the rear door**, high up (z ~240-335) where the warm air collects, pulling through ~88 mm cutouts.
    - Fit finger guards (metal fan grills or a laser-cut cover on standoffs); kids will be around.
    - Leave 5-10 cm between the cabinet back and the room wall.
    - At ~60-70% speed the two fans move enough air and stay quiet.
    - Inside at 300 mm only slim 92x14 fans fit, at z 176-268, with ~10 mm between their intake and the back of the screen. That is cramped and noisy, so it is not recommended.
  - Minimum depth for 92x25 exhaust fans inside, above the board (fan z ~186-278, 25 mm plus 10 mm clearance): **315 mm** (320 for margin). 120x25 fans need 330.
  - Third option that stays at 300 deep with no external fans: 2x 92 mm **intake** fans in the floor under the GPU (x ~236-466, y ~200-292) plus passive exhaust slots high on the rear door (positive pressure, chimney effect). Needs ~20 mm feet, dust filters and a hard table surface, and the amp/driver must move forward.
  - Wire both fans to one SYS_FAN header with a Y-cable (NA-YC1), with an inline plug so the door can come off.
  - Drive them from GPU temperature: FanControl on Windows, CoolerControl on Linux. BIOS curves only see the CPU.
  - Laser-cut grilles need a high open area (>50%) or they get noisy.
  - The NH-L9a CPU cooler already ships with a Noctua NF-A9x14.
- **If the screen stack ends up thicker than 30 mm**, add 20-40 mm to `depth`. Only the sides, top and floor grow.

## 6f. Drop resistance (requirement, 2026-11-26)

The user expects the box to be dropped or thrown. Estimated mass with the ITX build: ~8-10 kg. Design for tip-overs and table-height drops, with nothing fragile taking the impact.
- **Joystick upside down**: with the current profile, a box lying upside down rests on the front-top edge and the screen-top edge. The line between them passes **~0 mm** from the top of a ~60 mm ball top (+4 mm for 55, -4 mm for 65; `profile()` geometry, stick at v 88). Fix: **TPU corner bumpers** standing 15-20 mm proud at every corner of the side profile (front-bottom, front-top, panel/screen joint, screen-top, back-top, back-bottom) on both sides. Upside down or on its side, the box then rests on the bumpers, with 15-20 mm of clearance over the stick and the side buttons (which stick out ~10 mm). Print in TPU 95A on the Voron (direct drive) and screw through the panel faces into printed inner blocks. This also protects the MDF corners, which chip easily.
- **Accepted (user, 2026-11-26): bumpers, carry handholds, screen hood.** Rendered with `concept_render.py` strip `rugged` (params `hood`, `bumpers`, `bumper_mm`, `handholds`, `handhold_*`).
  - **Hood**: the side panels and the top stand **20 mm proud of the screen face** (cheeks plus a visor lip), built outward so the inside volume does not shrink. The screen is concave relative to the outer hull, so on a flat floor it never touches; the hood stops toys, table edges and pokes. Screen recess below the cheek/bumper plane: 20 mm from the hood alone, 38 mm with bumpers.
  - **Bumpers**: 18 mm TPU caps on the 5 convex corners of each side profile (front-bottom, back-bottom, back-top, visor-top, front-top), with 40 mm arms. The bottom ones double as feet, so give them a grippy pad. Upside-down stick clearance: 0 mm today, 5 mm with the hood, **23 mm with hood + bumpers**.
  - **Handholds**: 80 x 28 mm slots centred at y 175, z 90 on both sides, roughly at the centre of mass. The inner cups (x 6-31) sit above the SFX PSU on the left and the amp on the right, and behind the flipper buttons. Re-check against the real centre of mass.
- **Carcass**: glued finger joints. Consider **birch plywood instead of veneered MDF** for the structural panels, since MDF crumbles at the corners and finger roots on impact. Printed inner corner braces screw through panel faces, never into MDF edges.
- **Screwed-on panels need mid-span support (lesson from GK2000, 2026-12-04).** GK2000's S1 (the PinSim's bottom, 469 x 142 in 5.1 ply) is screwed only at its 4 corners into the P2 blocks, and it bows in the middle. Give every removable or screwed-on panel a fixing at the middle of each long edge too (an extra block with an insert, or a cleat along the edge), and keep unsupported spans under ~250 mm. On GK3000 this matters most for the floor (PSU, GPU, feet at the corners) and the rear door.
- **Score assembly markings on the inside faces (lesson from GK2000, 2026-12-04).** GK2000's floor (U6) only had the screw holes, so it was hard to tell what goes where. On GK3000, score on each panel's inside face the outline and name of every part fixed to it: printed holders, the PC, the PSU, regulators, Wago blocks, adhesive tie mounts and cable routes, plus the step number. This works on panels whose outside isn't engraved, cut inside face up (drawing mirrored): in GK2000 that was only the floor (U6) and the front behind the PinSim (U3, with the cable opening). Engraved panels (face, sides, back) can't get it in practice: rely on their holes, pilots and printed parts' shapes to locate things.
- **Nothing visible through the vents (lesson from GK2000, 2026-12-24).** The blue and red LEDs of GK2000's NFC reader shine
  out through the exhaust triangles in U7, because the reader's parts face the back, right behind the vents. For
  GK3000, in this order:
    - keep the vents out of the line of sight of every board with LEDs (reader, screen driver, PC, sensor boards), or
      put a matt black baffle behind them with an air gap;
    - if a board must sit there, print an opaque cap over its LEDs, held by the board's own screws, plastic only (metal
      or foil near the reader's antenna shortens its range);
    - the reader can also face the slot with its LEDs, but not on GK2000's 3 mm posts: its USB-C socket is 3.3 tall and
      the plug is thicker still. It needs taller posts or a pocket for the plug in the sleeve wall, and a new
      range test.
  The back leg of GK2000's PC clamp (P5c, printed in a light colour) also shows, because it stands right against the
  holes. Keep parts ~30 mm or more away from the vents, which also keeps the holes open for the air. Print or paint
  everything matt black that can be seen through them, and score the vent outline on the panel's drawing of the
  inside, so that a part in front of the holes is noticed in the CAD.
- **Nothing held by gravity**:
  - the control-panel module is screwed down (captive screws or inserts), not just resting;
  - the rear door uses screws or a turn latch (magnets alone pop open);
  - the **trackball needs a bezel lip that retains the ball** (check the chosen model; a ~3" ball weighs a few hundred grams).
- **Heavy parts**:
  - GPU held at both ends (bracket screwed to a post plus a cradle at the far end), and the riser socket on the same bracket so the ribbon carries no load;
  - SFX PSU through-bolted with nuts under the floor rather than into heat-set inserts;
  - low-profile CPU cooler (light; tall coolers are a drop hazard);
  - storage on M.2 NVMe only;
  - cables clamped near their connectors.
- **Screen**: floating on foam in the sandwich. For protection, a 2-3 mm **polycarbonate** cover (it does not shatter; NOT laser-cuttable, so buy it cut to size or score it). Acrylic is laser-cuttable but cracks. A cover rules out a touchscreen, so this is a trade-off.
- **Speaker grilles**: standard photopolymer resin is brittle; use tough resin or print them in ASA.
  - **Acoustics (lesson from GK2000, 2026-12-01).** GK2000's first grille was 4 mm holes laser-cut in the 5.1 mm face board, with P4's 9 mm sound cutout between grille and cone. That 15 cm3 front pocket plus the thick perforation resonates at about 4 kHz and rolls off above it. GK2000 was changed before cutting: the grille is now P4's first printed layers, right on the speaker face, behind an open 45 deg funnel up to a plain U4 cutout (spec "Speaker mounts P4L / P4R"). For GK3000, reuse that: put the cone as close to the grille as possible.
  - **Geometry:**
    - a printed cup sits in a board cutout sized to the speaker's front;
    - grille web 1.2-1.6 thick, flush with the board face;
    - rear flange on the board back, clamped by the carrier plate;
    - speaker front pressed onto the grille back through a ~1 mm foam gasket (seals the gap and sets a 1-2 mm cone gap).
    - **Width budget (2026-12-09).** GK2000's P4 spends width on two things:
      - a ~47 deg funnel over the ~12 mm from grille to face, which widens the face cutout to 52.3 for a 26.5 cone recess;
      - a 10 mm glue lip all round, which makes the body 81 wide.

      For GK3000, the flange and the speaker screws go only at the top and bottom ends (long axis vertical), with none
      at the sides. Two options:
      - **Flush cup:** no funnel. The board cutout is the speaker front + ~2 per side (cup wall + clearance), so a 40-wide
        speaker needs ~44-45 of face strip.
      - **Steep-sided funnel:** if the grille stays back from the face, the sides are near vertical (a short straight
        channel; like the 47 deg funnel it has no overhang, since the opening only widens towards the face) and only the top and bottom ends flare. Check the channel resonance with
        `gk2000/onshape/grille_response.py` (open 12 mm channel ~ c / 4L ~ 7 kHz).
  - **Holes:** at least 50% open (e.g. 3 holes on a 4 hex pitch), hole diameter >= web thickness.
  - **Expected effect:** grille resonance above ~15 kHz, i.e. transparent for these speakers.
  - **Check:** check the chosen speaker's cone depth and front rim.
  - **Domed option (user idea, 2026-12-01).** A shallow (2-3 mm) dome proud of the board is acoustically neutral: the extra air under the dome is offset by the extra hole area. Make it a constant-thickness shell. It is a styling choice; resin suits it (FDM would show terracing). Use tough resin, and keep it within the hood's protection. A flat-faced speaker can't follow a dome forward: it stops at the rim, and the centre gap grows by the rise. A **flat-topped raised pod** lets the speaker move forward by the rise with the same 1-2 mm gap. That sounds the same as the flush cup; it only frees depth behind the board.
  - **Formulas:** perforate -3 dB f = c sigma / (pi (t + 2 delta)); front pocket Helmholtz f = c / (2 pi) sqrt(S / (V L)).
- **Carry handholds**: cutouts in the side panels near the centre of mass, each with a printed inner cup to keep fingers out of the electronics.

## 6g. Airflow faces (2026-11-26)

Any face can take intake or exhaust, as long as intake is low and exhaust is high. Options:
- **front face**: only ~78 mm tall inside, and the click buttons are behind its centre, so only 60 mm fans fit at the two ends, or passive slots;
- **right side, low**: room for a 92 mm fan next to the GPU (x ~451-476, y ~200-292, z ~20-112);
- **left side, low**: occupied by the board and PSU;
- **sides and back, high**: the screen wedge is too thin for fans but fine for passive slots.

Option that stays at depth 300:
- intake fans low (right side 92 mm, optionally 60 mm fans at the front ends), with filters;
- the GPU breathes through the rear grille;
- **passive exhaust slots high** on the back door and at the top of the side panels, with positive pressure and chimney effect;
- all fans behind guards.

## 6h. Sheet stock and laser fit (2026-11-26)

User's usual panels: **12 x 19 in (305 x 482.6 mm)** (corrected 2026-11-26; earlier notes in this section assumed 12 x 24, so re-check build A's nesting: its rotated sides, 295 x 476, barely fit a board and still need passthrough because 295 > 279 cut depth). Glowforge Pro: cut area ~495 x 279 mm; the passthrough slot takes material up to 20 in wide and 1/4 in thick. A 24 in sheet only fits by passthrough, 12 in across and 24 in along the feed, so about **295 mm usable across**.

Panel sizes at depth 320:
- **sides 320 x 353**: too big for a 12 x 24 sheet as an upright rectangle, but they **fit rotated ~45 deg**, because the screen-slope chamfer makes the profile narrow diagonally. Minimum width at depth 300: 274 mm with no hood, 280 with a 20 mm hood. At depth 320: 288 with no hood, **295 with a 20 mm hood** (about 5 mm margin each side on a 305 sheet). Length about 476, so one side per sheet. A 15 mm hood or a 310-315 depth gives more margin. The veneer grain then runs diagonally on the sides;
- **bottom 483 x 320**: 320 is over 295;
- **483-wide panels that fit 12 x 24 by passthrough**: control panel 188, screen face ~240, back door ~235, back strip ~120, front 90, top/visor ~75. Packing, about 4 sheets: [panel + top], [screen face], [door], [strip + front].

Options for the sides and bottom:
- **Bottom = plain plywood (user, 2026-11-26)**: not laser-cut and not visible, so use a one-piece **9-12 mm birch plywood** board (483 x 320).
  - The sides, front and back get **no fingers on their bottom edge**. Hardwood cleats (~12 x 12) are glued along their inside faces, and the board screws up into the cleats from below. No screws go into MDF edges.
  - Plywood holds wood screws, so the equipment holders can screw straight in anywhere. The M3 hole grid is dropped (or marked with a paper or laser-cut template if wanted).
  - Optionally the board is removable: it comes out as a sled with the PC, PSU and amp on it, for servicing.
  - **PC on the back panel (DECIDED by user, 2026-11-26)**: the motherboard is screwed flat to the lower back panel, so the **back seam must sit above it, at z ~200** (board top 182). Fixed lower back panel z 0-200; removable door z 200-top.
    - Mount the **GPU cradle, bracket post and riser socket on the same lower panel**, so board, riser and GPU flex together. The GPU intake grille is in that panel, behind the GPU fans (z ~78-147). The IEC inlet goes at the lower right (x ~430-470, z ~20-60).
    - Board mounting: M3 countersunk screws through the panel from outside into female-female standoffs. Shift the board to x >= 20 if a side cleat runs along the back edge (or segment the cleat).
    - **No full-width batten at the seam**: it would clash with the fans. The door screws into the side and top cleats (M4 into threaded inserts), and its bottom edge sits in printed clips on the fixed panel's top edge.
    - **Door carries 2x 92x25 exhaust fans at z ~205-297** (at depth 320 a 92x25 fan's top must be at z <= ~294-297 for 35 mm of breathing room; 120 mm fans no longer fit on the door). At depth 300, use outside-mounted fans on the door instead (6g).
    - **The lower back panel is laser-cut after all** (user, 2026-11-26): GPU intake grille (pattern, e.g. ginkgo), precise board standoff holes, IEC cutout. At 483 x 200 it fits one 12 x 24 sheet by passthrough, or the bed directly from a 20 x 10 in piece. Use the laser stock, or **laser-cut decent birch plywood** (avoid construction ply with voids and glue pockets). Plain hand-cut plywood stays for the bottom and the internal plates. The door (two round fan holes plus screw holes) can be either; a hole saw is enough.
    - **Why the back is in two pieces / which opens (2026-11-26)**:
      - The seam is needed anyway: a one-piece back (483 x 353) does not fit a 12 x 24 sheet (353 > ~295 across).
      - "Door" is a leftover name from the mini PC plan (reaching the PC's ports). Both back pieces are just **screwed panels** (M4 into threaded inserts in the cleats), not a hinged door.
      - Upper panel: service access to the screen sandwich. The carrier plate should be screwed from behind (not tabbed into the sides), so the LCD and its cable can be reached or swapped without taking the cabinet apart. Also for cleaning the fans.
      - Lower panel: removing it brings the whole PC out of the back.
      - **Access check**:
        - The upper opening alone is cramped. Behind it there is only a 33-69 mm deep wedge (at depth 320), and the LCD (~360 x 225) cannot come out through a 147 mm tall opening.
        - Service order for the screen: pull the lower panel out as a PC drawer (leave ~150 mm cable slack, then unplug), then remove the upper panel (the fans come with it). The whole back is then open (471 x ~347), so unscrew the carrier and tilt the LCD out backwards.
        - Other exits: PSU and amp through the removable bottom; controls and encoder by lifting out the control-panel module.
      - **Control panel glued in (user, 2026-11-26)**: no lift-out CP module. Its finger joints are glued like the rest of the shell, which makes it stiffer and drops the CP retention mechanism. **All control service goes through the removable bottom.**
        - With the bottom off, the whole CP underside is exposed, since nothing else sits under it.
        - Buttons: unscrew the nut from below and push out the top.
        - Stick: remove the ball top, undo the nuts from below and drop it out.
        - Trackball housing and encoder board: from below.
        - Service position: box upside down; the hood and bumpers keep the screen off the table.
        - The bottom becomes the main service hatch: M4 machine screws into threaded inserts in the cleats (not wood screws). Leave slack in the PSU/amp cables, or rely on the modular SFX PSU's plugs.
        - Service table update: controls and encoder come out through the bottom.
      - Either could be fixed permanently if the user prefers; a fixed lower panel means PC service is only through the removable bottom.
    - Optional: make the lower panel removable too (inserts). The PC then comes out of the back after unplugging the PSU cables, CP USB, screen, audio and fans. The floor (plywood) carries only the SFX PSU and the amp.
  - A heavier floor lowers the centre of mass. Cut any fan or vent holes with a hole saw.
- **Plain plywood for straight-cut, unengraved parts (user, 2026-11-26)**: bottom, back strip, back door, ITX tray plate and the screen carrier plate. Laser stays for the sides, front, control panel, screen face and top/visor, which are visible, engraved or have precise cutouts.
  - **Back**: 6 mm plywood (keeps the 6 mm `t` the clearance numbers assume), set in between the sides on cleats.
    - Fixed strip: screwed into the cleats.
    - Door: M4 machine screws into threaded wood inserts in hardwood cleats, so it can be removed repeatedly.
    - Openings by hand: hole saw for the fan holes; jigsaw for rough rectangular holes, covered by a bought metal fan grille / perforated sheet (GPU intake) or a small **laser-cut or printed trim plate** carrying anything that needs a precise cutout (IEC inlet, decorative ginkgo grille).
    - Stain or paint the back to match.
  - **Cleats** (~12 x 12 hardwood, glued to the side/front faces) take up 12 mm along those edges inside. Use short segments where they would hit the ITX board (left back corner, board at x 16) or the fans.
- (superseded by the plywood bottom) **Simplest with 12 x 24 only**: rotated sides, plus a **bottom split in two** with a batten under the seam. The floor does not take side impacts, so a split there is acceptable.
- (a) buy **2 x 2 ft panels** of the same stock and saw them to <= 20 in wide before passthrough.
  - Sides: from 15 x 24 in rips, 353 across and 320 along the feed.
  - Bottom: from a 20 x 24 in rip, 483 across and 320 along the feed. The leftover 508 x 290 piece takes the screen face or the door.
  - About 3 sheets; the 9 x 24 in offcuts take the front, top and back strip.
- (b) **depth <= ~295** makes everything fit 12 x 24. Side 295 x 353, with 295 across and 353 along the feed. This costs ITX room behind the screen, so it only works with the no-depth airflow options (6g).
- Do not split the sides (they take drop loads).

Engraving tip: passthrough jobs are cut in segments, and alignment between segments is not perfect. Keep engraved motifs (sides) from straddling a segment boundary, or check alignment on scrap first.

## 6h-bis. User's existing screen (2026-11-26)

**Not used: the cabinet stays at 15.6" (user, 2026-11-26).** The notes below are kept for reference only. The user owns a **10.1" "Raspberry Pi display + video driver board" kit**, label `DSDP1000-10.1` (no public listing found). It is a bare panel plus an HDMI driver board, probably with no touch.
- Still to check on the board: resolution (10.1" Pi kits are 1024x600 or 1280x800), power input (12 V barrel or 5 V micro-USB), and the panel/driver outline and connector side.
- Rendered against the 15.6" with the same `CLICKS_FRONT` layout, at `scr_w` 217, `scr_h` 136 (16:10, 1280x800 class) and `screen_face` 195: the cabinet drops from **353 to 306 mm** tall. The 471 mm wide face then has a lot of wood around the screen (room for big speakers and art).
- **Big consequence for the PC choice**: at 1280x800 (or 1024x600) the GPU load is roughly half or less of 1080p. A 780M/680M may then run Tiny Glade fine (a Steam Deck runs it at 1280x800 on a much weaker GPU). Test on the user's Geekom A7 at that resolution before committing to ITX + dGPU; if it is smooth, the mini PC route (6d-bis) comes back. ITX + RX 6600 would be heavy overkill for this panel.
- Power: the driver board takes 12 V or 5 V from a PSU SATA/Molex lead (ITX), or from the mini PC setup's supply.

## 6i. Power (proposal, 2026-11-26)

**Build A front USB (user idea, 2026-12-01):** instead of GK2000's snap-in panel socket, a USB-A breakout board (female socket on a small PCB, 4 pads VBUS / D- / D+ / GND at 2.54 mm, one mounting hole) in the printed I/O insert, wired to the ITX board's internal USB 2.0 header (9-pin header cable or a cut shielded USB cable, twisted D+/D-). USB 2.0 only: enough there (user, 2026-12-01). A USB 3 port for an external SSD is not planned; if ever needed, on the side or back: a USB 3 male-to-female pass-through breakout (PCB with 4 mounting holes, solderless) screwed into a printed frame, its male end plugged into a short USB 3 extension (<= 0.5 m) from a rear board port or a 19-pin header adapter. Needs ~90-100 mm free behind the panel (board + plug overmold); tie the cable down so it can't pull off the male plug. Measure the PCB, hole and socket overhang; the insert must take the plug force on the socket shell, not the solder joints.

**Build A Ethernet (user, 2026-12-01): required.** The board's RJ45 faces into the box (I/O edge to the right), so bring it out on the lower back panel: an RJ45 keystone coupler (Cat6, shielded) in a printed keystone frame + a ~0.3 m patch cable to the board, or a panel-mount RJ45 extension cable with screw ears. Keep it reachable with the back door closed.

**Build A power entry: OPEN (user, 2026-12-01), decide from renders of the options.** (a) Expose the owned SFX PSU so its own C14 socket + rocker are used directly (bolted through the panel with its 4 x #6-32 rear screws, its exhaust leaves the box). The back wall's bottom is taken by the board and GPU, so either the left side wall (PSU flat under the CP, turned so its socket faces x 0, at x 6-106, y ~128-253 with depth 320) or the rear right under a raised low-profile GPU (no RX 6600; amp / driver move). (b) Keep the PSU inside and wire mains to it: the snap-in inlet below (hand-spliced), or a prebuilt panel-mount C14 -> C13 extension cable.

**USB-C PD trigger boards with mounting holes (user, 2026-12-08):** if a build is PD-powered again, pick a trigger board with **two mounting holes right beside the USB-C socket** (e.g. the button + LED voltage-select boards sold as "3 versions": terminal block, USB-A or bare). Two screws next to the socket take the plug forces straight into the holder, so it can be a flat plate with 2 inserts instead of GameKid 2000's sleeve, filament pin and glue (P7 took many rounds because its board, with a DIP switch and no holes, could only be held by its outline). Check that a button-selected voltage is **remembered at power-up** (some boards restart at 5 V, which would not boot the PC); measure the hole spacing and the socket's overhang past the PCB edge before designing.

**Build A inlet (user, 2026-11-26):** use the proper snap-in C14 inlet module with an illuminated rocker switch (e.g. AC-01-2 style, made for 2 mm panels, so it needs a thin printed or 3 mm mounting plate). The user is fine with wiring mains (insulated 6.3 mm spade connectors with boots, earth connected). Build B (2026-11-27) switched to **USB-C PD power** instead of IEC: user has plenty of USB-C chargers and wants to run it from battery banks too. Chain: full-featured USB-C panel-mount extension in U7 -> PD trigger board at 20 V (12 V isn't offered by every charger, and 12 V x 3 A = 36 W is too tight) -> sealed 20 V -> 12 V 5 A buck on U6 -> DC pigtails to the Beelink (5.5 x 2.5) and the driver board (5.5 x 2.1). Removes the internal 12 V brick, its P9 cradle and all mains from the unit; cost is about the same (~$25-28 vs ~$30). 65 W source recommended. Details in build-b-bom.md (Power notes).


One mains inlet and one PSU feed everything; no internal power strip or separate bricks.
- **Inlet**: pre-wired panel-mount IEC C14 extension (with switch and fuse if available pre-wired), so there is no DIY mains wiring. Short C13 lead to the SFX PSU; leave the PSU's own rocker on.
  - Location: **right side panel, low, toward the back (y ~240-270, z ~20-50)**. It is laser-cut (precise cutout), stays put when the back panels or bottom come off, and is clear of the GPU (x <= 422), the amp and the back-bottom bumper (which covers y 280-320, z 0-40).
  - The lower back panel's right corner is the fallback.
- **PSU**: SFX **450-600 W**, fully modular, semi-fanless (e.g. Corsair SF450/SF600, Cooler Master V550 SFX). Peak load ~260 W (5600 ~76 W, RX 6600 ~132 W, board/SSD/fans ~30 W, screen ~15 W, amp/LEDs ~10 W). It exhausts inside the box (~25 W loss), which the case fans remove.
  - Turning the PSU so its rear grille and inlet sit in the left side panel was considered and rejected: the cutout would leave only ~8 mm of wood below the handhold, and it is tight against the stick body and flipper nut.
- **Screen**, depending on the still-open screen choice:
  - **USB-C portable monitor**: video over (mini-)HDMI or DP from the GPU (an RX 6600 has no USB-C). Power from a **12 V -> USB-C PD source module (20-30 W) fed from a PSU SATA/Molex lead**, so it switches with the PC.
    - The motherboard's USB-C (often 5 V / 3 A) may be enough for some monitors.
    - Touch needs a USB data link (the monitor's full-function USB-C to a board USB port).
  - **Bare panel + driver board**: the driver takes 12 V (typically 2-4 A) straight from a PSU SATA/Molex lead.
- **Control board (encoder), trackball, BT dongle**: USB bus-powered from the board, so they are only on when the PC is on.
  - Button LEDs: 5 V LEDs from the encoder's LED outputs if the total is < ~400 mA (about 10-12 buttons at 20-30 mA). Otherwise feed them from the PSU 5 V (Molex) through the encoder or a small driver.
  - 12 V LEDs would need the PSU 12 V.
- **Amp**: PSU 5 V (PAM8403) or 12 V (TPA3110/3116 class) from a Molex/SATA lead, with audio from the board's line-out. A shared ground avoids loops; if class-D whine appears, add an LC filter or a USB DAC.
  - **Lesson from GK2000 (2026-12-11): plan a ground-loop isolator in the audio input.** GK2000's PAM8403, powered from
    a buck converter on the PC's 12 V, put noise into both the speakers and the headphones: the amp's current pulses
    returned partly through the audio cable's ground. Cutting the amp's audio ground fixed the headphones but not the
    speakers. Fix: a stereo audio isolation transformer (the 3.5 mm car-audio type, ~$5-10, plugs cut off) between
    the headphone jack's switch lugs and the amp, with the amp's G on its output side. With an ATX PSU the ground
    wires are thicker, so the noise may be lower, but the loop is the same (Molex ground and line-out ground both
    lead to the PSU). Also: ground the volume pot's metal body, power the amp with thick (20-22 AWG), twisted leads.
  - **Speakers and amp (user, 2026-12-16, tentative):** larger speakers in an enclosure of our own, maybe with a passive
    radiator, and a PAM8610-class amp fed straight from the 12 V (no buck converter). Its own ground-loop isolator, a
    bigger, better one than GK2000's small 600:600 board: with speakers that reach the bass, the isolator must pass
    it, and small transformers lose the low end and distort there at line level. Check the response and the maximum
    level at 20-50 Hz before buying (a line-input transformer such as Jensen's JT-11P-1 is the high end). Cheaper
    candidate (user, 2026-12-17): the generic "HT-MB-CPC HT-9696" board, two 1:1 600 ohm transformers in metal cans
    with screw terminals (no published specs). First measure GK2000's small board (sweep from the PC through it):
    if it is flat down to ~60 Hz, about as low as the GK3000 speakers will go, it is good enough.
  - **Lessons from GK2000's speakers (measured 2026-12-16, isolator in):** the remaining hiss is the amp's own noise,
    and the player sits close, so set the amp to its lowest gain and drive it at line level. GK2000's enclosed
    3070 speakers give nothing below ~250 Hz and have two strong resonances (+14 dB at 860 Hz, +10 dB at 7.4 kHz),
    cut by a PipeWire EQ (gk2000/software, "Audio"). Measure GK3000's speakers the same way once they are in the box.
- **Power monitoring (user, 2026-12-14: wanted; ESP32-C3 SuperMini boards owned):** per-branch power for the screen
  and the speakers, published over MQTT so both the PC and Home Assistant get it.
  - Sensors: one **INA226 module per DC branch** on the PSU leads (screen driver or its USB-C PD module, amp; a third
    for the LEDs if wanted), all on one I2C bus (addresses set by the A0 / A1 pads). Each reads bus voltage, current
    and power up to 36 V. Pick modules with an **R010 shunt** (0.01 ohm: up to 8 A, 0.25 mA steps); the common R100
    shunt stops at 0.8 A, too low for a 12 V screen. (An INA3221 does 3 channels on one board but stops at 26 V and
    1.6 A with its stock shunts.) ~$2-3 each.
  - ESP32-C3 SuperMini with **ESPHome** (`ina226` sensors, `mqtt:` to the same broker as gamekid-timekeeper, so HA
    picks the sensors up by discovery and the PC subscribes). I2C on two free GPIOs, not the strapping pins 2 / 8 / 9.
    Power it from the PSU's 5 V standby (purple wire) to also see standby draw, or a switched 5 V lead if not.
  - The PC itself: the CPU and GPU report their own power (`zenpower` / RAPL for the Ryzen package, `amdgpu`
    `power1_average` for the RX 6600), most of the PC's draw but not all of it (board, RAM, SSD, fans, PSU losses).
    For the true total, a smart plug with metering (ESPHome or Shelly, ~$10-20) on the cabinet's mains lead; the PC
    is then the total minus the INA226 branches (divided by the PSU efficiency, ~0.9).
  - Cost ~$10 for the sensors and wiring (the C3 is owned), plus the plug if wanted.
- **Fans**: board headers (see 6g/6d-ter).
- **Power button**: illuminated 24 mm arcade button wired to the board's front-panel header (PWR_SW plus PWR_LED). Put it where kids won't hit it by accident: the right side near the back, or recessed. Short press = OS shutdown, hold 4 s = hard off.
  - Optional: BIOS "power on by USB" (needs ErP off) so pressing Start wakes it. Side effect: USB standby power keeps the button LEDs lit while off. ErP on = LEDs fully off, but no USB wake.
- **"Restore on AC loss"** is no longer needed (there is a real power button). The AC-loss trick could still let a switched wall socket turn it on.

## 6j. Screen bezel for the 15.6" touchscreen (options, 2026-12-02)

GK2000's screen sits ~7 mm behind the face (5.1 ply + the panel's frame) behind a vertical wall of end grain. For a
touchscreen that blocks the last 3-4 mm near each edge. The user wants it near flush, or tapered. A 15.6" 16:9
panel has an active area of ~344 x 194, and the module is ~355-360 x 220. A printed bezel would be ~380 x 245 outside, too big for
the Voron's 350 bed even diagonally. The options, preferred first:
- **Routered chamfer on the face board (no print).** The user's 0.203 ply is a single core between 2 veneers, so a
  chamfer shows one core band (plus a thin veneer line), not stripes. Use a 45 deg bit with a bearing, ~4 deep, and keep
  ~1 mm of flat at the back (no knife edge). Laser-cut the opening a few mm smaller so the bevel ends at the active
  area, with inner corner radii >= the bearing radius. Stain the core to the cherry, or ink it black for a bezel look.
  Test on an offcut first (core colour, veneer chipping).
- **Two-layer pocket for a cover glass (flush; no print).** If the touchscreen has an oversized cover glass with a
  black border: a 3 mm front layer cut to the glass outline, glued on a main layer with a smaller opening (the
  ledge). The glass sits flush on foam / VHB tape, and edge swipes work. Leave 0.5 mm round the glass and maybe chamfer
  the wood edge; the glass edge is exposed (kids).
- **Stepped layers (no print).** 2-3 thin layers, each opening 1-1.5 larger than the one behind: a terraced
  "taper", retro looking, laser-exact.
- **Printed tapered bezel (fallback).** 4 mitred bars, ~25-30 wide, so the seams sit at the corners like a
  picture frame. The ~380 long top and bottom bars print diagonally (fits up to ~470); print them taper side up, with a brim
  (ASA curls on long thin parts) or in PETG. Each bar sits in the wood opening (like GK2000's P3 / P4) and screws on
  from behind; pins in the mitres align them, no glued seams. The taper must not press on the touch area (false
  touches): rest it on the black border or leave a gap.
- Whatever the bezel: the screen stays removable from behind, on soft foam, with nothing squeezing the glass.
- **Still needed:** the touchscreen's details (cover glass size and thickness, black border width, flex cable exits,
  mounting tabs / frame) decide between the chamfer and the pocket.

## 6k. Speakers, amp and bass (proposal, 2026-12-02)

- **Front speakers (either side of the screen):** each strip is ~45-50 mm of wood next to a ~360 wide 15.6" panel
  (recheck once the touchscreen is chosen), so the speaker is at most ~40-45 wide, 20-25 deep.
  - Boxed (enclosed) modules, not bare drivers (a bare driver needs a sealed back box).
  - Flat front with mounting ears, so the cone sits 1-2 behind the thin grille on a foam gasket (6f grille notes).
  - Pick by cone area: in a 40-45 strip a rectangular / oval module (~40 x 70 to 40 x 100, long side vertical)
    has about twice the area of a round one. Round is as good or better for the same area. If the strips end up
    55-60 wide, a round 50 boxed full-range is just as good.
  - Or 2 round ~40 per side, centres close together (vertical comb filtering otherwise), same model, same polarity.
  - Sensitivity >= ~82-85 dB/W/m when listed; JST PH2.0 or bare leads; note the wire exit side.
- **Impedance vs amp** (power ~ V^2 / R):
  - 5 V PAM8403: 4 ohm loads (~3 W per side). One 4 ohm 3-5 W speaker per side, or 2 x 8 ohm in parallel per side.
    One 8 ohm per side gives only ~1.5 W. Never 2 x 4 ohm in parallel (2 ohm).
  - 12 V TPA3110/3116 class from the SFX PSU: 8-10 W per side; 4 or 8 ohm speakers rated ~10 W.
- **Bass (2.1, optional, decide later):** a 3" (~80) or 4" (~100) woofer, 4 ohm, 15-25 W, with published specs
  (Dayton Audio, Tang Band, Peerless class), in its own sealed box (~1 L for 3", 1.5-2.5 L for 4", glued airtight,
  polyfill). The cabinet can't be the box (vents and fans leak).
  - Firing down through the bottom panel: hidden, and the table adds bass (boundary gain). Needs taller feet
    (~15-20) for the gap. Firing out the back is the alternative.
  - Amp: a 12 V 2.1 board (TPA3116 2.1 class, bass crossover + woofer level) from the SFX PSU, instead of the PAM8403;
    the front speakers can then be one 8 ohm per side.
  - Rattles: 5 mm panels, cleats and loose cables buzz; stiffen big panels, tie cables down, keep the woofer level moderate.
  - **Layout: reserve a ~10 x 10 x 15 cm block on the floor (with the matching bottom-panel opening) for a 4" box**,
    checked against the ITX board, GPU, SFX PSU and fans, even if the woofer comes later.
- Before buying: listen to GK2000 (PAM8403 + 3 W / 4 ohm boxed pair). If that is enough, same class for GK3000 in
  the largest size the strips take.

## 6l. Controls revised (user, 2026-12-07)

GK3000 only; GK2000 keeps the PinSim as it is.
- **4-button diamond** instead of the 6-button arc (user: clearer, like a gamepad). It loses only the 6-button fighting
  layout (Street Fighter, Darkstalkers, Capcom vs. SNK 2), and those still play with the shoulders as the extra attacks.
  Label or colour the buttons like a pad.
- **Shoulder buttons:** the pad's L/R plus L2/R2 for PS1 and the GameCube triggers. They double as **pinball flippers**
  for the occasional pinball game (user, 2026-12-07), so one pair sits in the side panels, where pinball flippers are
  (the PinSim's position), pressed with the index or middle fingers while holding the cabinet's sides. Which pair goes
  there (L/R or L2/R2) is a mapping choice; the other pair goes on the front edge or as a second button per side.
  Decide by mock-up. Pinball extras without more buttons: launch on a face button or the stick pulled down, nudge on
  the analog stick.
- **Analog main stick** with the same arcade shape (ball or oval top), so N64, analog PS1 games and GameCube steering
  work without an extra pad. Known product: Ultimarc UltraStik 360 (~$59 in 2026, contactless, software-switchable 4/8-way
  or analog, optional restrictor plates). It is its own USB device; free USB ports are no issue (user, 2026-12-07:
  the ITX board has plenty), so it is the default choice. Games would see the stick and the button encoder as two
  controllers: merge them into one virtual pad in software (InputPlumber / evsieve), part of the software setup.
  Alternative if that proves fiddly: one encoder board for everything (Raspberry Pi Pico + GP2040-CE analog input) with
  a stick that has raw analog (Hall) outputs. Check the stick's depth below the panel when buying (August 2027).
- **Second stick: a second full-size analog arcade stick on the right (proposal, user idea 2026-12-07)**, so it also
  serves a second player. Layout left to right: left stick, start/select (+ menu), 4-button diamond, right stick.
  - One player: left hand on the left stick, right hand on the diamond; the right stick is the camera / C-stick
    (GameCube, 3D Steam games, PS1 dual-analog games such as Ape Escape).
  - Two players (split screen or shared screen, games that need a stick plus 1-2 buttons): player 1 = left stick +
    start/select as buttons, player 2 = right stick + the diamond. Each player's stick is on the outside, the buttons
    inside. Examples: Kirby Air Ride (stick + A), Mario Kart 64 / Double Dash (accelerate + item), Mario Party
    minigames, Bomberman, Super Monkey Ball party games, Overcooked-style Steam games.
  - Software: an InputPlumber profile per mode (one combined pad, or two pads), chosen per game from ES-DE or by a
    hotkey.
  - Check by mock-up: two kids side by side at the panel width, and where the trackball goes (it stays for
    mouse-driven PC games such as Tiny Glade).
- Start/select (and a menu/hotkey button) stay away from the action buttons.
- **Lesson from GK2000 (user, 2026-12-17): aim for a more natural layout.** On the PinSim the side flippers can't be
  pressed without letting go of the stick or the face buttons, and fitting L/R into its 3 x 2 grid (L Y R over X A B,
  on trial) is a compromise either way. So on GK3000 every button that games hold or press often sits under a finger at
  rest: the diamond plus L/R (SNES, GBA and ES-DE's system switch use them a lot) within reach of the right hand's
  fingers without moving the hand. The side buttons only take what is rarely pressed mid-action (L2/R2 for most
  retro games, and the pinball flippers, where both hands are on the sides anyway). Try candidates on a 1:1 paper
  template on the PinSim panel before modelling.
- **Screen labels on the buttons (candidate, user idea 2026-12-17):** a tiny screen in each button showing the current
  game's label (monochrome is enough), so per-game layouts (RetroArch remaps, Xbox vs SNES letters) always match
  what's printed. Market check 2026-12-17: no arcade-size display button exists. NKK SmartSwitch/SmartDisplay (~15 mm
  square, 64 x 32 / 36 x 24 LCD ~$50, 96 x 64 OLED ~$89 each) and RJS-SLC (16 mm square, 0.42" 72 x 40 OLED) are
  small industrial keys without an arcade feel. Screens that fit a 24 mm cap: Waveshare 0.71" round IPS (160 x 160,
  GC9D01, SPI, 18 x 18 visible, board 20 x 22), or 0.66" / 0.96" monochrome OLEDs. Electronics are easy (one Pico 2
  drives 8-10 SPI screens with one CS each; the PC sends label sets on ES-DE's game-start event). The hard part is
  a screen on a part that moves ~4 mm per press, millions of times:
  1. screen rides in the plunger, its module board fixed in it, wired with **high-flex (drag-chain) cable** in a
     loose U loop, clamped at both ends so that only the free cable bends, never the module's FPC or the solder
     joints. Chain cable is rated for millions of cycles at ~10x its diameter; a 4 mm stroke over a 60-80 mm loop
     strains it far less. An I2C OLED needs 4 wires, an SPI screen 7-8;
  2. **screen fixed under a solid clear acrylic plunger**, microswitch pressed from the side: nothing moving is
     wired. Unknowns: viewing angle and reflections off the rod's walls;
  3. screen beside each button under a clear window (most robust, but the label is no longer on the button).
  **First step:** prototype one button with option 1 and one with option 2 (0.71" round modules, Pico, a scrap of
  chain cable, ~25 mm polished acrylic rod, printed housings; ~$30) and compare the image and the feel before
  committing the panel to either. Not for GK2000 (30 mm PinSim holes, stock buttons: it keeps the
  vinyl labels).

## 6e. Engraving art direction (reference, 2026-11-24)

Laser-engraved artwork instead of vinyl; generated in `gk2000/panel_art.py` (`Style.TRON` / `Style.NOUVEAU`), drawn by `concept_render.py` (`panel_art=` key). The user shared a reference image for future work: `gk2000/references/engraving-nouveau-ginkgo.webp` (third-party image, kept out of the repository). What it shows:
- **Art nouveau, with ginkgo leaves** (fan-shaped) as the main motif, plus flowing scroll/whiplash vines with small leaves.
- **Engraving on every visible face**, not just the control panel:
  - the screen face as a framing border around the screen and grilles, with a ginkgo fan at top centre and one pointing down at the bottom centre;
  - the control panel as a large looping outline enclosing all controls, with ginkgo fans tucked beside the stick, the ball and the buttons, and one at the front centre between the click buttons;
  - the front face as leafy branches either side of the coin badge;
  - the side panels as vines along the slope and front edges.
- Shaded, filled engraving (darker in the recesses), not just thin lines.
- Warm cherry/maple-toned wood, darker joint edges.
Keep motifs within each panel (artwork can't run continuously across finger joints).

Second reference (shared in chat, not saved to disk): same layout and ginkgo/vine motifs, but on **dark walnut-stained wood with light engraving** (the laser cuts through the dark surface to light wood, reading as gold/tan). The engraving is limited to the screen-face border, the control panel and the side panels; the front face is plain apart from the coin badge, whose inner panel is light. Technique: seal, stain dark, engrave, then clear finish (hardwax oil). Test on scrap: if the stain soaks in too deep the lines come out muddy.

## 7. Open questions for the user (ask first)

- Which screen exactly (size, panel + driver board or portable monitor)? Exact dims, mounting holes, connector positions.
- Which mini PC was bought? Exact dimensions and port locations (power, HDMI, USB, power button).
- Joystick model and mounting hole pattern; button brand/sizes (snap-in vs screw-in, hole diameter, max panel thickness).
- Which Glowforge model (Basic/Plus/Pro/Aura), passthrough available, Premium subscription (affects DXF import)? Available sheet material and thickness, measured kerf.
- 3D printer build volume and preferred filament.
- Speakers: separate speakers + amp, or screen audio?
- Desired overall footprint / max height on the table? Any aesthetic preference (classic bartop silhouette, colors, artwork/vinyl on sides)?
- Should the design anticipate a second identical cabinet (just reuse the same files) or any variant?
