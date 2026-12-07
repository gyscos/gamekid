FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Screen stack of the build B screen + PC unit (see build-b-spec.md):
 *  - P13 screen retainer frame (printed): pocket around the bare LCD, back lip pressing the panel,
 *    ribbon notch in the bottom edge, backlight lead slot in the right wall (the frame is a closed ring);
 *  - P14 driver board mount (printed): H-shaped base on the back of W1 (rails, crossbar, top bar), standoffs for the driver board
 *    and the OSD keypad board. The driver board's components face the back (its solder side towards W1): that is how
 *    the panel's ribbon reaches TTL OUT without a twist (one U-turn: back through W1's slot, under the board's bottom
 *    edge, up into TTL OUT on its back face), as tested on the bench (user, 2026-12-01);
 *  - W1 carrier plate (1/4 in plywood, 5.16 mm, laser-cut): a narrow plate over P13 that presses it; screwed into two short
 *    hardwood cleats glued to the back of U4, one each side of P13 (in the gaps to the P4 speaker mounts);
 *  - optional reference bodies: LCD panel, driver board, OSD keypad (not made).
 *
 * Clamp: face board back -> foam -> LCD -> P13 back lip. P13 sits between the face board back and W1.
 *
 * Everything is built in the screen-face frame (u, v, n), stored as the right-handed local frame
 * (x = u, y = v, z = -n), then moved to the world/unit frame with a single transform:
 *   P(u, v, n) = C + u * X + v * (0, sin(tilt), cos(tilt)) + n * (0, cos(tilt), -sin(tilt)),
 * where C = (0, 0, face bottom Z) is the lower outer edge of the screen face.
 * All numbers inside the build functions are millimetres.
 * Print orientation: P13 on its back face (W1 side), P14 on its face against W1; both print with n vertical, so their
 * vertical edges (local z) are rounded and their insert pockets get a lead-in chamfer at the mouth.
 */

/** mm: the driver board's solder side (pins, facing W1) keeps this much clearance to the P14 rails. */
const BOARD_SOLDER_CLEARANCE_MM = 1;
/** mm: the panel ribbon and TTL OUT stay within this distance above the driver board's bottom edge (P14 crossbar keep-out). */
const RIBBON_ZONE_MM = 12;
/**
 * Driver board (PCB800099-style, measured from the user's photo 2026-12-01): mounting hole centres (mm) from its
 * bottom-left corner, seen from the front of the unit, i.e. on its solder side (components face the back; u right,
 * v up; HDMI / DC / VGA on the top edge, TTL OUT on the bottom edge). Order: bottom left, bottom right, top right,
 * top left.
 */
const BOARD_HOLES_MM = [[10.7, 1.9], [87.5, 1.9], [86.9, 62.4], [1.8, 62.4]];
/** mm: TTL OUT (the 50-pin FPC socket on the board's bottom edge, back face) centre from the board's left edge (same view). */
const TTL_OUT_U_MM = 54.8;
/** mm: TTL OUT may sit this far off the panel ribbon's centre line before the feature warns. */
const TTL_ALIGN_TOL_MM = 1;
/** mm: smallest upper P14 window worth keeping (else close it). */
const MIN_WINDOW_MM = 5;
/** mm: panel ribbon length budget: TTL OUT's mouth off the board face, two 90 deg bends, insertion, slack. */
const TTL_MOUTH_OFFSET_MM = 1.5;
const RIBBON_BENDS_MM = 6;
const RIBBON_INSERTION_MM = 4;
const RIBBON_SLACK_MM = 3;
/** mm: the backlight lead slot runs this far below the lead exit. */
const LEAD_SLOT_MARGIN_MM = 3;
/** mm: plywood kept between W1's backlight plug hole and the P13 bolt holes. */
const LEAD_MIN_WOOD_MM = 3;
/** Overshoot of cutting tools past the faces they cut through, so no faces are coplanar. */
const CUT_OVERSHOOT_MM = 0.5;
/** Minimum printed wall (spec FDM rule). */
const MIN_WALL_MM = 2.4;
/** Minimum printed wall around a heat-set insert (spec). */
const MIN_INSERT_WALL_MM = 1.6;
/** Solid material left beyond the bottom of an insert hole. */
const INSERT_FLOOR_MM = 2;
/** Usable Voron 2.4 bed (350 x 350) minus a margin for the brim / skirt. */
const BED_USABLE_MM = 340;
/** Outer corner radius of the printed parts. */
const PRINT_CORNER_R_MM = 3;
/** Corner relief hole diameter in the LCD pocket (room for the panel's sharp corners). */
const POCKET_RELIEF_D_MM = 2;
/** Minimum gap (u) between a W1 carrier pad (on P4's arms) and P13 or the P4 plate. */
const MIN_CLEAT_GAP_MM = 1.5;
/** Minimum distance from a W1 carrier bolt to the v ends of its carrier support (P4 arm pads: their radius). */
const MIN_SCREW_END_MM = 6;
/** Minimum M3 thread engaged in a P4 carrier arm insert (the insert length). */
const MIN_SCREW_ENGAGEMENT_MM = 4;
/** Minimum gap between a carrier bolt tip and U4's back face / the insert pocket bottom. */
const MIN_SCREW_TIP_GAP_MM = 1;
/** Depth of the 45 deg lead-in chamfer at the mouth of every heat-set insert pocket. */
const INSERT_LEAD_IN_MM = 0.4;
/** Vertical direction of P13 and P14 in print, in the local frame (along n). */
const PRINT_VERTICAL = vector(0, 0, 1);
/** Fillet radius on the vertical edges (in print) of the printed parts. */
const EDGE_ROUND_R_MM = 1;
/** Fillet radius on vertical edges beside a small cylindrical face (radius under SMALL_FEATURE_R_MM). */
const EDGE_ROUND_SMALL_R_MM = 0.5;
const SMALL_FEATURE_R_MM = 2;
/** Vertical edges shorter than this stay sharp. */
const EDGE_ROUND_MIN_LENGTH_MM = 1;

const PART_P13 = "P13 Screen retainer frame";
const PART_P14 = "P14 Driver board mount";
const PART_W1 = "W1 Carrier plate";
/** mm: radius of W1's outer corners (laser-cut; nothing for a cable to catch on). Same as w1_svg.py. */
const W1_CORNER_R_MM = 6;
const REF_LCD = "REF LCD panel";
const REF_BOARD = "REF Driver board";
const REF_KEYPAD = "REF OSD keypad";

/** Axis-aligned rectangle in the (u, v) plane, mm. */
function rect(u0 is number, u1 is number, v0 is number, v1 is number) returns map
{
    return { "u0" : u0, "u1" : u1, "v0" : v0, "v1" : v1 };
}

function centredRect(u is number, v is number, w is number, h is number) returns map
{
    return rect(u - w / 2, u + w / 2, v - h / 2, v + h / 2);
}

/** Rectangle grown by d on every side (shrunk if d < 0). */
function grow(r is map, d is number) returns map
{
    return rect(r.u0 - d, r.u1 + d, r.v0 - d, r.v1 + d);
}

function overlaps(a is map, b is map) returns boolean
{
    return a.u0 < b.u1 && b.u0 < a.u1 && a.v0 < b.v1 && b.v0 < a.v1;
}

/** Local-frame point of screen-face coordinates (u, v, n), mm. */
function facePoint(u is number, v is number, n is number) returns Vector
{
    return vector(u, v, -n) * millimeter;
}

/** Block over rectangle r between depths n0 and n1. */
function addBlock(context is Context, id is Id, r is map, n0 is number, n1 is number)
{
    fCuboid(context, id, { "corner1" : facePoint(r.u0, r.v0, n0), "corner2" : facePoint(r.u1, r.v1, n1) });
}

/** Cylinder of diameter d along n at (u, v), between depths n0 and n1. */
function addRod(context is Context, id is Id, u is number, v is number, d is number, n0 is number, n1 is number)
{
    fCylinder(context, id, {
                "bottomCenter" : facePoint(u, v, n0),
                "topCenter" : facePoint(u, v, n1),
                "radius" : d / 2 * millimeter
            });
}

/**
 * Heat-set insert pocket of diameter d at (u, v), from its mouth at depth nMouth to its bottom at nBottom (either way
 * along n), with a 45 deg lead-in chamfer INSERT_LEAD_IN_MM deep at the mouth; the cutters (bodies under id)
 * overshoot the mouth by CUT_OVERSHOOT_MM.
 */
function addInsertPocket(context is Context, id is Id, u is number, v is number, d is number, nMouth is number, nBottom is number)
{
    const inward = nBottom > nMouth ? 1 : -1;
    const nOutside = nMouth - inward * CUT_OVERSHOOT_MM;
    addRod(context, id + "bore", u, v, d, nOutside, nBottom);
    fCone(context, id + "leadIn", {
                "bottomCenter" : facePoint(u, v, nOutside),
                "topCenter" : facePoint(u, v, nMouth + inward * INSERT_LEAD_IN_MM),
                "bottomRadius" : (d / 2 + INSERT_LEAD_IN_MM + CUT_OVERSHOOT_MM) * millimeter,
                "topRadius" : d / 2 * millimeter
            });
}

/** Block over r with its corners rounded to radius; creates several overlapping bodies under id. */
function addRoundedBlock(context is Context, id is Id, r is map, radius is number, n0 is number, n1 is number)
{
    if (radius <= 0)
    {
        addBlock(context, id + "core", r, n0, n1);
        return;
    }
    if (2 * radius >= min(r.u1 - r.u0, r.v1 - r.v0))
        throw regenError("Corner radius " ~ radius ~ " mm too large for a " ~ (r.u1 - r.u0) ~ " x " ~ (r.v1 - r.v0) ~ " mm rectangle");
    addBlock(context, id + "alongU", rect(r.u0, r.u1, r.v0 + radius, r.v1 - radius), n0, n1);
    addBlock(context, id + "alongV", rect(r.u0 + radius, r.u1 - radius, r.v0, r.v1), n0, n1);
    const corners = [[r.u0 + radius, r.v0 + radius], [r.u1 - radius, r.v0 + radius],
            [r.u1 - radius, r.v1 - radius], [r.u0 + radius, r.v1 - radius]];
    for (var i = 0; i < size(corners); i += 1)
        addRod(context, id + ("corner" ~ i), corners[i][0], corners[i][1], 2 * radius, n0, n1);
}

/** Unites every body created under solidId; returns the query of the result. */
function uniteSolid(context is Context, id is Id, solidId is Id) returns Query
{
    const solidQ = qCreatedBy(solidId, EntityType.BODY);
    if (size(evaluateQuery(context, solidQ)) > 1)
        opBoolean(context, id, { "tools" : solidQ, "operationType" : BooleanOperationType.UNION });
    return solidQ;
}

/** Subtracts every body created under cutId from target. */
function cutSolid(context is Context, id is Id, target is Query, cutId is Id)
{
    opBoolean(context, id, {
                "targets" : target,
                "tools" : qCreatedBy(cutId, EntityType.BODY),
                "operationType" : BooleanOperationType.SUBTRACTION
            });
}

/** Whether one of the faces along edge is a cylinder narrower than SMALL_FEATURE_R_MM. */
function isBesideSmallCylinder(context is Context, edge is Query) returns boolean
{
    for (var face in evaluateQuery(context, qAdjacent(edge, AdjacencyType.EDGE, EntityType.FACE)))
    {
        const surface = evSurfaceDefinition(context, { "face" : face });
        if (surface is Cylinder && surface.radius < SMALL_FEATURE_R_MM * millimeter)
            return true;
    }
    return false;
}

/** The edges of `edges` passing through any of the points. */
function edgesThrough(edges is Query, points is array) returns Query
{
    return qUnion(mapArray(points, function(p)
            {
                return qContainsPoint(edges, p);
            }));
}

/**
 * Fillets the sharp straight edges of body running along axis (its vertical edges in print): EDGE_ROUND_R_MM, or
 * EDGE_ROUND_SMALL_R_MM beside a small cylindrical face. Tangent seams and edges shorter than
 * EDGE_ROUND_MIN_LENGTH_MM are left alone. Each radius is applied in one operation when Onshape accepts it,
 * otherwise edge by edge, skipping the edges that fail.
 * Returns the edge counts { "rounded", "tooShort", "failed" }.
 */
function roundEdgesAlong(context is Context, id is Id, body is Query, axis is Vector) returns map
{
    const alongAxis = qParallelEdges(qOwnedByBody(body, EntityType.EDGE), axis);
    const radii = [EDGE_ROUND_R_MM, EDGE_ROUND_SMALL_R_MM];
    var points = [[], []]; // edge midpoints, per radius
    var tooShort = 0;
    for (var edge in evaluateQuery(context, alongAxis))
    {
        const convexity = evEdgeConvexity(context, { "edge" : edge });
        if (convexity != EdgeConvexityType.CONVEX && convexity != EdgeConvexityType.CONCAVE)
            continue;
        if (evLength(context, { "entities" : edge }) < EDGE_ROUND_MIN_LENGTH_MM * millimeter)
        {
            tooShort += 1;
            continue;
        }
        const group = isBesideSmallCylinder(context, edge) ? 1 : 0;
        points[group] = append(points[group], evEdgeTangentLine(context, { "edge" : edge, "parameter" : 0.5 }).origin);
    }
    var rounded = 0;
    var failed = 0;
    for (var k = 0; k < size(radii); k += 1)
    {
        if (size(points[k]) == 0)
            continue;
        var isGrouped = false;
        try silent
        {
            opFillet(context, id + ("group" ~ k), { "entities" : edgesThrough(alongAxis, points[k]), "radius" : radii[k] * millimeter });
            isGrouped = true;
        }
        if (isGrouped)
        {
            rounded += size(points[k]);
            continue;
        }
        for (var i = 0; i < size(points[k]); i += 1)
        {
            var isDone = false;
            try silent
            {
                opFillet(context, id + ("edge" ~ k ~ "_" ~ i), { "entities" : edgesThrough(alongAxis, [points[k][i]]),
                            "radius" : radii[k] * millimeter });
                isDone = true;
            }
            if (isDone)
                rounded += 1;
            else
                failed += 1;
        }
    }
    return { "rounded" : rounded, "tooShort" : tooShort, "failed" : failed };
}

function nameBody(context is Context, bodies is Query, name is string)
{
    setProperty(context, { "entities" : bodies, "propertyType" : PropertyType.NAME, "value" : name });
}

/** Layout shared by the parts: depths, rectangles and hole positions, mm. */
function stackLayout(def is map) returns map
{
    const mm = millimeter;
    var s = {};
    // Depths along n
    s.nFace = def.faceT / mm; // face board back = P13 front
    s.nW1 = s.nFace + def.frameT / mm; // P13 back = W1 front
    s.nW1Back = s.nW1 + def.plateT / mm;
    s.nPanelFront = s.nFace + (def.foamT - def.foamCrush) / mm; // clamped position
    s.nPanelBack = s.nPanelFront + def.panelT / mm;

    // P13
    const clearance = def.pocketClearance / mm;
    s.panel = centredRect(def.panelU / mm, def.panelV / mm, def.panelW / mm, def.panelH / mm);
    s.pocket = grow(s.panel, clearance / 2);
    const wall = def.wallW / mm;
    s.frame = rect(s.pocket.u0 - wall, s.pocket.u1 + wall, s.pocket.v0 - wall, s.pocket.v1 + def.topWallW / mm);
    s.lipOpening = grow(s.pocket, -def.lipW / mm);
    const ribbonHalf = def.ribbonW / mm / 2 + def.ribbonClearance / mm;
    s.ribbonNotch = rect(def.ribbonU / mm - ribbonHalf, def.ribbonU / mm + ribbonHalf,
            s.pocket.v0 - def.bendRoom / mm, s.lipOpening.v0 + CUT_OVERSHOOT_MM);
    // Backlight lead: it leaves the panel's right edge (seen from the front) at its back face, at leadExitV, and goes
    // straight back. A slot in the right wall's inner face (the frame stays a closed ring) takes it from there up to
    // a hole in W1 that passes its 2-pin plug.
    s.leadHole = [s.pocket.u1 + def.leadSlotDepth / mm / 2 - 0.5, def.leadHoleV / mm];
    s.leadSlot = rect(s.pocket.u1 - 1, s.pocket.u1 + def.leadSlotDepth / mm,
            min(def.leadExitV / mm, s.leadHole[1]) - LEAD_SLOT_MARGIN_MM, max(def.leadExitV / mm, s.leadHole[1]) + def.leadHoleD / mm / 2);
    const boltDv = def.p4BoltDv / mm;
    const wallMidL = (s.frame.u0 + s.pocket.u0) / 2;
    const wallMidR = (s.frame.u1 + s.pocket.u1) / 2;
    s.p4Bolts = [[wallMidL, def.panelV / mm - boltDv], [wallMidR, def.panelV / mm - boltDv],
            [wallMidL, def.panelV / mm + boltDv], [wallMidR, def.panelV / mm + boltDv]];

    // W1: its ends flush with the carrier cleats' outer faces
    const unitW = def.unitW / mm;
    const cleatU = def.carrierCleatU / mm;
    const cleatHalf = def.carrierCleatWidth / mm / 2;
    s.cleatL = rect(cleatU - cleatHalf, cleatU + cleatHalf, def.carrierCleatV0 / mm, def.carrierCleatV1 / mm);
    s.cleatR = rect(unitW - cleatU - cleatHalf, unitW - cleatU + cleatHalf, def.carrierCleatV0 / mm, def.carrierCleatV1 / mm);
    s.plate = rect(cleatU - cleatHalf, unitW - cleatU + cleatHalf, def.w1V0 / mm, def.w1V1 / mm);
    const mountHalf = def.speakerMountW / mm / 2;
    s.mountL = rect(def.speakerLU / mm - mountHalf, def.speakerLU / mm + mountHalf, s.plate.v0, s.plate.v1);
    s.mountR = rect(def.speakerRU / mm - mountHalf, def.speakerRU / mm + mountHalf, s.plate.v0, s.plate.v1);
    s.cutR = def.cutR / mm;
    // I/O notch: open past the plate edges it reaches, so only its inner corners are rounded
    const pastEdge = s.cutR + CUT_OVERSHOOT_MM;
    s.ioNotch = rect(def.ioU0 / mm <= s.plate.u0 ? s.plate.u0 - pastEdge : def.ioU0 / mm,
            def.ioU1 / mm >= s.plate.u1 ? s.plate.u1 + pastEdge : def.ioU1 / mm,
            s.plate.v0 - pastEdge, def.ioV / mm);
    s.ribbonSlot = rect(def.ribbonU / mm - def.slotW / mm / 2, def.ribbonU / mm + def.slotW / mm / 2, def.slotV0 / mm, def.slotV1 / mm);
    const screwV0 = def.carrierScrewV0 / mm;
    const screwV1 = def.carrierScrewV1 / mm;
    s.cleatScrews = [[cleatU, screwV0], [unitW - cleatU, screwV0], [cleatU, screwV1], [unitW - cleatU, screwV1]];
    s.nScrewTip = s.nW1Back - def.carrierScrewLength / mm;

    // P14 (the driver board's components face +n, its solder side towards W1; the keypad's buttons face +n)
    s.nBaseBack = s.nW1Back + def.baseT / mm;
    s.nBoard = s.nBaseBack + def.standoffH / mm; // board underside
    s.board = rect(def.boardU / mm - def.boardW / mm / 2, def.boardU / mm + def.boardW / mm / 2,
            def.boardV0 / mm, def.boardV0 / mm + def.boardH / mm);
    s.boardHoles = [];
    for (var h in BOARD_HOLES_MM)
        s.boardHoles = append(s.boardHoles, [s.board.u0 + h[0], s.board.v0 + h[1]]);
    // The keypad stands on end right of the board, turned 180 deg so its plug side faces the board's keypad socket
    // (on the board's right edge). The board's left side stays free for the backlight plug, which enters the socket at
    // the board's bottom-left corner from the left; the HDMI and DC plugs on the top edge have the space above.
    s.keypad = rect(s.board.u1 + def.keypadGap / mm, s.board.u1 + def.keypadGap / mm + def.keypadH / mm,
            s.board.v0, s.board.v0 + def.keypadW / mm);
    const margin = def.baseMargin / mm;
    s.baseBoard = rect(s.board.u0 - margin, s.board.u1 + margin, s.board.v0 - margin, s.board.v1 + margin);
    // Openings between the two rails, split by a crossbar at the board's mid-height (an H with the top bar, which is as
    // wide as the rails). The lower one is open at the bottom: the ribbon comes up through it into TTL OUT.
    // The windows also stop short of every board standoff, so each one stands on the base.
    const midU = (s.board.u0 + s.board.u1) / 2;
    var windowU0 = s.board.u0 + def.railW / mm;
    var windowU1 = s.board.u1 - def.railW / mm;
    for (var h in s.boardHoles)
    {
        if (h[0] < midU)
            windowU0 = max(windowU0, h[0] + def.standoffD / mm / 2);
        else
            windowU1 = min(windowU1, h[0] - def.standoffD / mm / 2);
    }
    // The keypad strip spans the whole right rail, so the rail block's rounded corners fall inside it (no cusp at the joint).
    s.baseKeypad = rect(windowU1, s.keypad.u1 + margin, s.keypad.v0 - margin, s.keypad.v1 + margin);
    s.base = rect(s.baseBoard.u0, s.baseKeypad.u1, min(s.baseBoard.v0, s.baseKeypad.v0), max(s.baseBoard.v1, s.baseKeypad.v1));
    const boardMidV = (s.board.v0 + s.board.v1) / 2;
    const crossbarHalf = def.crossbarW / mm / 2;
    s.crossbar = rect(windowU0, windowU1, boardMidV - crossbarHalf, boardMidV + crossbarHalf);
    s.baseWindows = [rect(windowU0, windowU1, s.baseBoard.v0 - CUT_OVERSHOOT_MM, s.crossbar.v0),
            rect(windowU0, windowU1, s.crossbar.v1, s.board.v1 - def.railW / mm)];
    const keypadHoleU = s.keypad.u1 - def.keypadHoleU / mm;
    s.keypadHoles = [[keypadHoleU, s.keypad.v0 + def.keypadHoleV0 / mm], [keypadHoleU, s.keypad.v0 + def.keypadHoleV1 / mm]];
    // W1 bolts: into a second insert at the W1 end of the 4 outermost standoffs (both keypad ones, the board's left
    // pair), so they span the whole part and the board / keypad screws bear straight on them.
    s.p5Bolts = [s.keypadHoles[0], s.keypadHoles[1], s.boardHoles[0], s.boardHoles[3]];
    return s;
}

/** Interface and printability checks; returns the problems found (empty if none). */
function stackProblems(def is map, s is map) returns array
{
    const mm = millimeter;
    var problems = [];
    const gaps = [s.frame.u0 - s.cleatL.u1, s.cleatR.u0 - s.frame.u1, s.cleatL.u0 - s.mountL.u1, s.mountR.u0 - s.cleatR.u1];
    if (min(gaps) < MIN_CLEAT_GAP_MM)
        problems = append(problems, "W1 carrier cleats closer than " ~ MIN_CLEAT_GAP_MM ~ " mm to P13 / P4 (gaps " ~ joinNumbers(gaps) ~ ")");
    if (overlaps(s.frame, s.ioNotch))
        problems = append(problems, "P13 enters the W1 I/O notch");
    // Backlight lead: W1 keeps >= LEAD_MIN_WOOD_MM of ply to the P13 bolt holes, P13 keeps an insert wall below the slot.
    const leadR = def.leadHoleD / mm / 2;
    for (var b in s.p4Bolts)
    {
        if (norm(vector(b[0] - s.leadHole[0], b[1] - s.leadHole[1])) - leadR - def.p4BoltHoleD / mm / 2 < LEAD_MIN_WOOD_MM)
            problems = append(problems, "the W1 backlight plug hole is closer than " ~ LEAD_MIN_WOOD_MM ~ " mm to a P13 bolt hole");
        const insertGap = max(abs(b[0] - (s.leadSlot.u0 + s.leadSlot.u1) / 2) - (s.leadSlot.u1 - s.leadSlot.u0) / 2,
                max(s.leadSlot.v0 - b[1], b[1] - s.leadSlot.v1)) - def.insertD / mm / 2;
        if (insertGap < MIN_INSERT_WALL_MM)
            problems = append(problems, "the backlight lead slot comes within " ~ MIN_INSERT_WALL_MM ~ " mm of a P13 insert");
    }
    if (s.leadSlot.u1 > s.frame.u1 - MIN_INSERT_WALL_MM)
        problems = append(problems, "the backlight lead slot cuts through P13's right wall");
    if (s.frame.u0 < s.plate.u0 || s.frame.u1 > s.plate.u1 || s.frame.v0 < s.plate.v0 || s.frame.v1 > s.plate.v1)
        problems = append(problems, "P13 reaches past W1 (not fully pressed)");
    if (s.cleatL.v0 < s.plate.v0 || s.cleatL.v1 > s.plate.v1)
        problems = append(problems, "the carrier cleats reach past W1");
    if (def.carrierScrewV0 < def.carrierCleatV0 + (MIN_SCREW_END_MM - 1e-6) * mm || def.carrierScrewV1 > def.carrierCleatV1 - (MIN_SCREW_END_MM - 1e-6) * mm)
        problems = append(problems, "a cleat screw is closer than " ~ MIN_SCREW_END_MM ~ " mm to a cleat end");
    if (s.nScrewTip < s.nFace + MIN_SCREW_TIP_GAP_MM)
        problems = append(problems, "carrier bolts too long: the tip comes within " ~ MIN_SCREW_TIP_GAP_MM ~ " mm of U4");
    if (s.nW1 - s.nScrewTip < MIN_SCREW_ENGAGEMENT_MM)
        problems = append(problems, "carrier bolts too short: under " ~ MIN_SCREW_ENGAGEMENT_MM ~ " mm in the P4 carrier arm inserts");
    if (s.nScrewTip < s.nW1 - def.insertDepth / mm + MIN_SCREW_TIP_GAP_MM)
        problems = append(problems, "carrier bolts too long: the tip comes within " ~ MIN_SCREW_TIP_GAP_MM ~ " mm of the insert pocket bottom");
    if (s.nW1 - s.nPanelBack < MIN_WALL_MM)
        problems = append(problems, "P13 back lip thinner than " ~ MIN_WALL_MM ~ " mm");
    if ((def.wallW - def.insertD) / mm / 2 < MIN_INSERT_WALL_MM)
        problems = append(problems, "P13 wall too thin around the inserts");
    if ((def.standoffD - def.insertD) / mm / 2 < MIN_INSERT_WALL_MM)
        problems = append(problems, "P14 standoff wall too thin around the inserts");
    if (s.ribbonNotch.v0 - s.frame.v0 < MIN_WALL_MM)
        problems = append(problems, "P13 strip below the ribbon notch thinner than " ~ MIN_WALL_MM ~ " mm");
    if (s.frame.u1 - s.frame.u0 > BED_USABLE_MM || s.frame.v1 - s.frame.v0 > BED_USABLE_MM)
        problems = append(problems, "P13 does not fit the printer bed");
    if (s.ribbonNotch.u0 < s.ribbonSlot.u0 || s.ribbonNotch.u1 > s.ribbonSlot.u1 ||
        s.ribbonNotch.v0 < s.ribbonSlot.v0 || s.pocket.v0 > s.ribbonSlot.v1)
        problems = append(problems, "W1 ribbon slot does not cover the P13 ribbon notch");
    for (var p in s.cleatScrews)
    {
        if (overlaps(grow(s.ioNotch, def.cleatScrewHoleD / mm), rect(p[0], p[0], p[1], p[1])))
            problems = append(problems, "a cleat screw falls in the W1 I/O notch");
    }
    if (s.nBoard - s.nW1Back < 2 * def.insertDepth / mm + INSERT_FLOOR_MM)
        problems = append(problems, "P14 standoffs too short for an insert at each end");
    if (abs(s.board.u0 + TTL_OUT_U_MM - def.ribbonU / mm) > TTL_ALIGN_TOL_MM)
        problems = append(problems, "TTL OUT (u " ~ roundToPrecision(s.board.u0 + TTL_OUT_U_MM, 1) ~ ") is off the panel ribbon (u " ~
                    roundToPrecision(def.ribbonU / mm, 1) ~ "): set boardU to " ~ roundToPrecision(def.ribbonU / mm - TTL_OUT_U_MM + def.boardW / mm / 2, 1));
    if (s.baseWindows[0].u1 - s.baseWindows[0].u0 < MIN_WINDOW_MM)
        problems = append(problems, "the board standoffs leave under " ~ MIN_WINDOW_MM ~ " mm of the P14 windows");
    // The driver board faces W1: its tallest part must clear the P14 rails (and so W1 in the window).
    if (s.nBoard - def.boardSolderH / mm < s.nBaseBack + BOARD_SOLDER_CLEARANCE_MM - 1e-9)
        problems = append(problems, "the driver board's solder side comes within " ~ BOARD_SOLDER_CLEARANCE_MM ~ " mm of the P14 rails: raise the standoffs");
    // Panel ribbon: out of the panel edge, back through W1's slot, then up into TTL OUT on the board's bottom edge.
    const panelMidN = (s.nPanelFront + s.nPanelBack) / 2;
    const ribbonPath = (s.nBoard + def.boardT / mm + TTL_MOUTH_OFFSET_MM - panelMidN) + RIBBON_BENDS_MM + (s.board.v0 - s.panel.v0) + RIBBON_INSERTION_MM;
    if (ribbonPath > def.ribbonLength / mm - RIBBON_SLACK_MM)
        problems = append(problems, "the panel ribbon needs about " ~ roundToPrecision(ribbonPath, 1) ~ " mm to reach TTL OUT (has " ~ def.ribbonLength / mm ~ ")");
    if (overlaps(s.base, s.ribbonSlot) && !(s.ribbonSlot.u0 >= s.baseWindows[0].u0 && s.ribbonSlot.u1 <= s.baseWindows[0].u1))
        problems = append(problems, "P14 base covers the W1 ribbon slot");
    if (s.crossbar.v0 < max(s.board.v0 + RIBBON_ZONE_MM, s.ribbonSlot.v1))
        problems = append(problems, "the P14 crossbar comes within " ~ RIBBON_ZONE_MM ~ " mm of the board's bottom edge (ribbon, TTL OUT)");
    if (s.baseWindows[1].v1 - s.baseWindows[1].v0 < MIN_WINDOW_MM)
        problems = append(problems, "the P14 crossbar leaves under " ~ MIN_WINDOW_MM ~ " mm of the upper window: narrow it or the rails");
    if (!(s.base.u0 >= s.plate.u0 && s.base.u1 <= s.plate.u1 && s.base.v0 >= s.plate.v0 && s.base.v1 <= s.plate.v1))
        problems = append(problems, "P14 base reaches past W1");
    return problems;
}

function buildP4(context is Context, id is Id, def is map, s is map) returns Query
{
    const mm = millimeter;
    addRoundedBlock(context, id + "solid", s.frame, PRINT_CORNER_R_MM, s.nFace, s.nW1);
    const p4 = uniteSolid(context, id + "unite", id + "solid");

    const nFront = s.nFace - CUT_OVERSHOOT_MM;
    const nBack = s.nW1 + CUT_OVERSHOOT_MM;
    addBlock(context, id + "cut" + "pocket", s.pocket, nFront, s.nPanelBack);
    const reliefs = [[s.pocket.u0, s.pocket.v0], [s.pocket.u1, s.pocket.v0], [s.pocket.u1, s.pocket.v1], [s.pocket.u0, s.pocket.v1]];
    for (var i = 0; i < size(reliefs); i += 1)
        addRod(context, id + "cut" + ("relief" ~ i), reliefs[i][0], reliefs[i][1], POCKET_RELIEF_D_MM, nFront, s.nPanelBack);
    addBlock(context, id + "cut" + "lip", s.lipOpening, s.nPanelBack - CUT_OVERSHOOT_MM, nBack);
    addBlock(context, id + "cut" + "ribbon", s.ribbonNotch, nFront, nBack);
    addBlock(context, id + "cut" + "lead", s.leadSlot, nFront, nBack);
    for (var i = 0; i < size(s.p4Bolts); i += 1)
        addInsertPocket(context, id + "cut" + ("insert" ~ i), s.p4Bolts[i][0], s.p4Bolts[i][1], def.insertD / mm,
                s.nW1, s.nW1 - def.insertDepth / mm);
    cutSolid(context, id + "subtract", p4, id + "cut");
    nameBody(context, p4, PART_P13);
    return p4;
}

function buildW1(context is Context, id is Id, def is map, s is map) returns Query
{
    const mm = millimeter;
    addRoundedBlock(context, id + "solid", s.plate, W1_CORNER_R_MM, s.nW1, s.nW1Back);
    const w1 = uniteSolid(context, id + "unite", id + "solid");

    const nFront = s.nW1 - CUT_OVERSHOOT_MM;
    const nBack = s.nW1Back + CUT_OVERSHOOT_MM;
    if (overlaps(s.ioNotch, s.plate))
        addRoundedBlock(context, id + "cut" + "io", s.ioNotch, s.cutR, nFront, nBack);
    const slotR = min(s.cutR, (s.ribbonSlot.v1 - s.ribbonSlot.v0) / 2 - CUT_OVERSHOOT_MM);
    addRoundedBlock(context, id + "cut" + "ribbon", s.ribbonSlot, slotR, nFront, nBack);
    for (var i = 0; i < size(s.cleatScrews); i += 1)
        addRod(context, id + "cut" + ("cleat" ~ i), s.cleatScrews[i][0], s.cleatScrews[i][1], def.cleatScrewHoleD / mm, nFront, nBack);
    addRod(context, id + "cut" + "lead", s.leadHole[0], s.leadHole[1], def.leadHoleD / mm, nFront, nBack);
    // P13 bolts: oversize, so P13 can be shifted to centre the panel in the window before tightening
    for (var i = 0; i < size(s.p4Bolts); i += 1)
        addRod(context, id + "cut" + ("p4bolt" ~ i), s.p4Bolts[i][0], s.p4Bolts[i][1], def.p4BoltHoleD / mm, nFront, nBack);
    // P14 bolts: countersunk M3 from the front face (flush under P13 / the panel back)
    const csinkDepth = (def.csinkD - def.m3Clearance) / mm / 2; // 90 deg countersink
    for (var i = 0; i < size(s.p5Bolts); i += 1)
    {
        const p = s.p5Bolts[i];
        addRod(context, id + "cut" + ("p5bolt" ~ i), p[0], p[1], def.m3Clearance / mm, nFront, nBack);
        fCone(context, id + "cut" + ("p5csink" ~ i), {
                    "bottomCenter" : facePoint(p[0], p[1], s.nW1 - CUT_OVERSHOOT_MM),
                    "topCenter" : facePoint(p[0], p[1], s.nW1 + csinkDepth),
                    "bottomRadius" : (def.csinkD / mm / 2 + CUT_OVERSHOOT_MM) * mm,
                    "topRadius" : def.m3Clearance / 2
                });
    }
    cutSolid(context, id + "subtract", w1, id + "cut");
    // The I/O notch leaves two outer corners on the plate edges: round them like the plate's own corners.
    if (overlaps(s.ioNotch, s.plate))
    {
        const nMid = (s.nW1 + s.nW1Back) / 2;
        const corners = [facePoint(s.ioNotch.u1, s.plate.v0, nMid), facePoint(s.plate.u0, s.ioNotch.v1, nMid)];
        var edges = [];
        for (var c in corners)
            edges = append(edges, qContainsPoint(qOwnedByBody(w1, EntityType.EDGE), c));
        try silent
        {
            opFillet(context, id + "notchCorners", { "entities" : qUnion(edges), "radius" : W1_CORNER_R_MM * mm });
        }
        catch
        {
            reportFeatureWarning(context, id, "W1: the I/O notch corners could not be rounded");
        }
    }
    nameBody(context, w1, PART_W1);
    return w1;
}

function buildP5(context is Context, id is Id, def is map, s is map) returns Query
{
    const mm = millimeter;
    const standoffTop = s.nBoard;
    addRoundedBlock(context, id + "solid" + "base", s.baseBoard, PRINT_CORNER_R_MM, s.nW1Back, s.nBaseBack);
    addRoundedBlock(context, id + "solid" + "strip", s.baseKeypad, PRINT_CORNER_R_MM, s.nW1Back, s.nBaseBack);
    const standoffs = concatenateArrays([s.boardHoles, s.keypadHoles]);
    for (var i = 0; i < size(standoffs); i += 1)
        addRod(context, id + "solid" + ("standoff" ~ i), standoffs[i][0], standoffs[i][1], def.standoffD / mm, s.nW1Back, standoffTop);
    const p5 = uniteSolid(context, id + "unite", id + "solid");

    for (var i = 0; i < size(s.baseWindows); i += 1)
        addBlock(context, id + "cut" + ("window" ~ i), s.baseWindows[i], s.nW1Back - CUT_OVERSHOOT_MM, s.nBaseBack + CUT_OVERSHOOT_MM);
    // Board / keypad inserts open at the standoff tops; W1 bolt inserts open on the face against W1, in the same standoffs
    for (var i = 0; i < size(standoffs); i += 1)
        addInsertPocket(context, id + "cut" + ("standoffInsert" ~ i), standoffs[i][0], standoffs[i][1], def.insertD / mm,
                standoffTop, standoffTop - def.insertDepth / mm);
    for (var i = 0; i < size(s.p5Bolts); i += 1)
        addInsertPocket(context, id + "cut" + ("bossInsert" ~ i), s.p5Bolts[i][0], s.p5Bolts[i][1], def.insertD / mm,
                s.nW1Back, s.nW1Back + def.insertDepth / mm);
    cutSolid(context, id + "subtract", p5, id + "cut");
    nameBody(context, p5, PART_P14);
    return p5;
}

function buildReferences(context is Context, id is Id, def is map, s is map) returns Query
{
    const mm = millimeter;
    addBlock(context, id + "lcd", s.panel, s.nPanelFront, s.nPanelBack);
    nameBody(context, qCreatedBy(id + "lcd", EntityType.BODY), REF_LCD);
    addBlock(context, id + "board", s.board, s.nBoard, s.nBoard + def.boardT / mm);
    nameBody(context, qCreatedBy(id + "board", EntityType.BODY), REF_BOARD);
    addBlock(context, id + "keypad", s.keypad, s.nBoard, s.nBoard + def.boardT / mm);
    nameBody(context, qCreatedBy(id + "keypad", EntityType.BODY), REF_KEYPAD);
    return qCreatedBy(id, EntityType.BODY);
}

/** Maps the local screen-face frame (x = u, y = v, z = -n) to the world/unit frame. */
function faceToWorld(def is map) returns Transform
{
    const cs = coordSystem(vector(0 * millimeter, 0 * millimeter, def.faceBottomZ),
            vector(1, 0, 0), vector(0, -cos(def.tilt), sin(def.tilt)));
    return toWorld(cs);
}

function buildStack(context is Context, id is Id, def is map, stage is box)
{
    stage[] = "layout";
    const s = stackLayout(def);
    var problems = stackProblems(def, s);

    stage[] = "P13";
    const p4 = buildP4(context, id + "p4", def, s);
    stage[] = "W1";
    const w1 = buildW1(context, id + "w1", def, s);
    stage[] = "P14";
    const p5 = buildP5(context, id + "p5", def, s);
    for (var part in [[p4, PART_P13, "roundP4"], [p5, PART_P14, "roundP5"]])
    {
        stage[] = "round " ~ part[1];
        const rounding = roundEdgesAlong(context, id + part[2], part[0], PRINT_VERTICAL);
        if (rounding.failed > 0)
            problems = append(problems, rounding.failed ~ " vertical edges of " ~ part[1] ~ " could not be rounded");
    }
    var bodies = [p4, w1, p5];
    if (def.showReferences)
    {
        stage[] = "references";
        bodies = append(bodies, buildReferences(context, id + "ref", def, s));
    }

    stage[] = "place";
    opTransform(context, id + "place", { "bodies" : qUnion(bodies), "transform" : faceToWorld(def) });

    for (var part in [[p4, PART_P13], [w1, PART_W1], [p5, PART_P14]])
    {
        if (size(evaluateQuery(context, part[0])) != 1)
            problems = append(problems, part[1] ~ " is not a single body");
    }
    if (size(problems) > 0)
        reportFeatureWarning(context, id, "Screen stack: " ~ joinStrings(problems, "; "));
}

/** Numbers rounded to 0.01, comma-separated. */
function joinNumbers(values is array) returns string
{
    return joinStrings(mapArray(values, function(v)
            {
                return toString(roundToPrecision(v, 2));
            }), ", ");
}

function joinStrings(items is array, separator is string) returns string
{
    var result = "";
    for (var i = 0; i < size(items); i += 1)
        result = result ~ (i == 0 ? "" : separator) ~ items[i];
    return result;
}

annotation { "Feature Type Name" : "Screen stack",
        "Feature Type Description" : "P13 screen retainer frame, P14 driver board mount and W1 carrier plate of the build B screen unit, in installed position." }
export const screenStack = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Unit and stack", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Unit width" }
            isLength(definition.unitW, { (millimeter) : [100, 482.6, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Sheet thickness t (face board, sides)" }
            isLength(definition.sheetT, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "Face board thickness (U4)" }
            isLength(definition.faceT, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "Screen face lower edge Z (point C)" }
            isLength(definition.faceBottomZ, { (millimeter) : [0, 98.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen face tilt (back from vertical)" }
            isAngle(definition.tilt, { (degree) : [0, 20, 80] } as AngleBoundSpec);
            annotation { "Name" : "P13 frame thickness (n, = cleat depth)" }
            isLength(definition.frameT, { (millimeter) : [4, 9, 30] } as LengthBoundSpec);
            annotation { "Name" : "W1 plate thickness" }
            isLength(definition.plateT, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "LCD panel", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Panel width (u)" }
            isLength(definition.panelW, { (millimeter) : [50, 235, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Panel height (v)" }
            isLength(definition.panelH, { (millimeter) : [50, 143, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Panel thickness" }
            isLength(definition.panelT, { (millimeter) : [1, 4.5, 20] } as LengthBoundSpec);
            annotation { "Name" : "Panel centre u" }
            isLength(definition.panelU, { (millimeter) : [0, 241.3, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Panel centre v" }
            isLength(definition.panelV, { (millimeter) : [0, 95, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Pocket clearance (total, on width and height)" }
            isLength(definition.pocketClearance, { (millimeter) : [0, 0.5, 5] } as LengthBoundSpec);
            annotation { "Name" : "Foam tape thickness" }
            isLength(definition.foamT, { (millimeter) : [0, 1, 5] } as LengthBoundSpec);
            annotation { "Name" : "Foam crush (pocket shallower by this)" }
            isLength(definition.foamCrush, { (millimeter) : [0, 0.3, 3] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P13 retainer frame", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Side and bottom wall width" }
            isLength(definition.wallW, { (millimeter) : [3, 8, 30] } as LengthBoundSpec);
            annotation { "Name" : "Top wall width (must stay under the W1 top edge)" }
            isLength(definition.topWallW, { (millimeter) : [2.4, 5, 30] } as LengthBoundSpec);
            annotation { "Name" : "Back lip overlap on the panel" }
            isLength(definition.lipW, { (millimeter) : [1, 6, 30] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon centre u" }
            isLength(definition.ribbonU, { (millimeter) : [0, 241.3, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon width" }
            isLength(definition.ribbonW, { (millimeter) : [5, 30, 200] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon notch clearance (per side)" }
            isLength(definition.ribbonClearance, { (millimeter) : [0, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon bend room (notch depth past the panel edge)" }
            isLength(definition.bendRoom, { (millimeter) : [1, 5, 30] } as LengthBoundSpec);
            annotation { "Name" : "Panel ribbon free length (panel edge to the contacts)" }
            isLength(definition.ribbonLength, { (millimeter) : [10, 50, 300] } as LengthBoundSpec);
            annotation { "Name" : "Backlight lead exit on the panel's right edge (v)" }
            isLength(definition.leadExitV, { (millimeter) : [0, 53.5, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Backlight lead slot depth into P13's right wall" }
            isLength(definition.leadSlotDepth, { (millimeter) : [1, 3, 10] } as LengthBoundSpec);
            annotation { "Name" : "W1 hole for the backlight plug: v" }
            isLength(definition.leadHoleV, { (millimeter) : [0, 57, 2000] } as LengthBoundSpec);
            annotation { "Name" : "W1 hole for the backlight plug: diameter" }
            isLength(definition.leadHoleD, { (millimeter) : [3, 9, 20] } as LengthBoundSpec);
            annotation { "Name" : "P13 bolt offset from panel centre (v)" }
            isLength(definition.p4BoltDv, { (millimeter) : [0, 50, 200] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "W1 carrier plate", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Bottom edge v" }
            isLength(definition.w1V0, { (millimeter) : [0, 15, 500] } as LengthBoundSpec);
            annotation { "Name" : "Top edge v" }
            isLength(definition.w1V1, { (millimeter) : [10, 172, 500] } as LengthBoundSpec);
            // The "cleats" are the carrier arms of the P4 speaker mounts (speakers feature): carrierCleatU =
            // carrierArmU, carrierCleatWidth = carrierArmWidth, carrierScrewV0 / V1 = cone centre (centreV + coneOffsetV = 98.4) -+ carrierBoltDv, and
            // carrierCleatV0 / V1 = the pads' v extent.
            annotation { "Name" : "Carrier cleat centre u from the outer side faces (mirrored)" }
            isLength(definition.carrierCleatU, { (millimeter) : [5, 106.5, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Carrier cleat width (u)" }
            isLength(definition.carrierCleatWidth, { (millimeter) : [5, 12, 50] } as LengthBoundSpec);
            annotation { "Name" : "Carrier cleat start v" }
            isLength(definition.carrierCleatV0, { (millimeter) : [0, 64.4, 500] } as LengthBoundSpec);
            annotation { "Name" : "Carrier cleat end v" }
            isLength(definition.carrierCleatV1, { (millimeter) : [0, 132.4, 500] } as LengthBoundSpec);
            annotation { "Name" : "Lower cleat screws v" }
            isLength(definition.carrierScrewV0, { (millimeter) : [0, 70.4, 500] } as LengthBoundSpec);
            annotation { "Name" : "Upper cleat screws v" }
            isLength(definition.carrierScrewV1, { (millimeter) : [0, 126.4, 500] } as LengthBoundSpec);
            annotation { "Name" : "Carrier bolt length under the head (M3 x 10 button head, into the P4 carrier arm inserts)" }
            isLength(definition.carrierScrewLength, { (millimeter) : [5, 10, 50] } as LengthBoundSpec);
            annotation { "Name" : "Left P4 speaker mount centre u (cleat clearance check)" }
            isLength(definition.speakerLU, { (millimeter) : [0, 67.4, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Right P4 speaker mount centre u (cleat clearance check)" }
            isLength(definition.speakerRU, { (millimeter) : [0, 415.2, 2000] } as LengthBoundSpec);
            annotation { "Name" : "P4 speaker mount width (u, = speakers plateWidth)" }
            isLength(definition.speakerMountW, { (millimeter) : [10, 60, 200] } as LengthBoundSpec);
            annotation { "Name" : "Cutout corner radius (drill / 2)" }
            isLength(definition.cutR, { (millimeter) : [0, 5, 30] } as LengthBoundSpec);
            annotation { "Name" : "I/O notch left edge u (at or past the plate edge = open)" }
            isLength(definition.ioU0, { (millimeter) : [0, 0, 2000] } as LengthBoundSpec);
            annotation { "Name" : "I/O notch right edge u (at or past the plate edge = open)" }
            isLength(definition.ioU1, { (millimeter) : [0, 112.6, 2000] } as LengthBoundSpec);
            annotation { "Name" : "I/O notch top edge v" }
            isLength(definition.ioV, { (millimeter) : [0, 50, 500] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon slot width (centred on the ribbon)" }
            isLength(definition.slotW, { (millimeter) : [5, 45, 200] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon slot bottom v" }
            isLength(definition.slotV0, { (millimeter) : [0, 18, 500] } as LengthBoundSpec);
            annotation { "Name" : "Ribbon slot top v" }
            isLength(definition.slotV1, { (millimeter) : [0, 32, 500] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P14 driver board mount", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Board width (u)" }
            isLength(definition.boardW, { (millimeter) : [20, 90.4, 300] } as LengthBoundSpec);
            annotation { "Name" : "Board height (v)" }
            isLength(definition.boardH, { (millimeter) : [20, 66.4, 300] } as LengthBoundSpec);
            annotation { "Name" : "Board thickness" }
            isLength(definition.boardT, { (millimeter) : [0.5, 1.6, 5] } as LengthBoundSpec);
            annotation { "Name" : "Board centre u" }
            isLength(definition.boardU, { (millimeter) : [0, 231.7, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Board bottom edge v" }
            isLength(definition.boardV0, { (millimeter) : [0, 30, 500] } as LengthBoundSpec);
            annotation { "Name" : "Keypad board length (v, standing on end)" }
            isLength(definition.keypadW, { (millimeter) : [10, 76.1, 300] } as LengthBoundSpec);
            annotation { "Name" : "Keypad board width (u)" }
            isLength(definition.keypadH, { (millimeter) : [5, 16.3, 100] } as LengthBoundSpec);
            annotation { "Name" : "Keypad holes: u from its outer edge (away from the board, 11.5 from its plug side)" }
            isLength(definition.keypadHoleU, { (millimeter) : [1, 4.7, 100] } as LengthBoundSpec);
            annotation { "Name" : "Keypad lower hole: v from the keypad's bottom end" }
            isLength(definition.keypadHoleV0, { (millimeter) : [1, 15.2, 300] } as LengthBoundSpec);
            annotation { "Name" : "Keypad upper hole: v from the keypad's bottom end" }
            isLength(definition.keypadHoleV1, { (millimeter) : [1, 61, 300] } as LengthBoundSpec);
            annotation { "Name" : "Keypad gap right of the board (its lead's plug)" }
            isLength(definition.keypadGap, { (millimeter) : [0, 10, 100] } as LengthBoundSpec);
            annotation { "Name" : "Standoff height (above the base)" }
            isLength(definition.standoffH, { (millimeter) : [3, 11, 50] } as LengthBoundSpec);
            annotation { "Name" : "Driver board: solder-side pins, facing W1" }
            isLength(definition.boardSolderH, { (millimeter) : [0, 3, 40] } as LengthBoundSpec);
            annotation { "Name" : "Standoff / boss diameter" }
            isLength(definition.standoffD, { (millimeter) : [5, 8, 20] } as LengthBoundSpec);
            annotation { "Name" : "Base thickness" }
            isLength(definition.baseT, { (millimeter) : [1.6, 3, 10] } as LengthBoundSpec);
            annotation { "Name" : "Base margin around the boards" }
            isLength(definition.baseMargin, { (millimeter) : [0, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Rail width (under the board edges)" }
            isLength(definition.railW, { (millimeter) : [5, 10, 50] } as LengthBoundSpec);
            annotation { "Name" : "Crossbar width (between the rails, at the board mid-height)" }
            isLength(definition.crossbarW, { (millimeter) : [5, 10, 50] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "Hardware", "Collapsed By Default" : true }
        {
            annotation { "Name" : "M3 insert hole diameter" }
            isLength(definition.insertD, { (millimeter) : [2, 4.7, 10] } as LengthBoundSpec);
            annotation { "Name" : "M3 insert hole depth" }
            isLength(definition.insertDepth, { (millimeter) : [2, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "M3 clearance" }
            isLength(definition.m3Clearance, { (millimeter) : [2, 3.4, 10] } as LengthBoundSpec);
            annotation { "Name" : "M3 countersink diameter (W1 front)" }
            isLength(definition.csinkD, { (millimeter) : [3, 6.5, 15] } as LengthBoundSpec);
            annotation { "Name" : "W1 hole for P13 bolts (M3; oversize so P13 can be centred)" }
            isLength(definition.p4BoltHoleD, { (millimeter) : [2, 3.4, 15] } as LengthBoundSpec);
            annotation { "Name" : "W1 hole for the M3 carrier bolts" }
            isLength(definition.cleatScrewHoleD, { (millimeter) : [3, 3.4, 10] } as LengthBoundSpec);
        }

        annotation { "Name" : "Show reference bodies (LCD, boards)" }
        definition.showReferences is boolean;
    }
    {
        var stage = new box("start");
        try
        {
            buildStack(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("Screen stack failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
