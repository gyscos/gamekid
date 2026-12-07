FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Build B rigid joint between the screen unit and the PinSim box: 4 hidden #8-32 bolts.
 *
 * World frame = unit frame (see build-b-spec.md): X right, Y backwards (0 = U3 front face), Z up
 * (0 = underside of U6). Everything is modelled in its installed position.
 *
 * Each bolt, from the inside of the unit forwards: socket head screw, large washer on U3's inside face (on the
 * shell's P8 bolt block, `highBackingT` thick, for the high pair, with longer screws), U3,
 * P15 printed spacer in the 2 mm gap (its bore fits over the T-nut barrel), PinSim back panel, #8-32
 * four-prong T-nut whose flange sits on the PinSim back panel's inside face (pulled in with a screw and washers).
 * The PinSim is built from the same ~5.1 board as the unit (its laser files are for 6.35), so the 8 mm barrel
 * sticks out past back panel + gap: U3's joint holes are as wide as the spacer bore and take the barrel tips.
 * The screw heads are reached with a long hex driver along +Y through the back opening (U7 off).
 *
 * Bolt positions (X from the left outer face, mirrored about the centre; Z) use the same parameter names and
 * defaults as the shell's U3 holes: jointBoltHighX / jointBoltHighZ / jointBoltLowX / jointBoltLowZ /
 * jointBoltClearance.
 */

/** mm: minimum radial ring width of the P15 spacer around the T-nut barrel. */
const MIN_SPACER_RING = 4;
/** mm: minimum gap between a T-nut barrel tip inside U3's hole and U3's inside face (the washer). */
const MIN_BARREL_WASHER_GAP = 1;
/** Minimum thread engagement in the T-nut, in screw diameters. */
const MIN_ENGAGEMENT_DIAMETERS = 1.5;
/** mm: depth of the 45 deg lead-in chamfer on screw entries and bores (the mouth is d + 2 x this). */
const SCREW_LEAD_IN = 0.5;
/** mm: 45 deg lead-in chamfer at heat-set insert pocket mouths (centres the insert's pilot). */
const INSERT_LEAD_IN = 0.4;
/** mm: fillet radius on the edges that are vertical in print. */
const ROUND_RADIUS = 1;
/** mm: fillet radius on thin features (another vertical edge of a shared face within THIN_FEATURE). */
const THIN_ROUND_RADIUS = 0.5;
/** mm: see THIN_ROUND_RADIUS. */
const THIN_FEATURE = 2.5;
/** mm: vertical edges shorter than this (a few layers) stay sharp. */
const MIN_ROUND_EDGE = 1;

function mm3(x is number, y is number, z is number) returns Vector
{
    return vector(x, y, z) * millimeter;
}

// Axis-aligned box between two corners given in mm.
function boxMM(context is Context, id is Id, lo is array, hi is array)
{
    fCuboid(context, id, { "corner1" : mm3(lo[0], lo[1], lo[2]), "corner2" : mm3(hi[0], hi[1], hi[2]) });
}

// Cylinder along Y at (x, z), diameter dia, from y0 to y1 (mm).
function cylY(context is Context, id is Id, x is number, z is number, dia is number, y0 is number, y1 is number)
{
    fCylinder(context, id, { "bottomCenter" : mm3(x, y0, z), "topCenter" : mm3(x, y1, z), "radius" : dia / 2 * millimeter });
}

function subtractBodies(context is Context, id is Id, targets is Query, tools is Query)
{
    opBoolean(context, id, { "targets" : targets, "tools" : tools, "operationType" : BooleanOperationType.SUBTRACTION });
}

function nameBodies(context is Context, q is Query, name is string, col is Color)
{
    setProperty(context, { "entities" : q, "propertyType" : PropertyType.NAME, "value" : name });
    setProperty(context, { "entities" : q, "propertyType" : PropertyType.APPEARANCE, "value" : col });
}

// Lengths of the definition as plain numbers in mm; other values unchanged.
function inMillimeters(definition is map) returns map
{
    var m = {};
    for (var k, v in definition)
        m[k] = (v is ValueWithUnits) ? v / millimeter : v;
    return m;
}

/** Tube along Y at (x, z) from y0 to y1 (mm); returns the body. */
function tubeY(context is Context, id is Id, x is number, z is number, outerDia is number, innerDia is number, y0 is number, y1 is number) returns Query
{
    cylY(context, id + "outer", x, z, outerDia, y0, y1);
    cylY(context, id + "inner", x, z, innerDia, y0 - 1, y1 + 1);
    const body = qCreatedBy(id + "outer", EntityType.BODY);
    subtractBodies(context, id + "sub", body, qCreatedBy(id + "inner", EntityType.BODY));
    return body;
}

/** Two coaxial cylinders along Y fused into one body, with an optional bore (0 = none); returns the body. */
function steppedY(context is Context, id is Id, x is number, z is number, steps is array, boreDia is number) returns Query
{
    cylY(context, id + "a", x, z, steps[0].dia, steps[0].y0, steps[0].y1);
    cylY(context, id + "b", x, z, steps[1].dia, steps[1].y0, steps[1].y1);
    const body = qUnion([qCreatedBy(id + "a", EntityType.BODY), qCreatedBy(id + "b", EntityType.BODY)]);
    opBoolean(context, id + "fuse", {
                "tools" : body,
                "operationType" : BooleanOperationType.UNION
            });
    if (boreDia > 0)
    {
        const y0 = min(steps[0].y0, steps[1].y0) - 1;
        const y1 = max(steps[0].y1, steps[1].y1) + 1;
        cylY(context, id + "bore", x, z, boreDia, y0, y1);
        subtractBodies(context, id + "sub", body, qCreatedBy(id + "bore", EntityType.BODY));
    }
    return body;
}

/** The 4 bolt centres (X, Z in mm) with a label each: high pair mirrored about the centre, low pair likewise. */
function jointBolts(d is map) returns array
{
    return [
            { "label" : "high L", "x" : d.jointBoltHighX, "z" : d.jointBoltHighZ, "isHigh" : true },
            { "label" : "high R", "x" : d.unitW - d.jointBoltHighX, "z" : d.jointBoltHighZ, "isHigh" : true },
            { "label" : "low L", "x" : d.jointBoltLowX, "z" : d.jointBoltLowZ, "isHigh" : false },
            { "label" : "low R", "x" : d.unitW - d.jointBoltLowX, "z" : d.jointBoltLowZ, "isHigh" : false }
        ];
}

/** Y levels of one bolt's joint stack (mm): the high pair's washer sits on the P8 bolt block. */
function stackLevels(d is map, isHigh is boolean) returns map
{
    const pinsimInner = -d.gap - d.pinsimBackT; // PinSim back panel inside face
    const washerSeat = d.sheetT + (isHigh ? d.highBackingT : 0);
    const washerTop = washerSeat + d.washerT; // under the screw head
    return {
            "pinsimInner" : pinsimInner,
            "washerSeat" : washerSeat,
            "flangeBack" : pinsimInner - d.tnutFlangeT,
            "barrelTip" : pinsimInner + d.tnutBarrelLength,
            "washerTop" : washerTop,
            "headTop" : washerTop + d.headHeight,
            "screwTip" : washerTop - (isHigh ? d.highScrewLength : d.screwLength),
            "spacerBore" : d.tnutBarrelDiameter + d.spacerBoreClearance
        };
}

/** Gap (mm) between a circle (cx, cz, r) and an axis-aligned rectangle; negative when they overlap. */
function circleRectGap(cx is number, cz is number, r is number, x0 is number, z0 is number, x1 is number, z1 is number) returns number
{
    const dx = max(max(x0 - cx, cx - x1), 0);
    const dz = max(max(z0 - cz, cz - z1), 0);
    return sqrt(dx * dx + dz * dz) - r;
}

function fmt(v is number) returns string
{
    return toString(roundToPrecision(v, 2));
}

/** Edges of body lying in plane `face` within reach (mm) of centre: the mouth of a hole through that face. */
function mouthEdges(context is Context, body is Query, face is Plane, centre is Vector, reach is number) returns Query
{
    var edges = [];
    for (var e in evaluateQuery(context, qCoincidesWithPlane(qOwnedByBody(body, EntityType.EDGE), face)))
        if (evDistance(context, { "side0" : e, "side1" : centre }).distance < reach * millimeter)
            edges = append(edges, e);
    return qUnion(edges);
}

/** 45 deg chamfer of width (mm) on edges; returns the warning messages (none when it is done). */
function chamferWarnings(context is Context, id is Id, edges is Query, width is number, label is string) returns array
{
    if (isQueryEmpty(context, edges))
        return [label ~ ": no edges found, not chamfered"];
    var isDone = false;
    try silent
    {
        opChamfer(context, id, { "entities" : edges, "chamferType" : ChamferType.EQUAL_OFFSETS, "width" : width * millimeter });
        isDone = true;
    }
    return isDone ? [] : [label ~ ": chamfer failed"];
}

/** The edges of `edges` passing through any of the points. */
function edgesThrough(edges is Query, points is array) returns Query
{
    var q = [];
    for (var p in points)
        q = append(q, qContainsPoint(edges, p));
    return qUnion(q);
}

/** Whether another edge of `others` on one of edge's faces lies within THIN_FEATURE of it. */
function isThinFeature(context is Context, edge is Query, others is Query) returns boolean
{
    const faces = qAdjacent(edge, AdjacencyType.EDGE, EntityType.FACE);
    const near = qSubtraction(qIntersection([qAdjacent(faces, AdjacencyType.EDGE, EntityType.EDGE), others]), edge);
    if (isQueryEmpty(context, near))
        return false;
    return evDistance(context, { "side0" : edge, "side1" : near }).distance < THIN_FEATURE * millimeter;
}

/**
 * Fillets the convex edges of body running along axis (vertical in print): ROUND_RADIUS, or THIN_ROUND_RADIUS on
 * thin features (isThinFeature). Concave edges stay sharp (they meet square parts: PCB corners, S1 notches, corner
 * strips), and so do edges shorter than MIN_ROUND_EDGE. Each radius goes in one operation when Onshape accepts it,
 * otherwise edge by edge, falling back to THIN_ROUND_RADIUS. Returns the warning messages (edges left sharp).
 */
function roundPrintVerticalEdges(context is Context, id is Id, body is Query, axis is Vector, label is string) returns array
{
    const alongAxis = qParallelEdges(qOwnedByBody(body, EntityType.EDGE), axis);
    var convex = [];
    for (var edge in evaluateQuery(context, alongAxis))
        if (evEdgeConvexity(context, { "edge" : edge }) == EdgeConvexityType.CONVEX &&
            evLength(context, { "entities" : edge }) >= MIN_ROUND_EDGE * millimeter)
            convex = append(convex, edge);
    const radii = [ROUND_RADIUS, THIN_ROUND_RADIUS];
    var points = [[], []]; // edge midpoints per radius: they stay on their edges while the others are rounded
    for (var edge in convex)
    {
        const k = isThinFeature(context, edge, qUnion(convex)) ? 1 : 0;
        points[k] = append(points[k], evEdgeTangentLine(context, { "edge" : edge, "parameter" : 0.5 }).origin);
    }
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
            continue;
        for (var i = 0; i < size(points[k]); i += 1)
        {
            var isDone = false;
            for (var j = k; j < size(radii) && !isDone; j += 1)
            {
                try silent
                {
                    opFillet(context, id + ("edge" ~ k ~ "_" ~ i ~ "_" ~ j), { "entities" : edgesThrough(alongAxis, [points[k][i]]),
                                "radius" : radii[j] * millimeter });
                    isDone = true;
                }
            }
            if (!isDone)
                failed += 1;
        }
    }
    return failed == 0 ? [] : [label ~ ": " ~ failed ~ " vertical edge(s) left sharp (fillet failed)"];
}

/** Rule checks of the hardware stack and of each bolt's surroundings; returns the warning messages. */
function jointWarnings(d is map, bolts is array) returns array
{
    var w = [];
    const lv = stackLevels(d, false);
    const barrelIntoU3 = d.tnutBarrelLength - d.pinsimBackT - d.gap;
    if (barrelIntoU3 > 1e-6 && d.jointBoltClearance < lv.spacerBore - 1e-6)
        w = append(w, "T-nut barrel tip goes " ~ fmt(barrelIntoU3) ~ " into U3 but U3's hole (" ~ fmt(d.jointBoltClearance) ~ ") is narrower than the barrel bore (" ~ fmt(lv.spacerBore) ~ "): its tip hits U3");
    if (barrelIntoU3 > d.sheetT - MIN_BARREL_WASHER_GAP + 1e-6)
        w = append(w, "T-nut barrel tip comes within " ~ fmt(d.sheetT - barrelIntoU3) ~ " of U3's inside face (washer)");
    if ((d.spacerOD - lv.spacerBore) / 2 < MIN_SPACER_RING - 1e-6)
        w = append(w, "P15 spacer ring is " ~ fmt((d.spacerOD - lv.spacerBore) / 2) ~ " wide (min " ~ MIN_SPACER_RING ~ "): enlarge spacerOD");
    if (d.jointBoltClearance <= d.screwDiameter || d.washerID <= d.screwDiameter)
        w = append(w, "U3 clearance hole or washer bore is not larger than the screw");
    for (var isHigh in [true, false])
    {
        const pair = isHigh ? "High screws: " : "Low screws: ";
        const levels = stackLevels(d, isHigh);
        const engagement = min(levels.barrelTip, levels.washerTop) - max(levels.screwTip, levels.flangeBack);
        if (engagement < MIN_ENGAGEMENT_DIAMETERS * d.screwDiameter)
            w = append(w, pair ~ "too short: " ~ fmt(engagement) ~ " of thread in the T-nut");
        if (levels.flangeBack - levels.screwTip > d.screwTipRoom)
            w = append(w, pair ~ "tip sticks out " ~ fmt(levels.flangeBack - levels.screwTip) ~ " past the T-nut inside the PinSim (room " ~ fmt(d.screwTipRoom) ~ ")");
    }

    const margin = d.edgeMargin;
    const flangeR = d.tnutFlangeDiameter / 2;
    const washerR = d.washerOD / 2;
    const driverR = d.driverDiameter / 2;
    const openingX0 = d.sheetT + d.cleatSize;
    const openingX1 = d.unitW - d.sheetT - d.cleatSize;
    for (var b in bolts)
    {
        const at = "Bolt " ~ b.label ~ ": ";
        // Inside the PinSim (T-nut flange on the back panel's inside face)
        if (b.z - flangeR < d.pinsimBottomT + margin)
            w = append(w, at ~ "T-nut flange within " ~ fmt(b.z - flangeR - d.pinsimBottomT) ~ " of the PinSim bottom panel");
        if (min(b.x, d.unitW - b.x) - flangeR < d.pinsimSideT + margin)
            w = append(w, at ~ "T-nut flange too close to a PinSim side panel / its joint tabs");
        if (b.z + flangeR > d.pinsimTopInnerZ - margin)
            w = append(w, at ~ "T-nut flange runs into the PinSim top panel");
        const toCable = sqrt((b.x - d.usbX) ^ 2 + (b.z - d.pinsimHoleZ) ^ 2) - flangeR - d.pinsimHoleD / 2;
        if (toCable < margin)
            w = append(w, at ~ "T-nut flange too close to the PinSim cable hole");
        // Inside the unit (washer on U3's inside face)
        if (b.z - washerR < d.sheetT + margin)
            w = append(w, at ~ "washer too close to U6 (bottom)");
        if (min(b.x, d.unitW - b.x) - washerR < d.sheetT + margin)
            w = append(w, at ~ "washer too close to a side panel");
        if (!b.isHigh && b.z + washerR > d.u3Height - margin)
            w = append(w, at ~ "washer reaches U3's top / U4");
        const toOpening = sqrt((b.x - d.usbX) ^ 2 + (b.z - d.usbZ) ^ 2) - washerR - d.usbDiameter / 2;
        if (toOpening < margin)
            w = append(w, at ~ "washer within " ~ fmt(toOpening) ~ " of the U3 cable opening");
        // Driver along +Y through the back opening (inside the U7 cleats)
        if (b.x - driverR < openingX0 || b.x + driverR > openingX1 || b.z - driverR < d.sheetT + d.cleatSize)
            w = append(w, at ~ "no straight driver path past the U7 cleats");
    }
    return w;
}

/** Adds a warning for each named target body that the tools body interferes with. */
function collisionWarnings(context is Context, label is string, tools is Query, targets is map) returns array
{
    var w = [];
    for (var name, target in targets)
    {
        for (var clash in evCollision(context, { "tools" : tools, "targets" : target }))
        {
            const clashType = clash["type"]; // `type` is a keyword: no dot access
            if (clashType == ClashType.INTERFERE || clashType == ClashType.TARGET_IN_TOOL || clashType == ClashType.TOOL_IN_TARGET)
            {
                w = append(w, label ~ " collides with " ~ name);
                break;
            }
        }
    }
    return w;
}

/** REF panels: PinSim back (T-nut holes, cable hole) and U3 (clearance holes, cable opening). */
function buildPanels(context is Context, id is Id, d is map, bolts is array) returns map
{
    const refColor = color(0.8, 0.7, 0.55, 0.35);
    const pinId = id + "pin";
    boxMM(context, pinId + "body", [0, -d.gap - d.pinsimBackT, 0], [d.unitW, -d.gap, d.panelH]);
    for (var i = 0; i < size(bolts); i += 1)
        cylY(context, pinId + "cut" + ("b" ~ i), bolts[i].x, bolts[i].z, d.tnutHoleDiameter, -d.gap - d.pinsimBackT - 1, -d.gap + 1);
    cylY(context, pinId + "cut" + "cable", d.usbX, d.pinsimHoleZ, d.pinsimHoleD, -d.gap - d.pinsimBackT - 1, -d.gap + 1);
    const pinsim = qCreatedBy(pinId + "body", EntityType.BODY);
    subtractBodies(context, pinId + "sub", pinsim, qCreatedBy(pinId + "cut", EntityType.BODY));
    nameBodies(context, pinsim, "REF PinSim back panel", refColor);

    const u3Id = id + "u3";
    boxMM(context, u3Id + "body", [0, 0, 0], [d.unitW, d.sheetT, d.u3Height]);
    for (var i = 0; i < size(bolts); i += 1)
        cylY(context, u3Id + "cut" + ("b" ~ i), bolts[i].x, bolts[i].z, d.jointBoltClearance, -1, d.sheetT + 1);
    cylY(context, u3Id + "cut" + "usb", d.usbX, d.usbZ, d.usbDiameter, -1, d.sheetT + 1);
    const u3 = qCreatedBy(u3Id + "body", EntityType.BODY);
    subtractBodies(context, u3Id + "sub", u3, qCreatedBy(u3Id + "cut", EntityType.BODY));
    nameBodies(context, u3, "REF U3 front", refColor);
    return { "REF PinSim back panel" : pinsim, "REF U3 front" : u3 };
}

/** REF hardware of one bolt: screw, washer, T-nut; returns the bodies by role. */
function buildHardware(context is Context, id is Id, d is map, lv is map, b is map) returns map
{
    const steel = color(0.55, 0.57, 0.6);
    const screw = steppedY(context, id + "screw", b.x, b.z, [
                { "dia" : d.headDiameter, "y0" : lv.washerTop, "y1" : lv.headTop },
                { "dia" : d.screwDiameter, "y0" : lv.screwTip, "y1" : lv.washerTop + 0.01 }
            ], 0);
    nameBodies(context, screw, "REF #8-32 screw " ~ b.label, steel);
    const washer = tubeY(context, id + "washer", b.x, b.z, d.washerOD, d.washerID, lv.washerSeat, lv.washerTop);
    nameBodies(context, washer, "REF washer " ~ b.label, steel);
    const tnut = steppedY(context, id + "tnut", b.x, b.z, [
                { "dia" : d.tnutFlangeDiameter, "y0" : lv.flangeBack, "y1" : lv.pinsimInner },
                { "dia" : d.tnutBarrelDiameter, "y0" : lv.pinsimInner - 0.01, "y1" : lv.barrelTip }
            ], d.screwDiameter);
    nameBodies(context, tnut, "REF #8-32 T-nut " ~ b.label, steel);
    return { "screw" : screw, "washer" : washer, "tnut" : tnut };
}

function buildDocking(context is Context, id is Id, definition is map, stage is box)
{
    const d = inMillimeters(definition);
    const lv = stackLevels(d, false);
    const bolts = jointBolts(d);
    stage[] = "checks";
    var warnings = jointWarnings(d, bolts);

    stage[] = "spacers";
    var spacers = [];
    for (var i = 0; i < size(bolts); i += 1)
    {
        const spacer = tubeY(context, id + ("spacer" ~ i), bolts[i].x, bolts[i].z, d.spacerOD, lv.spacerBore, -d.gap, 0);
        // Lead-ins on both bore ends: the T-nut barrel enters from the PinSim side, the screw from U3's.
        var mouths = [];
        for (var y in [-d.gap, 0])
            mouths = append(mouths, mouthEdges(context, spacer, plane(mm3(0, y, 0), vector(0, 1, 0)), mm3(bolts[i].x, y, bolts[i].z),
                    lv.spacerBore / 2 + SCREW_LEAD_IN));
        warnings = concatenateArrays([warnings, chamferWarnings(context, id + ("spacerLeadIn" ~ i), qUnion(mouths), SCREW_LEAD_IN,
                    "P15 spacer " ~ bolts[i].label ~ " bore")]);
        nameBodies(context, spacer, "P15 Docking spacer " ~ bolts[i].label, color(0.85, 0.35, 0.1));
        spacers = append(spacers, spacer);
    }

    if (definition.showRefs)
    {
        stage[] = "reference panels";
        const panels = buildPanels(context, id + "ref", d, bolts);
        for (var i = 0; i < size(bolts); i += 1)
        {
            stage[] = "hardware " ~ bolts[i].label;
            const hw = buildHardware(context, id + ("hw" ~ i), d, stackLevels(d, bolts[i].isHigh), bolts[i]);
            const label = " " ~ bolts[i].label;
            stage[] = "collisions " ~ bolts[i].label;
            // Expected contacts left out: screw thread in the T-nut bore, T-nut barrel in the PinSim hole (press fit).
            warnings = concatenateArrays([warnings,
                        collisionWarnings(context, "P15 spacer" ~ label, spacers[i],
                            mergeMaps(panels, { "T-nut" : hw.tnut, "screw" : hw.screw, "washer" : hw.washer })),
                        collisionWarnings(context, "T-nut" ~ label, hw.tnut, { "REF U3 front" : panels["REF U3 front"], "washer" : hw.washer }),
                        collisionWarnings(context, "Screw" ~ label, hw.screw, mergeMaps(panels, { "washer" : hw.washer })),
                        collisionWarnings(context, "Washer" ~ label, hw.washer, { "REF U3 front" : panels["REF U3 front"] })
                    ]);
        }
    }
    if (definition.showDriverPaths)
    {
        stage[] = "driver paths";
        for (var i = 0; i < size(bolts); i += 1)
        {
            cylY(context, id + ("driver" ~ i), bolts[i].x, bolts[i].z, d.driverDiameter, stackLevels(d, bolts[i].isHigh).headTop,
                d.unitDepth);
            nameBodies(context, qCreatedBy(id + ("driver" ~ i), EntityType.BODY), "REF driver path " ~ bolts[i].label, color(0.2, 0.7, 0.3, 0.5));
        }
    }

    if (size(warnings) > 0)
        reportFeatureWarning(context, id, joinStrings(warnings, "; "));
}

function joinStrings(parts is array, separator is string) returns string
{
    var s = "";
    for (var i = 0; i < size(parts); i += 1)
        s = s ~ (i == 0 ? "" : separator) ~ parts[i];
    return s;
}

annotation { "Feature Type Name" : "Build B docking",
        "Feature Type Description" : "Rigid PinSim joint: 4 hidden #8-32 bolts through U3, P15 spacers and the PinSim back into T-nuts, in the unit frame." }
export const buildBDocking = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Frame", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Sheet thickness t (U3, U6, sides; 1/4 in ply 5.16)" }
            isLength(definition.sheetT, { (millimeter) : [4, 5.16, 10] } as LengthBoundSpec);
            annotation { "Name" : "Gap PinSim back to U3 front (= spacer thickness)" }
            isLength(definition.gap, { (millimeter) : [1, 2, 10] } as LengthBoundSpec);
            annotation { "Name" : "Unit / PinSim width" }
            isLength(definition.unitW, { (millimeter) : [100, 482.6, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Unit depth (U7 outer face Y)" }
            isLength(definition.unitDepth, { (millimeter) : [50, 150, 1000] } as LengthBoundSpec);
            annotation { "Name" : "U3 height (top, U4 rests on it)" }
            isLength(definition.u3Height, { (millimeter) : [50, 96.535, 300] } as LengthBoundSpec);
            annotation { "Name" : "U7 cleat size (back opening inset)" }
            isLength(definition.cleatSize, { (millimeter) : [0, 12, 50] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "PinSim box", "Collapsed By Default" : true }
        {
            annotation { "Name" : "PinSim back panel thickness (built from the unit's 5.1 board)" }
            isLength(definition.pinsimBackT, { (millimeter) : [3, 5.1, 20] } as LengthBoundSpec);
            annotation { "Name" : "PinSim back panel height" }
            isLength(definition.panelH, { (millimeter) : [50, 98.3, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim bottom panel thickness (S1, unit ply)" }
            isLength(definition.pinsimBottomT, { (millimeter) : [0, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "PinSim side panel thickness (back panel tabs inside)" }
            isLength(definition.pinsimSideT, { (millimeter) : [0, 6.35, 20] } as LengthBoundSpec);
            annotation { "Name" : "PinSim top panel underside Z at the back panel" }
            isLength(definition.pinsimTopInnerZ, { (millimeter) : [20, 90, 300] } as LengthBoundSpec);
            annotation { "Name" : "Room for the screw tip inside the PinSim" }
            isLength(definition.screwTipRoom, { (millimeter) : [0, 10, 100] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable hole Z" }
            isLength(definition.pinsimHoleZ, { (millimeter) : [5, 20.6, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable hole diameter" }
            isLength(definition.pinsimHoleD, { (millimeter) : [5, 21, 100] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Bolt layout (shared with the shell: jointBolt*)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "High bolts X from the outer side faces" }
            isLength(definition.jointBoltHighX, { (millimeter) : [0, 100, 1000] } as LengthBoundSpec);
            annotation { "Name" : "High bolts Z" }
            isLength(definition.jointBoltHighZ, { (millimeter) : [0, 69.25, 300] } as LengthBoundSpec);
            annotation { "Name" : "Low bolts X from the outer side faces" }
            isLength(definition.jointBoltLowX, { (millimeter) : [0, 26.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Low bolts Z" }
            isLength(definition.jointBoltLowZ, { (millimeter) : [0, 25, 300] } as LengthBoundSpec);
            annotation { "Name" : "U3 hole diameter (takes the T-nut barrel tip)" }
            isLength(definition.jointBoltClearance, { (millimeter) : [3, 6.8, 10] } as LengthBoundSpec);
            annotation { "Name" : "Min edge margin (flange, washer)" }
            isLength(definition.edgeMargin, { (millimeter) : [0, 2, 20] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Hardware (#8-32)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Screw major diameter" }
            isLength(definition.screwDiameter, { (millimeter) : [2, 4.17, 10] } as LengthBoundSpec);
            annotation { "Name" : "Screw length (under the head), low pair" }
            isLength(definition.screwLength, { (millimeter) : [5, 19.05, 100] } as LengthBoundSpec);
            annotation { "Name" : "Screw length (under the head), high pair (through the P8 bolt blocks)" }
            isLength(definition.highScrewLength, { (millimeter) : [5, 25.4, 100] } as LengthBoundSpec);
            annotation { "Name" : "P8 bolt block thickness behind U3 (high pair's washer seat)" }
            isLength(definition.highBackingT, { (millimeter) : [0, 8, 30] } as LengthBoundSpec);
            annotation { "Name" : "Screw head diameter" }
            isLength(definition.headDiameter, { (millimeter) : [3, 7, 20] } as LengthBoundSpec);
            annotation { "Name" : "Screw head height" }
            isLength(definition.headHeight, { (millimeter) : [1, 4.2, 20] } as LengthBoundSpec);
            annotation { "Name" : "Washer OD" }
            isLength(definition.washerOD, { (millimeter) : [5, 16, 50] } as LengthBoundSpec);
            annotation { "Name" : "Washer bore" }
            isLength(definition.washerID, { (millimeter) : [2, 4.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "Washer thickness" }
            isLength(definition.washerT, { (millimeter) : [0.3, 1.6, 5] } as LengthBoundSpec);
            annotation { "Name" : "PinSim hole for the T-nut barrel" }
            isLength(definition.tnutHoleDiameter, { (millimeter) : [3, 6.4, 15] } as LengthBoundSpec);
            annotation { "Name" : "T-nut barrel OD" }
            isLength(definition.tnutBarrelDiameter, { (millimeter) : [3, 6.4, 15] } as LengthBoundSpec);
            annotation { "Name" : "T-nut barrel length (from the flange)" }
            isLength(definition.tnutBarrelLength, { (millimeter) : [1, 8, 30] } as LengthBoundSpec);
            annotation { "Name" : "T-nut flange diameter" }
            isLength(definition.tnutFlangeDiameter, { (millimeter) : [5, 19, 40] } as LengthBoundSpec);
            annotation { "Name" : "T-nut flange thickness" }
            isLength(definition.tnutFlangeT, { (millimeter) : [0.3, 1.5, 5] } as LengthBoundSpec);
            annotation { "Name" : "Hex driver clearance diameter" }
            isLength(definition.driverDiameter, { (millimeter) : [1, 6, 30] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "P15 spacer", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Spacer OD" }
            isLength(definition.spacerOD, { (millimeter) : [5, 16, 50] } as LengthBoundSpec);
            annotation { "Name" : "Spacer bore clearance over the T-nut barrel" }
            isLength(definition.spacerBoreClearance, { (millimeter) : [0, 0.4, 5] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Cable opening (U3) and display", "Collapsed By Default" : true }
        {
            // Round U3 opening on the PinSim cable hole; same names and defaults as the shell feature.
            annotation { "Name" : "U3 cable opening centre X" }
            isLength(definition.usbX, { (millimeter) : [0, 241.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "U3 cable opening centre Z" }
            isLength(definition.usbZ, { (millimeter) : [5, 20.6, 300] } as LengthBoundSpec);
            annotation { "Name" : "U3 cable opening diameter" }
            isLength(definition.usbDiameter, { (millimeter) : [5, 25, 100] } as LengthBoundSpec);
            annotation { "Name" : "Show reference panels and hardware" }
            definition.showRefs is boolean;
            annotation { "Name" : "Show hex driver paths" }
            definition.showDriverPaths is boolean;
        }
    }
    {
        var stage = new box("parameters");
        try
        {
            buildDocking(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("Build B docking failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
