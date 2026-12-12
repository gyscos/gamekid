FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Arcade build B screen unit: interior holders, all printed in ASA.
 *  - P10 handhold cups L/R: close the side handhold slots from inside, bolted through the side panel.
 *  - P5 mini PC cradle (front + back pieces + clamp bar) for the Beelink Mini S12 Pro.
 *  - P6 cable anchor: C clip holding the PinSim cable beside the U3 opening.
 *
 * Everything is modelled in its installed position in the unit frame (see build-b-spec.md):
 * X right (0 = left outer face), Y backwards (0 = front outer face), Z up (0 = underside of the bottom).
 * Inside the build functions, lengths are plain numbers in mm; v3() adds the unit.
 *
 * Power: USB-C PD inlet in U7 -> PD trigger board (20 V) -> sealed 20 V to 12 V buck converter lying on U6 and
 * bolted through it (slots in the shell). The converter has no printed holder; it is shown as a reference body,
 * checked against the printed parts and the back bottom cleat.
 *
 * Print orientations (no supports):
 *  - P10: on its back (the cup's closed end on the bed, panel face on top): the cavity walls are vertical, the mouth
 *    (flush with the side slot at the panel's inner face, its faces continued for a short land) curves into a 45 deg
 *    flare out to the cavity, rounded where it meets the end scoop, and there is no bridge. The panel face has a
 *    narrow rim around the cup plus a lobe around each insert; a 45 deg chamfer under the rim and a straight boss +
 *    oblique 45 deg prism under each lobe carry them. Inserts go in from the panel face.
 *  - P5 front/back: bottom face down.
 *  - P5 clamp bar: on its side (the -X face on the bed), so the layers run along both the bar and the leg (bending
 *    at the leg root); its holes are horizontal in print: flat-topped teardrops pointing +X (up).
 *  - P6 cable anchor: on its side (ring axis vertical, the -X face on the bed); its M3 insert
 *    pocket (screw up through U6, button head) is horizontal in print: flat-topped teardrops pointing +X (up).
 * Every insert pocket has a 1 mm x 45 deg mouth chamfer, every screw entry a 0.5 mm one (both follow the teardrop on
 * horizontal holes), and the sharp edges vertical in print are filleted (see roundPrintVerticalEdges).
 */

const X_DIR = vector(1, 0, 0);
const Z_DIR = vector(0, 0, 1);

const CUT_OVERSHOOT = 1; // mm: cutting tools run past the faces they open through
const MIN_RADIUS = 0.01; // mm: smaller fillets are skipped
const BOSS_FLOOR = 2; // mm of material beyond an insert pocket
const MIN_INSERT_WALL = 2.5; // mm of plastic around an insert pocket (P10 lobes)
const SUPPORT_MARGIN = 0.5; // mm: P10 45 deg supports end this far inside the cup outline
const MOUTH_SLACK = 0.2; // mm: P10 cavity mouth outside the side slot outline, per side (plywood edge tolerance)
const MOUTH_FLARE_MARGIN = 2; // mm: P10 mouth flare tool reaches this far past the largest slot-to-cavity step
const RIDGE_FALLBACK_STEP = 1; // mm: the P10 ridge fillet is retried this much smaller each time Onshape rejects it
const CLEAT_MARGIN = 0.5; // mm kept between printed parts and the hand-cut cleats (per side)
const BACK_CLEAT_GAP = 1; // mm between the P5 back piece and the back bottom cleat
const LEG_FOOT = 8; // mm of P5 clamp leg left under the screw counterbore
const CLIP_FLOOR = 0.5; // mm of clip material between the base top and the cable
const MIN_ANCHOR_INSERT_GAP = 1.6;
const BUCK_EAR_W = 16; // mm: width (Y) of the buck converter's mounting ears (UENPO 12 V, 58 x 25 x 20)
const BUCK_EAR_T = 3; // mm: their thickness, on U6
/** X of the U6 holes for the buck converter's ears (shell.fs buckSlotX1 / buckSlotX2, at Y 75). */
const U6_BUCK_HOLES_X = [394.5, 445.5];
const BUCK_HOLE_TOLERANCE = 0.5; // mm: the ears' 4 mm U-notches around a #4 wood screw (2.8) in a 2.0 pilot // mm of P6 base between its two insert pockets, and from each to the base's end
const CLIP_MOUTH_RATIO = 0.75; // C clip opening width / cable diameter
const INSERT_CHAMFER = 0.4; // mm x 45 deg at insert pocket mouths (Voron style): eases the insert in before heat-setting
const SCREW_LEAD_IN = 0.5; // mm x 45 deg at screw entries (mouth = hole + 1)
const EDGE_ROUND = 1; // mm: fillet on the edges vertical in print
const SMALL_EDGE_ROUND = 0.5; // mm: the same on thin walls and small parts, and the fallback when EDGE_ROUND fails
const U6_SCREW_LENGTH = 10; // mm: M3 x 10 button heads up through U6 into the inserts and the P5 back rail nuts
const MIN_TIP_ROOM = 1; // mm between a screw tip and the bottom of its insert pocket
const SAME_POINT_TOLERANCE = 1e-3 * millimeter;

function v2(x is number, y is number) returns Vector
{
    return vector(x, y) * millimeter;
}

function v3(x is number, y is number, z is number) returns Vector
{
    return vector(x, y, z) * millimeter;
}

/** Unitless copy of the feature definition: lengths in mm, other values unchanged. */
function inMillimeters(definition is map) returns map
{
    var d = {};
    for (var key, value in definition)
        d[key] = value is ValueWithUnits ? value / millimeter : value;
    return d;
}

/** Axis-aligned block between two corners (unitless mm vectors). */
function block(context is Context, id is Id, lo is Vector, hi is Vector)
{
    fCuboid(context, id, { "corner1" : lo * millimeter, "corner2" : hi * millimeter });
}

/** Block whose edges parallel to `axis` are rounded with `radius` (mm). */
function roundedBlock(context is Context, id is Id, lo is Vector, hi is Vector, axis is Vector, radius is number)
{
    fCuboid(context, id + "block", { "corner1" : lo * millimeter, "corner2" : hi * millimeter });
    if (radius < MIN_RADIUS)
        return;
    opFillet(context, id + "round", {
                "entities" : qParallelEdges(qCreatedBy(id + "block", EntityType.EDGE), axis),
                "radius" : radius * millimeter
            });
}

/** Cylinder from `from` to `to` (unitless mm vectors). */
function rod(context is Context, id is Id, from is Vector, to is Vector, diameter is number)
{
    fCylinder(context, id, { "bottomCenter" : from * millimeter, "topCenter" : to * millimeter, "radius" : diameter / 2 * millimeter });
}

/** 45 deg lead-in chamfer, `depth` mm deep, of a round hole of `diameter` entering the part at `mouth` along `inwards`. */
function roundLeadIn(context is Context, id is Id, mouth is Vector, inwards is Vector, diameter is number, depth is number)
{
    fCone(context, id, {
                "bottomCenter" : (mouth - CUT_OVERSHOOT * inwards) * millimeter,
                "bottomRadius" : (diameter / 2 + depth + CUT_OVERSHOOT) * millimeter,
                "topCenter" : (mouth + depth * inwards) * millimeter,
                "topRadius" : diameter / 2 * millimeter
            });
}

/** Insert pocket entering the part at `mouth` along the unit vector `inwards`, with an INSERT_CHAMFER mouth chamfer. */
function insertPocket(context is Context, id is Id, mouth is Vector, inwards is Vector, d is map)
{
    rod(context, id + "bore", mouth - CUT_OVERSHOOT * inwards, mouth + d.insertDepth * inwards, d.insertDia);
    roundLeadIn(context, id + "lead", mouth, inwards, d.insertDia, INSERT_CHAMFER);
}

/**
 * Sketch region of a flat-topped teardrop of radius r (mm) centred on `center` (unitless mm), on the plane normal to
 * `axis`: the circle plus its 45 deg tangents towards `upDir`, cut flat at the circle's top (a bridge 0.83 r wide).
 * Its offset by c is the same shape of radius r + c. `upDir` must be a unit vector perpendicular to `axis`.
 */
function teardropRegion(context is Context, id is Id, center is Vector, axis is Vector, upDir is Vector, r is number) returns Query
{
    // Sketch x = upDir x axis, so sketch y = upDir
    var sk = newSketchOnPlane(context, id, { "sketchPlane" : plane(center * millimeter, axis, cross(upDir, axis)) });
    const t = r / sqrt(2);
    const a = r * (sqrt(2) - 1);
    skArc(sk, "round", { "start" : v2(-t, t), "mid" : v2(0, -r), "end" : v2(t, t) });
    skPolyline(sk, "top", { "points" : [v2(t, t), v2(a, r), v2(-a, r), v2(-t, t)] });
    skSolve(sk);
    return qSketchRegion(id);
}

/**
 * Hole from `from` to `to` (unitless mm vectors) that prints horizontal: a flat-topped teardrop (see teardropRegion)
 * pointing `upDir` (up in print), so it prints without support.
 */
function teardropHole(context is Context, id is Id, from is Vector, to is Vector, diameter is number, upDir is Vector)
{
    const axis = normalize(to - from);
    opExtrude(context, id + "prism", {
                "entities" : teardropRegion(context, id + "sketch", from, axis, upDir, diameter / 2),
                "direction" : axis,
                "endBound" : BoundingType.BLIND,
                "endDepth" : norm(to - from) * millimeter
            });
    opDeleteBodies(context, id + "clean", { "entities" : qCreatedBy(id + "sketch", EntityType.BODY) });
}

/**
 * 45 deg lead-in chamfer, `depth` mm deep, of a teardrop hole (see teardropHole) entering the part at `mouth` along
 * `inwards`: a loft between the teardrop grown by depth + CUT_OVERSHOOT outside the mouth and the hole's own teardrop
 * `depth` inside it.
 */
function teardropLeadIn(context is Context, id is Id, mouth is Vector, inwards is Vector, diameter is number, depth is number, upDir is Vector)
{
    const outer = teardropRegion(context, id + "sketch0", mouth - CUT_OVERSHOOT * inwards, inwards, upDir, diameter / 2 + depth + CUT_OVERSHOOT);
    const inner = teardropRegion(context, id + "sketch1", mouth + depth * inwards, inwards, upDir, diameter / 2);
    opLoft(context, id + "loft", { "profileSubqueries" : [outer, inner], "bodyType" : ToolBodyType.SOLID });
    opDeleteBodies(context, id + "clean", { "entities" : qUnion([qCreatedBy(id + "sketch0", EntityType.BODY), qCreatedBy(id + "sketch1", EntityType.BODY)]) });
}

/** Insert pocket entering at `mouth` along `inwards` (see `insertPocket`), printed horizontal: see `teardropHole`. */
function teardropInsertPocket(context is Context, id is Id, mouth is Vector, inwards is Vector, upDir is Vector, d is map)
{
    teardropHole(context, id + "bore", mouth - CUT_OVERSHOOT * inwards, mouth + d.insertDepth * inwards, d.insertDia, upDir);
    teardropLeadIn(context, id + "lead", mouth, inwards, d.insertDia, INSERT_CHAMFER, upDir);
}

/** 90 deg countersunk vertical through-hole, head at zTop, from zTop down to zBottom. */
function countersunkHole(context is Context, id is Id, x is number, y is number, zTop is number, zBottom is number, d is map)
{
    rod(context, id + "shank", vector(x, y, zBottom - CUT_OVERSHOOT), vector(x, y, zTop + CUT_OVERSHOOT), d.boltHole);
    const sinkDepth = (d.headDia - d.boltHole) / 2;
    fCone(context, id + "sink", {
                "bottomCenter" : v3(x, y, zTop - sinkDepth), "bottomRadius" : d.boltHole / 2 * millimeter,
                "topCenter" : v3(x, y, zTop + CUT_OVERSHOOT), "topRadius" : (d.headDia / 2 + CUT_OVERSHOOT) * millimeter
            });
}

/** Hexagonal nut pocket opening upwards at zTop, `depth` deep (across flats = d.nutAF). */
function nutTrap(context is Context, id is Id, x is number, y is number, zTop is number, d is map)
{
    const r = d.nutAF / sqrt(3);
    var sk = newSketchOnPlane(context, id + "sketch", { "sketchPlane" : plane(v3(x, y, zTop - d.nutDepth), Z_DIR, X_DIR) });
    var pts = [];
    for (var k = 0; k < 6; k += 1)
        pts = append(pts, v2(r * cos(k * 60 * degree), r * sin(k * 60 * degree)));
    pts = append(pts, pts[0]);
    skPolyline(sk, "hex", { "points" : pts });
    skSolve(sk);
    opExtrude(context, id + "prism", {
                "entities" : qSketchRegion(id + "sketch"),
                "direction" : Z_DIR,
                "endBound" : BoundingType.BLIND,
                "endDepth" : (d.nutDepth + CUT_OVERSHOOT) * millimeter
            });
    opDeleteBodies(context, id + "clean", { "entities" : qCreatedBy(id + "sketch", EntityType.BODY) });
}

function solidsOf(id is Id) returns Query
{
    return qBodyType(qCreatedBy(id, EntityType.BODY), BodyType.SOLID);
}

/** Unions the solids built under id + "add" into one body. Returns its query. */
function joinPart(context is Context, id is Id) returns Query
{
    const part = solidsOf(id + "add");
    if (size(evaluateQuery(context, part)) > 1)
        opBoolean(context, id + "join", { "tools" : part, "operationType" : BooleanOperationType.UNION });
    return part;
}

/** Subtracts the solids built under id + "cut" from `part` (see joinPart) and names it. */
function carvePart(context is Context, id is Id, part is Query, name is string)
{
    const tools = solidsOf(id + "cut");
    if (!isQueryEmpty(context, tools))
        opBoolean(context, id + "carve", { "targets" : part, "tools" : tools, "operationType" : BooleanOperationType.SUBTRACTION });
    setProperty(context, { "entities" : part, "propertyType" : PropertyType.NAME, "value" : name });
}

/**
 * Turns the solids built under id + "add" into one part, minus the solids under id + "cut",
 * and names it. Returns the part query.
 */
function finishPart(context is Context, id is Id, name is string) returns Query
{
    const part = joinPart(context, id);
    carvePart(context, id, part, name);
    return part;
}

/**
 * The sharp straight edges of `part` parallel to `direction`, except those whose midpoint is in `skipped`
 * (Vectors with units).
 */
function sharpEdgesAlong(context is Context, part is Query, direction is Vector, skipped is array) returns array
{
    var edges = [];
    for (var edge in evaluateQuery(context, qParallelEdges(qOwnedByBody(part, EntityType.EDGE), direction)))
    {
        if (evEdgeConvexity(context, { "edge" : edge }) == EdgeConvexityType.SMOOTH)
            continue;
        const mid = evEdgeTangentLine(context, { "edge" : edge, "parameter" : 0.5 }).origin;
        var isSkipped = false;
        for (var p in skipped)
            isSkipped = isSkipped || norm(mid - p) < SAME_POINT_TOLERANCE;
        if (!isSkipped)
            edges = append(edges, edge);
    }
    return edges;
}

/**
 * Fillets the sharp edges of `part` that are vertical in print (parallel to `printUp`) with `radius` (mm). If the
 * whole set fails, goes edge by edge, trying `radius` then SMALL_EDGE_ROUND; edges that fail both stay sharp and are
 * reported in a warning on `featureId` naming `label`.
 */
function roundPrintVerticalEdges(context is Context, id is Id, part is Query, printUp is Vector, radius is number, label is string, featureId is Id)
{
    const edges = sharpEdgesAlong(context, part, printUp, []);
    if (edges == [])
        return;
    var isDone = false;
    try silent
    {
        opFillet(context, id + "all", { "entities" : qUnion(edges), "radius" : radius * millimeter });
        isDone = true;
    }
    if (isDone)
        return;
    var skipped = [];
    var k = 0;
    const maxAttempts = 2 * size(edges) + 2; // guards against an edge that survives its own fillet
    for (var attempt = 0; attempt < maxAttempts; attempt += 1)
    {
        const left = sharpEdgesAlong(context, part, printUp, skipped);
        if (left == [])
            break;
        const mid = evEdgeTangentLine(context, { "edge" : left[0], "parameter" : 0.5 }).origin;
        var isRounded = false;
        for (var r in [radius, SMALL_EDGE_ROUND])
        {
            if (isRounded)
                continue;
            try silent
            {
                opFillet(context, id + ("edge" ~ k), { "entities" : left[0], "radius" : r * millimeter });
                isRounded = true;
            }
            k += 1;
        }
        if (!isRounded)
            skipped = append(skipped, mid);
    }
    if (skipped != [])
        reportFeatureWarning(context, featureId, label ~ ": " ~ size(skipped) ~ " edge(s) vertical in print left sharp (fillet failed)");
}

/** True if point (y, z) lies inside the rounded rectangle [y0, y1] x [z0, z1] with corner radius r. */
function isInRoundedRect(y is number, z is number, y0 is number, y1 is number, z0 is number, z1 is number, r is number) returns boolean
{
    const cy = min(max(y, y0 + r), y1 - r);
    const cz = min(max(z, z0 + r), z1 - r);
    return (y - cy) ^ 2 + (z - cz) ^ 2 <= r ^ 2 + 1e-9;
}

/**
 * True if the stadium slot (length along Y, height along Z) fits inside the rounded rectangle.
 * Both shapes are convex, so sampling the slot's two end arcs is enough.
 */
function isSlotInRoundedRect(d is map, y0 is number, y1 is number, z0 is number, z1 is number, r is number) returns boolean
{
    const rs = d.slotH / 2;
    const half = d.slotL / 2 - rs;
    const samples = 36;
    for (var side in [-1, 1])
    {
        for (var k = 0; k <= samples; k += 1)
        {
            const a = (-90 + 180 * k / samples) * degree;
            const y = d.slotY + side * (half + rs * cos(a));
            const z = d.slotZ + rs * sin(a);
            if (!isInRoundedRect(y, z, y0, y1, z0, z1, r))
                return false;
        }
    }
    return true;
}

// ------------------------------------------------------------------------------------------ P10

/**
 * P10 cup L (R is its mirror), printed on its back. The cavity mouth equals the side slot outline at the panel's
 * inner face, continues it for a short land, then curves into a 45 deg flare out to the full cavity; the ridge where the
 * flare meets the cavity walls and the end scoop is rounded. The panel face carries a narrow rim around the cup and one
 * lobe per insert; under them, 45 deg supports run into the cup outline: a chamfer under the rim, and under each
 * lobe a straight boss over the insert depth + BOSS_FLOOR followed by an oblique 45 deg prism.
 */
function buildHandholdCups(context is Context, id is Id, d is map)
{
    const w = d.cupWall;
    const xIn = d.sheet; // inner face of the left side panel
    const xEnd = d.sheet + d.cupDepth;
    const cavX1 = xEnd - w;
    const cavY0 = d.slotY - d.slotL / 2 - d.cupMargin;
    const cavY1 = d.slotY + d.slotL / 2 + d.cupMargin;
    const cavZ0 = d.slotZ - d.slotH / 2 - d.cupMargin;
    const cavZ1 = d.slotZ + d.slotH / 2 + d.cupMargin + d.hookRise;
    if (d.cavityR >= min(cavY1 - cavY0, cavZ1 - cavZ0) / 2)
        throw regenError("P10: cavity corner radius too large for the cavity");
    if (d.endRadius >= d.cavityR)
        throw regenError("P10: cavity end radius must be smaller than the cavity corner radius");
    if (d.endRadius >= cavX1 - xIn)
        throw regenError("P10: cavity end radius too large for the cup depth");
    if (!isSlotInRoundedRect(d, cavY0, cavY1, cavZ0, cavZ1, d.cavityR))
        reportFeatureWarning(context, topId(id), "P10: the side slot is not fully inside the cup cavity: reduce the cavity corner radius");

    // Cup outline (outer wall), rounded rectangle in (Y, Z)
    const cup = { "y0" : cavY0 - w, "y1" : cavY1 + w, "z0" : cavZ0 - w, "z1" : cavZ1 + w, "r" : d.cavityR + w };
    const rimW = d.flangeSide;
    const rLobe = d.bossDia / 2;
    const xBoss = xIn + d.insertDepth + BOSS_FLOOR;
    if ((d.bossDia - d.insertDia) / 2 < MIN_INSERT_WALL)
        reportFeatureWarning(context, topId(id), "P10: insert lobe wall under " ~ MIN_INSERT_WALL ~ " mm: increase the boss diameter");
    // Insert / bolt positions (Y, Z); shell.fs SIDE_CSK_HOLES holds the same 4 points for the U1 / U2 countersinks.
    var bolts = [];
    for (var y in [d.slotY - d.cupBoltSpacing / 2, d.slotY + d.cupBoltSpacing / 2])
    {
        for (var z in [cup.z0 - d.flangeExt / 2, cup.z1 + d.flangeExt / 2])
            bolts = append(bolts, vector(y, z));
    }

    var yHigh = cup.y1 + rimW;
    var zLow = cup.z0 - rimW;
    var xSupportEnd = xIn + d.flangeT + rimW;
    const add = id + "add";
    roundedBlock(context, add + "cup", vector(xIn, cup.y0, cup.z0), vector(xEnd, cup.y1, cup.z1), X_DIR, cup.r);
    if (rimW >= MIN_RADIUS)
    {
        // Rim plate flangeT thick, then a 45 deg chamfer down to SUPPORT_MARGIN inside the cup outline
        const rim = add + "rim";
        const xRim = xIn + d.flangeT + rimW + SUPPORT_MARGIN;
        roundedBlock(context, rim, vector(xIn, cup.y0 - rimW, cup.z0 - rimW), vector(xRim, cup.y1 + rimW, cup.z1 + rimW), X_DIR, cup.r + rimW);
        opChamfer(context, rim + "support", {
                    "entities" : qCoincidesWithPlane(qCreatedBy(rim, EntityType.EDGE), plane(v3(xRim, 0, 0), X_DIR)),
                    "chamferType" : ChamferType.EQUAL_OFFSETS,
                    "width" : (rimW + SUPPORT_MARGIN) * millimeter
                });
    }
    for (var i = 0; i < size(bolts); i += 1)
    {
        const lobe = insertLobe(context, add + ("lobe" ~ i), bolts[i], cup, xIn, xBoss, rLobe);
        yHigh = max(yHigh, bolts[i][0] + rLobe);
        zLow = min(zLow, bolts[i][1] - rLobe);
        xSupportEnd = max(xSupportEnd, lobe.xEnd);
    }
    if (xSupportEnd > xEnd)
        reportFeatureWarning(context, topId(id), "P10: a 45 deg lobe / rim support runs past the cup's closed end");
    if (yHigh > d.backCleatY - CLEAT_MARGIN)
        reportFeatureWarning(context, topId(id), "P10: cup rim / lobe runs into the back cleat");
    if (zLow < d.sheet + d.cleatSize + CLEAT_MARGIN)
        reportFeatureWarning(context, topId(id), "P10: cup rim / lobe comes down to the bottom cleats");

    // Cavity: rounded box whose closed end is a generous scoop (end loop filleted with endRadius, just under the
    // cavity corner radius), intersected with the mouth tool (see mouthTool), then the ridge where the two meet rounded
    // (see roundMouthRidge). Printed on its back, the scoop faces up, the walls are vertical and the mouth flare faces
    // down at 45 deg at most; the ridge fillet turns from the flare towards the scoop, so it stays within that.
    const cav = id + "cut" + "cavity";
    roundedBlock(context, cav, vector(xIn - CUT_OVERSHOOT, cavY0, cavZ0), vector(cavX1, cavY1, cavZ1), X_DIR, d.cavityR);
    opFillet(context, cav + "scoop", {
                "entities" : qCoincidesWithPlane(qCreatedBy(cav, EntityType.EDGE), plane(v3(cavX1, 0, 0), X_DIR)),
                "radius" : d.endRadius * millimeter
            });
    const mouth = mouthTool(context, cav + "mouth", d, xIn, cavX1 + CUT_OVERSHOOT);
    opBoolean(context, cav + "flush", {
                "tools" : qUnion([qCreatedBy(cav + "block", EntityType.BODY), mouth]),
                "operationType" : BooleanOperationType.INTERSECTION
            });
    roundMouthRidge(context, cav, xIn - CUT_OVERSHOOT, d.ridgeRadius, topId(id));
    for (var i = 0; i < size(bolts); i += 1)
        insertPocket(context, id + "cut" + ("insert" ~ i), vector(xIn, bolts[i][0], bolts[i][1]), X_DIR, d);

    const left = finishPart(context, id, "P10 Handhold cup L");
    // Printed on its back: the lobe / rim / cup junctions run vertical in print
    roundPrintVerticalEdges(context, id + "round", left, X_DIR, EDGE_ROUND, "P10", topId(id));
    opPattern(context, id + "mirror", {
                "entities" : left,
                "transforms" : [mirrorAcross(plane(v3(d.unitWidth / 2, 0, 0), X_DIR))],
                "instanceNames" : ["R"]
            });
    setProperty(context, { "entities" : qCreatedBy(id + "mirror", EntityType.BODY), "propertyType" : PropertyType.NAME, "value" : "P10 Handhold cup R" });
}

/**
 * P10 mouth tool, from X = xIn - CUT_OVERSHOOT to xEnd: the slot stadium + MOUTH_SLACK, straight for `mouthLand` behind
 * the panel's inner face xIn (the slot's own faces continued), then a concave `mouthRadius` fillet into a 45 deg flare
 * growing until the stadium encloses the cavity. Built as an oversized stadium prism whose start loop is chamfered
 * back to the slot outline, the land extruded back from that chamfered end face, then the junction filleted.
 * Returns the body query.
 */
function mouthTool(context is Context, id is Id, d is map, xIn is number, xEnd is number) returns Query
{
    const flare = d.cupMargin + d.hookRise + MOUTH_FLARE_MARGIN; // beyond the largest slot-to-cavity step
    const tangentRun = d.mouthRadius * tan(22.5 * degree); // fillet tangent points from the land / flare junction
    const xFlare = xIn + d.mouthLand + tangentRun; // where land and 45 deg flare meet (before the fillet)
    if (xFlare + flare + tangentRun >= xEnd)
        throw regenError("P10: the cup is too shallow for the mouth land, fillet and 45 deg flare");
    const half = d.slotL / 2 - d.slotH / 2;
    const region = stadiumRegion(context, id + "sketch", xFlare, vector(d.slotY - half, d.slotZ), vector(d.slotY + half, d.slotZ),
        d.slotH / 2 + MOUTH_SLACK + flare);
    extrudeRegion(context, id + "prism", region, xEnd - xFlare);
    opDeleteBodies(context, id + "clean", { "entities" : qCreatedBy(id + "sketch", EntityType.BODY) });
    const atFlare = plane(v3(xFlare, 0, 0), X_DIR);
    const prism = qCreatedBy(id + "prism", EntityType.BODY);
    opChamfer(context, id + "flare", {
                "entities" : qCoincidesWithPlane(qOwnedByBody(prism, EntityType.EDGE), atFlare),
                "chamferType" : ChamferType.EQUAL_OFFSETS,
                "width" : flare * millimeter
            });
    opExtrude(context, id + "land", {
                "entities" : qCoincidesWithPlane(qOwnedByBody(prism, EntityType.FACE), atFlare),
                "direction" : -X_DIR,
                "endBound" : BoundingType.BLIND,
                "endDepth" : (xFlare - (xIn - CUT_OVERSHOOT)) * millimeter
            });
    const tool = qUnion([prism, qCreatedBy(id + "land", EntityType.BODY)]);
    opBoolean(context, id + "join", { "tools" : tool, "operationType" : BooleanOperationType.UNION });
    opFillet(context, id + "round", {
                "entities" : qCoincidesWithPlane(qOwnedByBody(tool, EntityType.EDGE), atFlare),
                "radius" : d.mouthRadius * millimeter
            });
    return tool;
}

/**
 * Fillets the convex ridge of the P10 cavity tool built under `cav` (rounded block + scoop, intersected with the mouth
 * tool built under cav + "mouth"): the edges between mouth faces and block faces, except those on the tool's outer end
 * plane X = xOut.
 * Tries `radius` (mm), then RIDGE_FALLBACK_STEP smaller each time Onshape rejects it, and warns on `featureId` if it
 * had to go smaller or found no ridge.
 */
function roundMouthRidge(context is Context, cav is Id, xOut is number, radius is number, featureId is Id)
{
    if (radius < MIN_RADIUS)
        return;
    const blockFaces = qUnion([qCreatedBy(cav + "block", EntityType.FACE), qCreatedBy(cav + "round", EntityType.FACE),
                qCreatedBy(cav + "scoop", EntityType.FACE)]);
    const mouthFaces = qCreatedBy(cav + "mouth", EntityType.FACE);
    const ridge = qSubtraction(
        qIntersection([qAdjacent(blockFaces, AdjacencyType.EDGE, EntityType.EDGE), qAdjacent(mouthFaces, AdjacencyType.EDGE, EntityType.EDGE)]),
        qCoincidesWithPlane(qCreatedBy(cav, EntityType.EDGE), plane(v3(xOut, 0, 0), X_DIR)));
    if (isQueryEmpty(context, ridge))
    {
        reportFeatureWarning(context, featureId, "P10: no mouth ridge edges found, the ridge is not rounded");
        return;
    }
    var r = radius;
    var k = 0;
    while (r >= MIN_RADIUS)
    {
        var isDone = false;
        try silent
        {
            opFillet(context, cav + ("ridge" ~ k), { "entities" : ridge, "radius" : r * millimeter });
            isDone = true;
        }
        if (isDone)
        {
            if (r < radius)
                reportFeatureWarning(context, featureId, "P10: mouth ridge fillet reduced to " ~ r ~ " mm (" ~ radius ~ " mm failed)");
            return;
        }
        r -= RIDGE_FALLBACK_STEP;
        k += 1;
    }
    reportFeatureWarning(context, featureId, "P10: the mouth ridge fillet failed at every radius, the ridge is not rounded");
}

/**
 * One P10 insert lobe for the bolt at `bolt` ((Y, Z) mm, outside the rounded-rectangle `cup` outline): a stadium of
 * radius `r` from the bolt towards the nearest point of the cup outline, ending SUPPORT_MARGIN inside it. Straight
 * from the panel face `xIn` to `xBoss` (the insert depth + floor), then an oblique prism sliding 1 mm towards the cup
 * per mm of depth until its trailing end is inside the outline. Returns { "xEnd" } (mm), where the support ends.
 */
function insertLobe(context is Context, id is Id, bolt is Vector, cup is map, xIn is number, xBoss is number, r is number) returns map
{
    const nearest = vector(min(max(bolt[0], cup.y0 + cup.r), cup.y1 - cup.r), min(max(bolt[1], cup.z0 + cup.r), cup.z1 - cup.r));
    const toCup = nearest - bolt;
    const dist = norm(toCup);
    if (dist <= cup.r)
        throw regenError("P10: an insert bolt lies inside the cup outline");
    const u = toCup / dist;
    const reach = dist - cup.r + r + SUPPORT_MARGIN; // trailing edge of the lobe to SUPPORT_MARGIN inside the outline
    const lead = bolt + u * reach;
    extrudeRegion(context, id + "boss", stadiumRegion(context, id + "bossSketch", xIn, bolt, lead, r), xBoss - xIn);
    opDeleteBodies(context, id + "bossClean", { "entities" : qCreatedBy(id + "bossSketch", EntityType.BODY) });
    const xStart = xBoss - 0.01; // overlaps the boss
    const r0 = stadiumRegion(context, id + "sketch0", xStart, bolt, lead, r);
    const r1 = stadiumRegion(context, id + "sketch1", xBoss + reach, bolt + u * reach, lead + u * reach, r);
    opLoft(context, id + "support", { "profileSubqueries" : [r0, r1], "bodyType" : ToolBodyType.SOLID });
    opDeleteBodies(context, id + "clean", { "entities" : qUnion([qCreatedBy(id + "sketch0", EntityType.BODY), qCreatedBy(id + "sketch1", EntityType.BODY)]) });
    return { "xEnd" : xBoss + reach };
}

/** Extrudes `region` along +X by `depth` mm. */
function extrudeRegion(context is Context, id is Id, region is Query, depth is number)
{
    opExtrude(context, id, {
                "entities" : region,
                "direction" : X_DIR,
                "endBound" : BoundingType.BLIND,
                "endDepth" : depth * millimeter
            });
}

/**
 * Sketch region, on the plane X = x (normal +X, sketch axes Y and Z), of the stadium of radius r around the segment
 * a..b ((Y, Z) mm); a circle if a == b.
 */
function stadiumRegion(context is Context, id is Id, x is number, a is Vector, b is Vector, r is number) returns Query
{
    var sk = newSketchOnPlane(context, id, { "sketchPlane" : plane(v3(x, 0, 0), X_DIR, vector(0, 1, 0)) });
    const len = norm(b - a);
    if (len < MIN_RADIUS)
    {
        skCircle(sk, "circle", { "center" : a * millimeter, "radius" : r * millimeter });
    }
    else
    {
        const u = (b - a) / len;
        const n = vector(-u[1], u[0]) * r;
        skLineSegment(sk, "side1", { "start" : (a + n) * millimeter, "end" : (b + n) * millimeter });
        skArc(sk, "endB", { "start" : (b + n) * millimeter, "mid" : (b + u * r) * millimeter, "end" : (b - n) * millimeter });
        skLineSegment(sk, "side2", { "start" : (b - n) * millimeter, "end" : (a - n) * millimeter });
        skArc(sk, "endA", { "start" : (a - n) * millimeter, "mid" : (a - u * r) * millimeter, "end" : (a + n) * millimeter });
    }
    skSolve(sk);
    return qSketchRegion(id);
}

// ------------------------------------------------------------------------------------------ P5

function buildPcCradle(context is Context, id is Id, d is map)
{
    const zBed = d.sheet; // top of the bottom panel
    const c = d.bodyClear;
    const x0 = d.pcX - c;
    const x1 = d.pcX + d.pcLX + c;
    const y0 = d.pcY - c;
    const y1 = d.pcY + d.pcWY + c;
    const zPc = zBed + d.railH; // PC underside
    const zClamp = zPc + d.pcH + d.padT; // clamp bar underside
    const zLip = zPc + d.cradleH;
    const xl = x0 - d.lipT;
    const xr = x1 + d.lipT;
    const xm = (x0 + x1) / 2;
    const yf = y0 - d.holderWallT; // front face of the front wall
    const yw = (yf + y0) / 2; // insert line in the front wall
    const yb = d.backCleatY - BACK_CLEAT_GAP;
    const boltXs = [x0 + d.railW, x1 - d.railW];
    if (yf < d.sheet + CLEAT_MARGIN)
        reportFeatureWarning(context, topId(id), "P5: front wall runs into the front panel: move the PC back or thin the wall");
    if (yb < y1)
        reportFeatureWarning(context, topId(id), "P5: the PC overlaps the back bottom cleat");
    if (d.railH < d.nutDepth + 1)
        reportFeatureWarning(context, topId(id), "P5: rails too thin for the nut traps");

    // Front piece: front wall with the clamp tower, rail under the PC front edge, corner lips on the port faces.
    // The PC's vertical corners are rounded (R ~3): a lip must wrap well past 3 to bear on the flat face.
    const fa = id + "front" + "add";
    block(context, fa + "wall", vector(xl, yf, zBed), vector(xr, y0, zLip));
    block(context, fa + "rail", vector(x0, y0, zBed), vector(x1, y0 + d.railW, zPc));
    block(context, fa + "lipL", vector(xl, y0, zBed), vector(x0, d.pcY + d.lipWrapFront, zLip));
    block(context, fa + "lipR", vector(x1, y0, zBed), vector(xr, d.pcY + d.lipWrapBackA, zLip));
    block(context, fa + "tower", vector(xm - d.clampW / 2, yf, zBed), vector(xm + d.clampW / 2, y0, zClamp));
    const fc = id + "front" + "cut";
    for (var i = 0; i < size(boltXs); i += 1)
        insertPocket(context, fc + ("insert" ~ i), vector(boltXs[i], yw, zBed), Z_DIR, d);
    insertPocket(context, fc + "clampInsert", vector(xm, yw, zClamp), -Z_DIR, d);
    const front = finishPart(context, id + "front", "P5a Mini PC cradle front");
    roundPrintVerticalEdges(context, id + "front" + "round", front, Z_DIR, EDGE_ROUND, "P5 front", topId(id));

    // Back piece: rail under the PC back edge and corner lips; the back bottom cleat stops the PC in +Y.
    // Rounded before the cuts so the nut trap corners stay sharp.
    const ba = id + "back" + "add";
    block(context, ba + "rail", vector(x0, y1 - d.railW, zBed), vector(x1, yb, zPc));
    block(context, ba + "lipL", vector(xl, d.pcY + d.pcWY - d.lipWrapFront, zBed), vector(x0, yb, zLip));
    block(context, ba + "lipR", vector(x1, d.pcY + d.pcWY - d.lipWrapBackB, zBed), vector(xr, yb, zLip));
    const back = joinPart(context, id + "back");
    roundPrintVerticalEdges(context, id + "back" + "round", back, Z_DIR, EDGE_ROUND, "P5 back", topId(id));
    const bc = id + "back" + "cut";
    const yn = y1 - d.railW / 2;
    for (var i = 0; i < size(boltXs); i += 1)
    {
        const hole = bc + ("hole" ~ i);
        rod(context, hole + "bore", vector(boltXs[i], yn, zBed - CUT_OVERSHOOT), vector(boltXs[i], yn, zPc + CUT_OVERSHOOT), d.boltHole);
        roundLeadIn(context, hole + "lead", vector(boltXs[i], yn, zBed), Z_DIR, d.boltHole, SCREW_LEAD_IN);
        nutTrap(context, bc + ("nut" ~ i), boltXs[i], yn, zPc, d);
    }
    carvePart(context, id + "back", back, "P5b Mini PC cradle back");

    // Clamp bar over the PC top: bolted into the front tower, its back leg screwed into the back bottom cleat
    const zCleat = d.sheet + d.cleatSize;
    const legY0 = d.backCleatY + CLEAT_MARGIN;
    const legY1 = d.backCleatY + d.cleatSize - CLEAT_MARGIN;
    const ys = (legY0 + legY1) / 2;
    const zBarTop = zClamp + d.clampT;
    if (zClamp - zCleat < LEG_FOOT + 1)
        reportFeatureWarning(context, topId(id), "P5: clamp leg too short for its screw counterbore");
    const ca = id + "clamp" + "add";
    block(context, ca + "bar", vector(xm - d.clampW / 2, yf, zClamp), vector(xm + d.clampW / 2, legY1, zBarTop));
    block(context, ca + "leg", vector(xm - d.clampW / 2, legY0, zCleat), vector(xm + d.clampW / 2, legY1, zClamp));
    const cc = id + "clamp" + "cut";
    // Printed on its side (the -X face on the bed): every hole is horizontal in print, a teardrop pointing +X. The #4 pan
    // head sits LEG_FOOT above the cleat at the bottom of its bore (the bar is too tall for a screw from its top face);
    // the bore guides the screw, so its seat keeps a flat annulus and only the bore mouth gets a lead-in.
    teardropHole(context, cc + "boltHole", vector(xm, yw, zClamp - CUT_OVERSHOOT), vector(xm, yw, zBarTop + CUT_OVERSHOOT), d.boltHole, X_DIR);
    teardropLeadIn(context, cc + "boltLead", vector(xm, yw, zBarTop), -Z_DIR, d.boltHole, SCREW_LEAD_IN, X_DIR);
    teardropHole(context, cc + "screwHole", vector(xm, ys, zCleat - CUT_OVERSHOOT), vector(xm, ys, zBarTop + CUT_OVERSHOOT), d.boltHole, X_DIR);
    teardropHole(context, cc + "screwHead", vector(xm, ys, zCleat + LEG_FOOT), vector(xm, ys, zBarTop + CUT_OVERSHOOT), d.headDia, X_DIR);
    teardropLeadIn(context, cc + "headLead", vector(xm, ys, zBarTop), -Z_DIR, d.headDia, SCREW_LEAD_IN, X_DIR);
    const clamp = finishPart(context, id + "clamp", "P5c Mini PC clamp bar");
    roundPrintVerticalEdges(context, id + "clamp" + "round", clamp, X_DIR, EDGE_ROUND, "P5 clamp bar", topId(id));
}

// ------------------------------------------------------------------------------------------ P6

function buildCableAnchor(context is Context, id is Id, d is map)
{
    // C clip holding the PinSim cable in line with the PC's lower +X USB port, just past the plug's end (cable along X).
    // The cable comes in through the U3 opening, passes over the plug, loops round to the right and runs straight
    // through the clip into the plug, so a pull on it stops at the clip. A pedestal brings the ring to the port's
    // height; two inserts from below (two M3 up through U6) keep it from turning.
    const rIn = d.anchorCableDia / 2;
    const rOut = rIn + d.anchorWall;
    const zRing = d.anchorZ;
    const zBaseTop = zRing - rIn - CLIP_FLOOR;
    const x0 = d.anchorX;
    const x1 = d.anchorX + d.anchorLen;
    const yc = d.anchorY;
    const halfW = d.holderWallT / 2;
    if (zBaseTop < d.sheet + d.insertDepth + BOSS_FLOOR)
        reportFeatureWarning(context, topId(id), "P6: the ring is too low for the insert pockets under it");
    if (x0 < d.pcX + d.pcLX + d.anchorPlugRoom)
        reportFeatureWarning(context, topId(id), "P6: the anchor starts within the USB plug's length past the PC");
    const boltXs = anchorBoltXs(d);
    if (boltXs[1] - boltXs[0] < d.insertDia + MIN_ANCHOR_INSERT_GAP || boltXs[0] - x0 < d.insertDia / 2 + MIN_ANCHOR_INSERT_GAP)
        reportFeatureWarning(context, topId(id), "P6: too short for two inserts: lengthen anchorLen");
    const a = id + "add";
    block(context, a + "base", vector(x0, yc - halfW, d.sheet), vector(x1, yc + halfW, zBaseTop));
    rod(context, a + "ring", vector(x0, yc, zRing), vector(x1, yc, zRing), 2 * rOut);
    const k = id + "cut";
    rod(context, k + "bore", vector(x0 - CUT_OVERSHOOT, yc, zRing), vector(x1 + CUT_OVERSHOOT, yc, zRing), 2 * rIn);
    const mouth = CLIP_MOUTH_RATIO * d.anchorCableDia;
    block(context, k + "mouth", vector(x0 - CUT_OVERSHOOT, yc - mouth / 2, zRing), vector(x1 + CUT_OVERSHOOT, yc + mouth / 2, zRing + rOut + CUT_OVERSHOOT));
    for (var i = 0; i < size(boltXs); i += 1)
        teardropInsertPocket(context, k + ("insert" ~ i), vector(boltXs[i], yc, d.sheet), Z_DIR, X_DIR, d);
    const anchor = finishPart(context, id, "P6 Cable anchor");
    roundPrintVerticalEdges(context, id + "round", anchor, X_DIR, SMALL_EDGE_ROUND, "P6", topId(id));
}

/** X of P6's two M3 bolts (U6 holes at Y anchorY): a quarter of the anchor's length in from each end. */
function anchorBoltXs(d is map) returns array
{
    return [d.anchorX + d.anchorLen / 4, d.anchorX + 3 * d.anchorLen / 4];
}

// ------------------------------------------------------------------------------------------ References

/** Warns if the buck converter footprint runs into the right side panel or the back bottom cleat (not modelled here). */
function checkBuckConverterRoom(context is Context, id is Id, d is map)
{
    // The ears' holes must sit on the U6 pilots (shell buckSlotX1 / buckSlotX2) for the wood screws from above.
    const xMid = d.buckX + d.buckLX / 2;
    const holes = [xMid - d.buckHoleSpacing / 2, xMid + d.buckHoleSpacing / 2];
    for (var i = 0; i < 2; i += 1)
    {
        if (abs(holes[i] - U6_BUCK_HOLES_X[i]) > BUCK_HOLE_TOLERANCE)
            reportFeatureWarning(context, topId(id), "Buck converter: mounting hole at X " ~ holes[i] ~ " is off the U6 hole at " ~ U6_BUCK_HOLES_X[i]);
    }
    if (d.buckX + d.buckLX > d.unitWidth - d.sheet - CLEAT_MARGIN)
        reportFeatureWarning(context, topId(id), "Buck converter runs into the right side panel");
    if (d.buckY + d.buckWY > d.backCleatY - CLEAT_MARGIN)
        reportFeatureWarning(context, topId(id), "Buck converter runs into the back bottom cleat");
}

/**
 * Warns if the M3 x 10 screws up through U6 leave under MIN_TIP_ROOM at the bottom of an insert pocket, or poke out
 * of the P5 back rail top (the PC's underside) past its nut.
 */
function checkU6Screws(context is Context, id is Id, d is map)
{
    const tipZ = U6_SCREW_LENGTH; // the head sits on U6's underside, Z 0
    if (d.sheet + d.insertDepth - tipZ < MIN_TIP_ROOM)
        reportFeatureWarning(context, topId(id), "M3 x " ~ U6_SCREW_LENGTH ~ " through U6: tip under " ~ MIN_TIP_ROOM ~ " mm from the insert pocket bottom");
    if (d.sheet + d.railH < tipZ - SAME_POINT_TOLERANCE / millimeter)
        reportFeatureWarning(context, topId(id), "P5: the M3 x " ~ U6_SCREW_LENGTH ~ " tip pokes out of the back rail into the PC: raise railH");
}

/** The feature's own id: warnings reported on a sub-operation id do not show on the feature. */
function topId(id is Id) returns Id
{
    return makeId(id[0]);
}

/**
 * A label for a body of this feature: its name if readable, else its bounding box centre (names set earlier in the
 * same feature cannot be read back there).
 */
function bodyName(context is Context, body is Query) returns string
{
    try
    {
        return getProperty(context, { "entity" : body, "propertyType" : PropertyType.NAME });
    }
    catch (e)
    {
        const bounds = evBox3d(context, { "topology" : body, "tight" : true });
        const c = (bounds.minCorner + bounds.maxCorner) / 2 / millimeter;
        return "the holders part centred at (" ~ round(c[0]) ~ ", " ~ round(c[1]) ~ ", " ~ round(c[2]) ~ ")";
    }
}

/**
 * Reference bodies for the bought parts. Warns if the buck converter body collides with any of `others` (bodies
 * that are not the converter itself).
 */
function buildReferences(context is Context, id is Id, d is map, others is Query)
{
    const zPc = d.sheet + d.railH;
    block(context, id + "pc", vector(d.pcX, d.pcY, zPc), vector(d.pcX + d.pcLX, d.pcY + d.pcWY, zPc + d.pcH));
    setProperty(context, { "entities" : qCreatedBy(id + "pc", EntityType.BODY), "propertyType" : PropertyType.NAME, "value" : "REF Beelink" });
    block(context, id + "buck" + "body", vector(d.buckX, d.buckY, d.sheet), vector(d.buckX + d.buckLX, d.buckY + d.buckWY, d.sheet + d.buckH));
    // Mounting ears at both ends (holes on the X axis, buckHoleSpacing apart), on U6
    const earLen = (d.buckEarSpan - d.buckLX) / 2;
    const yMid = d.buckY + d.buckWY / 2;
    block(context, id + "buck" + "ears", vector(d.buckX - earLen, yMid - BUCK_EAR_W / 2, d.sheet),
        vector(d.buckX + d.buckLX + earLen, yMid + BUCK_EAR_W / 2, d.sheet + BUCK_EAR_T));
    opBoolean(context, id + "buckUnion", { "tools" : qCreatedBy(id + "buck", EntityType.BODY), "operationType" : BooleanOperationType.UNION });
    const buck = qCreatedBy(id + "buck", EntityType.BODY);
    setProperty(context, { "entities" : buck, "propertyType" : PropertyType.NAME, "value" : "REF 12V buck converter" });
    // Checked body by body: reading the name of an evCollision target body fails inside a feature.
    for (var body in evaluateQuery(context, qSubtraction(others, buck)))
    {
        for (var clash in evCollision(context, { "tools" : buck, "targets" : body }))
        {
            const clashType = clash["type"]; // `type` is a keyword: no dot access
            if (clashType == ClashType.INTERFERE || clashType == ClashType.TARGET_IN_TOOL || clashType == ClashType.TOOL_IN_TARGET)
            {
                reportFeatureWarning(context, topId(id), "REF 12V buck converter collides with " ~ bodyName(context, body));
                break;
            }
        }
    }
}

annotation { "Feature Type Name" : "Holders",
        "Feature Type Description" : "Arcade build B interior holders: P10 handhold cups, P5 mini PC cradle, P6 cable anchor, plus reference bodies (mini PC, 12 V buck converter)." }
export const holders = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Shell and hardware", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Sheet thickness" }
            isLength(definition.sheet, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "Unit width" }
            isLength(definition.unitWidth, { (millimeter) : [100, 482.6, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Cleat size (square)" }
            isLength(definition.cleatSize, { (millimeter) : [5, 12, 40] } as LengthBoundSpec);
            annotation { "Name" : "Back cleat front face Y" }
            isLength(definition.backCleatY, { (millimeter) : [50, 132.84, 500] } as LengthBoundSpec);
            annotation { "Name" : "M3 insert hole diameter" }
            isLength(definition.insertDia, { (millimeter) : [2, 4.7, 10] } as LengthBoundSpec);
            annotation { "Name" : "M3 insert hole depth" }
            isLength(definition.insertDepth, { (millimeter) : [2, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "M3 clearance hole" }
            isLength(definition.boltHole, { (millimeter) : [2, 3.4, 10] } as LengthBoundSpec);
            annotation { "Name" : "Screw head diameter (countersink / counterbore)" }
            isLength(definition.headDia, { (millimeter) : [3, 6.6, 15] } as LengthBoundSpec);
            annotation { "Name" : "M3 nut trap across flats" }
            isLength(definition.nutAF, { (millimeter) : [3, 5.9, 15] } as LengthBoundSpec);
            annotation { "Name" : "M3 nut trap depth" }
            isLength(definition.nutDepth, { (millimeter) : [1, 2.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "Clearance around bought parts (per side)" }
            isLength(definition.bodyClear, { (millimeter) : [0, 0.5, 3] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P10 handhold cups", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Slot centre Y (= shell handholdY)" }
            isLength(definition.slotY, { (millimeter) : [0, 80, 500] } as LengthBoundSpec);
            annotation { "Name" : "Slot centre Z (= shell handholdZ)" }
            isLength(definition.slotZ, { (millimeter) : [0, 62, 500] } as LengthBoundSpec);
            annotation { "Name" : "Slot length (Y) (= shell handholdLength)" }
            isLength(definition.slotL, { (millimeter) : [10, 90, 300] } as LengthBoundSpec);
            annotation { "Name" : "Slot height (Z) (= shell handholdHeight)" }
            isLength(definition.slotH, { (millimeter) : [5, 36, 100] } as LengthBoundSpec);
            annotation { "Name" : "Cup depth behind the panel (finger room + wall)" }
            isLength(definition.cupDepth, { (millimeter) : [5, 33, 100] } as LengthBoundSpec);
            annotation { "Name" : "Cup wall" }
            isLength(definition.cupWall, { (millimeter) : [1.2, 3, 10] } as LengthBoundSpec);
            annotation { "Name" : "Cavity margin around the slot" }
            isLength(definition.cupMargin, { (millimeter) : [0, 1, 10] } as LengthBoundSpec);
            annotation { "Name" : "Finger hook room above the slot" }
            isLength(definition.hookRise, { (millimeter) : [0, 11, 40] } as LengthBoundSpec);
            annotation { "Name" : "Cavity corner radius (keeps the slot inside the cavity)" }
            isLength(definition.cavityR, { (millimeter) : [0.5, 15, 50] } as LengthBoundSpec);
            annotation { "Name" : "Cavity closed-end radius (scoop; under the corner radius)" }
            isLength(definition.endRadius, { (millimeter) : [0.5, 14.5, 50] } as LengthBoundSpec);
            annotation { "Name" : "Mouth land: slot faces continued into the cup" }
            isLength(definition.mouthLand, { (millimeter) : [0, 1, 10] } as LengthBoundSpec);
            annotation { "Name" : "Mouth fillet radius (land into the 45 deg flare)" }
            isLength(definition.mouthRadius, { (millimeter) : [0.5, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Mouth ridge fillet radius (flare into the walls / end scoop)" }
            isLength(definition.ridgeRadius, { (millimeter) : [0, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "Rim / lobe plate thickness" }
            isLength(definition.flangeT, { (millimeter) : [1.5, 4, 20] } as LengthBoundSpec);
            annotation { "Name" : "Bolt rows: twice their distance above/below the cup" }
            isLength(definition.flangeExt, { (millimeter) : [5, 12, 40] } as LengthBoundSpec);
            annotation { "Name" : "Rim width around the cup" }
            isLength(definition.flangeSide, { (millimeter) : [0, 2, 40] } as LengthBoundSpec);
            annotation { "Name" : "Bolt spacing (Y)" }
            isLength(definition.cupBoltSpacing, { (millimeter) : [5, 86, 300] } as LengthBoundSpec);
            annotation { "Name" : "Insert lobe diameter (boss and panel contact)" }
            isLength(definition.bossDia, { (millimeter) : [4, 11, 20] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "Cradle and clamp (P5)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Wall / lip height above the device bottom" }
            isLength(definition.cradleH, { (millimeter) : [2, 12, 60] } as LengthBoundSpec);
            annotation { "Name" : "Insert wall / tower thickness" }
            isLength(definition.holderWallT, { (millimeter) : [4, 8, 30] } as LengthBoundSpec);
            annotation { "Name" : "Corner lip thickness" }
            isLength(definition.lipT, { (millimeter) : [1.2, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Pad under the clamp bars" }
            isLength(definition.padT, { (millimeter) : [0, 1, 10] } as LengthBoundSpec);
            annotation { "Name" : "Clamp bar width" }
            isLength(definition.clampW, { (millimeter) : [8, 20, 60] } as LengthBoundSpec);
            annotation { "Name" : "Clamp bar thickness" }
            isLength(definition.clampT, { (millimeter) : [2, 6, 20] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "P5 mini PC", "Collapsed By Default" : true }
        {
            annotation { "Name" : "PC min X" }
            isLength(definition.pcX, { (millimeter) : [0, 110, 500] } as LengthBoundSpec);
            annotation { "Name" : "PC min Y" }
            isLength(definition.pcY, { (millimeter) : [0, 15, 500] } as LengthBoundSpec);
            annotation { "Name" : "PC size X (port faces at both ends)" }
            isLength(definition.pcLX, { (millimeter) : [20, 102.5, 400] } as LengthBoundSpec);
            annotation { "Name" : "PC size Y" }
            isLength(definition.pcWY, { (millimeter) : [20, 115.4, 400] } as LengthBoundSpec);
            annotation { "Name" : "PC height" }
            isLength(definition.pcH, { (millimeter) : [10, 39.9, 200] } as LengthBoundSpec);
            annotation { "Name" : "Rail height (vent gap under the PC; sheet + rail = M3 screw length)" }
            isLength(definition.railH, { (millimeter) : [1, 4.84, 20] } as LengthBoundSpec);
            annotation { "Name" : "Rail width under the PC" }
            isLength(definition.railW, { (millimeter) : [4, 12, 40] } as LengthBoundSpec);
            annotation { "Name" : "Lip wrap onto the PC front face (-X, both ends; its openings start 17 up)" }
            isLength(definition.lipWrapFront, { (millimeter) : [0.5, 12, 30] } as LengthBoundSpec);
            annotation { "Name" : "Lip wrap onto the PC back face (+X), P5a end (lower USB 8.8 in, 8.4 up)" }
            isLength(definition.lipWrapBackA, { (millimeter) : [0.5, 6.5, 30] } as LengthBoundSpec);
            annotation { "Name" : "Lip wrap onto the PC back face (+X), P5b end (passes under the DC jack)" }
            isLength(definition.lipWrapBackB, { (millimeter) : [0.5, 12, 30] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "12 V buck converter (reference only, on the bottom panel)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Buck converter body min X" }
            isLength(definition.buckX, { (millimeter) : [0, 397.5, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter body min Y" }
            isLength(definition.buckY, { (millimeter) : [0, 62.5, 500] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter body length X (ears and wires at the X ends)" }
            isLength(definition.buckLX, { (millimeter) : [5, 45, 300] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter width Y" }
            isLength(definition.buckWY, { (millimeter) : [5, 25, 300] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter height (Z)" }
            isLength(definition.buckH, { (millimeter) : [5, 20, 200] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter length over the ears" }
            isLength(definition.buckEarSpan, { (millimeter) : [5, 58, 300] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter mounting hole spacing (U6 holes X 394.5 / 445.5)" }
            isLength(definition.buckHoleSpacing, { (millimeter) : [5, 51, 300] } as LengthBoundSpec);
        }


        annotation { "Group Name" : "P6 cable anchor", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Anchor min X (past the USB plug's end)" }
            isLength(definition.anchorX, { (millimeter) : [0, 250, 500] } as LengthBoundSpec);
            annotation { "Name" : "Anchor centre Y (the PC's lower +X USB port)" }
            isLength(definition.anchorY, { (millimeter) : [0, 31, 500] } as LengthBoundSpec);
            annotation { "Name" : "Ring centre Z (the lower USB port's height)" }
            isLength(definition.anchorZ, { (millimeter) : [10, 19.5, 100] } as LengthBoundSpec);
            annotation { "Name" : "Anchor length (X)" }
            isLength(definition.anchorLen, { (millimeter) : [4, 18, 60] } as LengthBoundSpec);
            annotation { "Name" : "USB plug length past the PC's side (incl. its strain relief)" }
            isLength(definition.anchorPlugRoom, { (millimeter) : [10, 35, 80] } as LengthBoundSpec);
            annotation { "Name" : "Cable diameter" }
            isLength(definition.anchorCableDia, { (millimeter) : [2, 4.5, 20] } as LengthBoundSpec);
            annotation { "Name" : "Clip wall" }
            isLength(definition.anchorWall, { (millimeter) : [1, 1.6, 5] } as LengthBoundSpec);
        }

        annotation { "Name" : "Show reference bodies", "Default" : true }
        definition.showRefs is boolean;
    }
    {
        const d = inMillimeters(definition);
        var stage = new box("start");
        try
        {
            stage[] = "P10 handhold cups";
            buildHandholdCups(context, id + "p1", d);
            stage[] = "P5 mini PC cradle";
            buildPcCradle(context, id + "p8", d);
            stage[] = "P6 cable anchor";
            buildCableAnchor(context, id + "p16", d);
            checkBuckConverterRoom(context, id + "buck", d);
            checkU6Screws(context, id + "screws", d);
            if (d.showRefs)
            {
                stage[] = "references";
                buildReferences(context, id + "ref", d, qCreatedBy(id, EntityType.BODY));
            }
        }
        catch (e)
        {
            throw regenError("Holders failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
