/*
 * P1 encoder tray: printed ASA tray holding the PinSim's CY-822B zero-delay USB encoder board.
 *
 * This file has no FeatureScript header: it is appended to docking.fs in the "Docking FS" Feature Studio
 * (upload = docking.fs + encoder_tray.fs + pinsim_bottom.fs) and reuses its helpers (mm3, boxMM, subtractBodies,
 * nameBodies, inMillimeters, fmt, joinStrings, circleRectGap, collisionWarnings, jointBolts, mouthEdges, chamferWarnings,
 * roundPrintVerticalEdges).
 *
 * Tray frame (mm), also the print orientation: z = 0 is the bonding face (first layer), z up into the PinSim,
 * x along the board's long axis with the USB end at +x, origin under the board centre.
 * Installed (unit frame): the bonding face is epoxied to the inner face of the PinSim wall picked by trayWall:
 * FRONT (Y = pinsimFrontY + pinsimWallT, tray z along +Y) or BACK (Y = -gap - pinsimBackT, tray z along -Y).
 * trayAngle 0 puts the USB end towards -X; the tray's -y side (optional zip-tie strip, tieCount > 0) is then down on
 * the front wall, up on the back wall.
 */

/** Attribute name marking bodies that other PinSim parts must keep clear of; the value is the body's display name. */
export const PINSIM_KEEPOUT = "pinsimKeepout";
/** mm: minimum wall around the board screw hole (heat-set insert or pilot). */
const MIN_INSERT_WALL = 1.6;
/** mm: minimum floor under the board screw hole, glue groove included (Voron insert floor). */
const MIN_INSERT_FLOOR = 1.3;
/** mm: board holes below this are too small for an M3 screw. */
const M3_MIN_BOARD_HOLE = 3.0;
/** mm: minimum gap between the solder side and the base. */
const MIN_SOLDER_GAP = 0.5;
/** mm: minimum gap between the tray base and the PinSim cable hole. */
const MIN_CABLE_HOLE_GAP = 2;

export enum EncoderBoardScrew
{
    annotation { "Name" : "M3 heat-set insert (4.7 hole)" }
    M3,
    annotation { "Name" : "M2.5 self-tapping (2.2 pilot)" }
    M2_5
}

export enum EncoderTrayWall
{
    annotation { "Name" : "Front panel" }
    FRONT,
    annotation { "Name" : "Back panel" }
    BACK
}

export enum EncoderTrayMount
{
    annotation { "Name" : "Glue (flat back, no holes)" }
    GLUE,
    annotation { "Name" : "Wood screws from the top (countersunk)" }
    WOOD_SCREW_FROM_TOP,
    annotation { "Name" : "M3 bolts from below (nut traps)" }
    BOLT_FROM_BELOW
}

// Cylinder along Z at (x, y), diameter dia, from z0 to z1 (mm).
function cylZ(context is Context, id is Id, x is number, y is number, dia is number, z0 is number, z1 is number)
{
    fCylinder(context, id, { "bottomCenter" : mm3(x, y, z0), "topCenter" : mm3(x, y, z1), "radius" : dia / 2 * millimeter });
}

/**
 * Prism from a closed 2D polygon (mm; points in the plane through origin spanned by the unit vectors xDir / yDir),
 * extruded by |depth| (mm) along xDir x yDir (against it when depth < 0).
 */
function prismMM(context is Context, id is Id, origin is Vector, xDir is Vector, yDir is Vector, points is array, depth is number)
{
    const normal = cross(xDir, yDir);
    const sk = newSketchOnPlane(context, id + "sk", { "sketchPlane" : plane(origin, normal, xDir) });
    var loop = [];
    for (var p in points)
        loop = append(loop, vector(p[0], p[1]) * millimeter);
    skPolyline(sk, "poly", { "points" : append(loop, loop[0]) });
    skSolve(sk);
    opExtrude(context, id + "ext", {
                "entities" : qSketchRegion(id + "sk"),
                "direction" : depth >= 0 ? normal : -normal,
                "endBound" : BoundingType.BLIND,
                "endDepth" : abs(depth) * millimeter
            });
    opDeleteBodies(context, id + "del", { "entities" : qCreatedBy(id + "sk", EntityType.BODY) });
}

// Hexagonal prism along Z (flats parallel to Y), centred at (x, y), from z0 to z1 (mm).
function hexPrismZ(context is Context, id is Id, x is number, y is number, acrossFlats is number, z0 is number, z1 is number)
{
    const r = acrossFlats / sqrt(3);
    var points = [];
    for (var k = 0; k < 6; k += 1)
        points = append(points, [x + r * cos(k * 60 * degree), y + r * sin(k * 60 * degree)]);
    prismMM(context, id, mm3(0, 0, z0), vector(1, 0, 0), vector(0, 1, 0), points, z1 - z0);
}

/** Key levels and extents of the tray in its own frame (mm). */
function trayLayout(d is map, definition is map) returns map
{
    const halfL = d.boardLength / 2;
    const halfW = d.boardWidth / 2;
    const isGlued = definition.mountStyle == EncoderTrayMount.GLUE;
    const baseHalfL = isGlued ? halfL + d.baseMargin : halfL + d.mountGap + d.mountEdge;
    const tieOuter = halfW + d.tieOffset + d.tieBlockLength;
    const boardBottom = d.baseT + d.boardClearance;
    const boardTop = boardBottom + d.boardThickness;
    const usbAxisZ = boardTop + d.usbHeight / 2;
    return {
            "halfL" : halfL,
            "halfW" : halfW,
            "mountStyle" : definition.mountStyle,
            "isGlued" : isGlued,
            "baseX0" : -baseHalfL,
            "baseX1" : baseHalfL,
            "baseY0" : d.tieCount > 0 ? -(tieOuter + d.tieEdge) : -(halfW + d.baseMargin),
            "baseY1" : halfW + d.baseMargin,
            "tieY0" : -tieOuter,
            "tieY1" : -(halfW + d.tieOffset),
            "boardBottom" : boardBottom,
            "boardTop" : boardTop,
            "lipOuterX" : halfL + d.boardFit + d.lipT,
            "lipOuterY" : halfW + d.boardFit + d.lipT,
            "usbAxisZ" : usbAxisZ,
            "usbEnd" : halfL + d.usbOverhang,
            "plugBottom" : usbAxisZ - d.plugHeight / 2,
            "plugTop" : usbAxisZ + d.plugHeight / 2,
            "screwHole" : definition.boardScrew == EncoderBoardScrew.M3 ? d.insertDiameter : d.pilotDiameter
        };
}

/** The 4 board hole centres (x, y) and whether each one sits at the USB end. */
function boardHoles(d is map) returns array
{
    var holes = [];
    for (var sx in [-1, 1])
        for (var sy in [-1, 1])
            holes = append(holes, { "x" : sx * d.holeSpanX / 2, "y" : sy * d.holeSpanY / 2, "atUsbEnd" : sx > 0 });
    return holes;
}

/** Mount hole centres (x, y): one on the far end's centre line, one at the USB end's corner opposite the tie strip. */
function mountHoles(d is map, lay is map) returns array
{
    return [
            { "x" : -(lay.halfL + d.mountGap), "y" : 0 },
            { "x" : lay.halfL + d.mountGap, "y" : lay.baseY1 - d.mountEdge }
        ];
}

/** Rule checks that need no geometry; returns the warning messages. */
function trayRuleWarnings(d is map, definition is map, lay is map) returns array
{
    var w = [];
    if (d.standoffSize / 2 - lay.screwHole / 2 < MIN_INSERT_WALL - 1e-6)
        w = append(w, "Standoff wall around the screw hole is " ~ fmt(d.standoffSize / 2 - lay.screwHole / 2) ~ " (min " ~ MIN_INSERT_WALL ~ ")");
    // Conservative: a glue groove may pass under the hole.
    const holeFloor = lay.boardBottom - d.screwHoleDepth - (lay.isGlued ? d.glueGrooveDepth : 0);
    if (holeFloor < MIN_INSERT_FLOOR - 1e-6)
        w = append(w, "Floor under the screw hole is " ~ fmt(holeFloor) ~ " (min " ~ MIN_INSERT_FLOOR ~ "): shallower screwHoleDepth");
    if (definition.boardScrew == EncoderBoardScrew.M3 && d.boardHoleDiameter < M3_MIN_BOARD_HOLE - 1e-6)
        w = append(w, "Board holes " ~ fmt(d.boardHoleDiameter) ~ " are too small for M3: use boardScrew M2_5");
    if (d.solderProtrusion > d.boardClearance - MIN_SOLDER_GAP + 1e-6)
        w = append(w, "Solder side (" ~ fmt(d.solderProtrusion) ~ ") within " ~ MIN_SOLDER_GAP ~ " of the base: raise boardClearance");
    if (lay.plugBottom < d.baseT + MIN_SOLDER_GAP)
        w = append(w, "USB plug envelope bottom is " ~ fmt(lay.plugBottom - d.baseT) ~ " above the base");
    if (d.shoulderHeight >= d.boardThickness)
        w = append(w, "Locating shoulder is taller than the board");
    if (!lay.isGlued)
        w = append(w, "Screw mounting needs holes into the PinSim wall (the back panel has a 2 mm gap to the unit, the front face is seen): use GLUE");
    return w;
}

/** Base plate with rounded corners; returns the body. */
function buildBase(context is Context, id is Id, d is map, lay is map) returns Query
{
    boxMM(context, id + "plate", [lay.baseX0, lay.baseY0, 0], [lay.baseX1, lay.baseY1, d.baseT]);
    const plate = qCreatedBy(id + "plate", EntityType.BODY);
    if (d.cornerRadius > 0)
        opFillet(context, id + "fillet", {
                    "entities" : qParallelEdges(qCreatedBy(id + "plate", EntityType.EDGE), vector(0, 0, 1)),
                    "radius" : d.cornerRadius * millimeter
                });
    return plate;
}

/**
 * Standoff pedestals (square, centred on each board hole and widened out to the locating lips) and zip-tie
 * blocks, fused to the base; the board pocket then leaves an L-shaped lip at each far-end corner and a
 * long-edge lip at each USB-end corner (nothing in front of the receptacle).
 */
function addRaisedFeatures(context is Context, id is Id, d is map, lay is map, base is Query)
{
    const half = d.standoffSize / 2;
    const top = lay.boardBottom + d.shoulderHeight;
    var i = 0;
    for (var h in boardHoles(d))
    {
        const sx = h.x > 0 ? 1 : -1;
        const sy = h.y > 0 ? 1 : -1;
        const outerX = h.atUsbEnd ? h.x + half : -max(lay.lipOuterX, -h.x + half);
        const outerY = sy * max(lay.lipOuterY, abs(h.y) + half);
        boxMM(context, id + "add" + ("standoff" ~ i), [min(h.x - sx * half, outerX), min(h.y - sy * half, outerY), 0],
            [max(h.x - sx * half, outerX), max(h.y - sy * half, outerY), top]);
        i += 1;
    }
    for (var t = 0; t < d.tieCount; t += 1)
    {
        const x = (t - (d.tieCount - 1) / 2) * d.tiePitch;
        boxMM(context, id + "add" + ("tie" ~ t), [x - d.tieBlockWidth / 2, lay.tieY0, 0],
            [x + d.tieBlockWidth / 2, lay.tieY1, d.baseT + d.tieSlotHeight + d.tieRoof]);
    }
    if (lay.mountStyle == EncoderTrayMount.BOLT_FROM_BELOW)
    {
        var m = 0;
        for (var mh in mountHoles(d, lay))
        {
            cylZ(context, id + "add" + ("boss" ~ m), mh.x, mh.y, d.nutBossDiameter, 0, d.baseT + d.nutBossHeight);
            m += 1;
        }
    }
    opBoolean(context, id + "fuse", {
                "tools" : qUnion([base, qCreatedBy(id + "add", EntityType.BODY)]),
                "operationType" : BooleanOperationType.UNION
            });
}

/** Board pocket, screw holes, tie tunnels, mount holes and glue grooves, subtracted from the tray. */
function cutTray(context is Context, id is Id, d is map, lay is map, tray is Query)
{
    boxMM(context, id + "cut" + "pocket", [-(lay.halfL + d.boardFit), -(lay.halfW + d.boardFit), lay.boardBottom],
        [lay.baseX1 + 1, lay.halfW + d.boardFit, lay.boardBottom + 50]);
    var i = 0;
    for (var h in boardHoles(d))
    {
        cylZ(context, id + "cut" + ("hole" ~ i), h.x, h.y, lay.screwHole, lay.boardBottom - d.screwHoleDepth, lay.boardBottom + 1);
        i += 1;
    }
    for (var t = 0; t < d.tieCount; t += 1)
    {
        const x = (t - (d.tieCount - 1) / 2) * d.tiePitch;
        boxMM(context, id + "cut" + ("tunnel" ~ t), [x - d.tieSlotWidth / 2, lay.tieY0 - 1, d.baseT],
            [x + d.tieSlotWidth / 2, lay.tieY1 + 1, d.baseT + d.tieSlotHeight]);
    }
    if (lay.mountStyle == EncoderTrayMount.WOOD_SCREW_FROM_TOP)
    {
        const cskDepth = (d.cskDiameter - d.woodScrewClearance) / 2; // 90 deg countersink
        var m = 0;
        for (var mh in mountHoles(d, lay))
        {
            cylZ(context, id + "cut" + ("mount" ~ m), mh.x, mh.y, d.woodScrewClearance, -1, d.baseT + 1);
            fCone(context, id + "cut" + ("csk" ~ m), {
                        "bottomCenter" : mm3(mh.x, mh.y, d.baseT - cskDepth),
                        "topCenter" : mm3(mh.x, mh.y, d.baseT + 0.01),
                        "bottomRadius" : d.woodScrewClearance / 2 * millimeter,
                        "topRadius" : (d.cskDiameter / 2 + 0.01) * millimeter
                    });
            m += 1;
        }
    }
    if (lay.mountStyle == EncoderTrayMount.BOLT_FROM_BELOW)
    {
        const bossTop = d.baseT + d.nutBossHeight;
        var m = 0;
        for (var mh in mountHoles(d, lay))
        {
            cylZ(context, id + "cut" + ("mount" ~ m), mh.x, mh.y, d.boltClearance, -1, bossTop + 1);
            hexPrismZ(context, id + "cut" + ("nut" ~ m), mh.x, mh.y, d.nutAcrossFlats, bossTop - d.nutTrapDepth, bossTop + 1);
            m += 1;
        }
    }
    if (lay.isGlued && d.glueGrooveDepth > 0)
    {
        // Straight grooves along x, open at both ends so trapped air and excess epoxy escape.
        const reach = min(-lay.baseY0, lay.baseY1) - d.glueGrooveWidth / 2 - d.cornerRadius;
        const n = floor(reach / d.glueGroovePitch + 1e-6);
        for (var j = -n; j <= n; j += 1)
        {
            const y = j * d.glueGroovePitch;
            boxMM(context, id + "cut" + ("groove" ~ (j + n)), [lay.baseX0 - 1, y - d.glueGrooveWidth / 2, -1],
                [lay.baseX1 + 1, y + d.glueGrooveWidth / 2, d.glueGrooveDepth]);
        }
    }
    subtractBodies(context, id + "sub", tray, qCreatedBy(id + "cut", EntityType.BODY));
}

/** Lead-in chamfers at the board screw hole mouths (on the standoff tops, where the board screws come in). */
function screwHoleLeadIns(context is Context, id is Id, d is map, definition is map, lay is map, tray is Query) returns array
{
    const leadIn = definition.boardScrew == EncoderBoardScrew.M3 ? INSERT_LEAD_IN : SCREW_LEAD_IN;
    const top = plane(mm3(0, 0, lay.boardBottom), vector(0, 0, 1));
    var mouths = [];
    for (var h in boardHoles(d))
        mouths = append(mouths, mouthEdges(context, tray, top, mm3(h.x, h.y, lay.boardBottom), lay.screwHole / 2 + SCREW_LEAD_IN));
    return chamferWarnings(context, id, qUnion(mouths), leadIn, "P1 board screw holes");
}

/** REF board (with its USB receptacle) and the plug + cable envelope; returns the bodies by name. */
function buildBoardRefs(context is Context, id is Id, d is map, lay is map) returns map
{
    boxMM(context, id + "board", [-lay.halfL, -lay.halfW, lay.boardBottom], [lay.halfL, lay.halfW, lay.boardTop]);
    boxMM(context, id + "usb", [lay.usbEnd - d.usbDepth, d.usbOffset - d.usbWidth / 2, lay.boardTop - 0.01],
        [lay.usbEnd, d.usbOffset + d.usbWidth / 2, lay.boardTop + d.usbHeight]);
    const board = qCreatedBy(id + "board", EntityType.BODY);
    opBoolean(context, id + "fuse", {
                "tools" : qUnion([board, qCreatedBy(id + "usb", EntityType.BODY)]),
                "operationType" : BooleanOperationType.UNION
            });
    nameBodies(context, board, "REF CY-822B encoder board", color(0.1, 0.45, 0.2));
    boxMM(context, id + "plug", [lay.usbEnd, d.usbOffset - d.plugWidth / 2, lay.plugBottom],
        [lay.usbEnd + d.plugRoom, d.usbOffset + d.plugWidth / 2, lay.plugTop]);
    const plug = qCreatedBy(id + "plug", EntityType.BODY);
    nameBodies(context, plug, "REF USB plug envelope", color(0.3, 0.3, 0.9, 0.4));
    return { "REF CY-822B encoder board" : board, "REF USB plug envelope" : plug };
}

/** Tray frame -> unit frame: bonding face on the chosen PinSim wall's inner face at the board centre (trayX, trayZ). */
function trayToWorld(d is map, wall is EncoderTrayWall, angle is ValueWithUnits) returns Transform
{
    const xAxis = vector(-cos(angle), 0, -sin(angle));
    if (wall == EncoderTrayWall.BACK)
        return toWorld(coordSystem(mm3(d.trayX, -d.gap - d.pinsimBackT, d.trayZ), xAxis, vector(0, -1, 0)));
    return toWorld(coordSystem(mm3(d.trayX, d.pinsimFrontY + d.pinsimWallT, d.trayZ), xAxis, vector(0, 1, 0)));
}

/**
 * Placement checks in the unit frame against the PinSim walls, and on the back panel against the T-nut flanges and
 * the cable hole. The top limit is the top panel underside at the back panel, or the front panel's top edge (the
 * top panel rests on it and rises towards the back).
 */
function placementWarnings(context is Context, d is map, wall is EncoderTrayWall, tray is Query, refs is Query) returns array
{
    var w = [];
    const all = evBox3d(context, { "topology" : qUnion([tray, refs]), "tight" : true });
    const lo = all.minCorner / millimeter;
    const hi = all.maxCorner / millimeter;
    const c = d.wallClearance;
    const isBack = wall == EncoderTrayWall.BACK;
    const topZ = isBack ? d.pinsimTopInnerZ : d.pinsimFrontH;
    if (hi[2] > topZ - c + 1e-6)
        w = append(w, "Tray reaches Z " ~ fmt(hi[2]) ~ ": within " ~ fmt(c) ~ " of the PinSim top (" ~ fmt(topZ) ~ ")");
    if (lo[2] < d.pinsimBottomT + c - 1e-6)
        w = append(w, "Tray reaches down to Z " ~ fmt(lo[2]) ~ ": within " ~ fmt(c) ~ " of the PinSim bottom panel");
    if (lo[0] < d.pinsimWallT + c - 1e-6 || hi[0] > d.unitW - d.pinsimWallT - c + 1e-6)
        w = append(w, "Tray within " ~ fmt(c) ~ " of a PinSim side panel");
    if (!isBack)
        return w;
    const flangeR = d.tnutFlangeDiameter / 2;
    for (var f in jointBolts(d))
    {
        const gap = circleRectGap(f.x, f.z, flangeR, lo[0], lo[2], hi[0], hi[2]);
        if (gap < d.flangeClearance - 1e-6)
            w = append(w, "Tray within " ~ fmt(gap) ~ " of the T-nut flange " ~ f.label ~ " (min " ~ fmt(d.flangeClearance) ~ ")");
    }
    const base = evBox3d(context, { "topology" : tray, "tight" : true });
    const bLo = base.minCorner / millimeter;
    const bHi = base.maxCorner / millimeter;
    if (circleRectGap(d.usbX, d.pinsimHoleZ, d.pinsimHoleD / 2, bLo[0], bLo[2], bHi[0], bHi[2]) < MIN_CABLE_HOLE_GAP)
        w = append(w, "Tray base covers or touches the PinSim cable hole");
    return w;
}

function buildEncoderTray(context is Context, id is Id, definition is map, stage is box)
{
    const d = inMillimeters(definition);
    const lay = trayLayout(d, definition);
    var warnings = trayRuleWarnings(d, definition, lay);

    stage[] = "base";
    const tray = buildBase(context, id + "base", d, lay);
    stage[] = "standoffs and tie blocks";
    addRaisedFeatures(context, id + "raise", d, lay, tray);
    stage[] = "cuts";
    cutTray(context, id + "cuts", d, lay, tray);
    stage[] = "lead-ins and vertical edges";
    warnings = concatenateArrays([warnings, screwHoleLeadIns(context, id + "leadIn", d, definition, lay, tray),
            roundPrintVerticalEdges(context, id + "round", tray, vector(0, 0, 1), "P1")]);
    nameBodies(context, tray, "P1 Encoder tray", color(0.85, 0.35, 0.1));
    setAttribute(context, { "entities" : tray, "name" : PINSIM_KEEPOUT, "attribute" : "P1 Encoder tray" });

    var refs = qNothing();
    if (definition.showRefs)
    {
        stage[] = "board REF";
        const refMap = buildBoardRefs(context, id + "ref", d, lay);
        warnings = concatenateArrays([warnings, collisionWarnings(context, "P1 Encoder tray", tray, refMap)]);
        refs = qUnion([refMap["REF CY-822B encoder board"], refMap["REF USB plug envelope"]]);
    }

    stage[] = "placement";
    opTransform(context, id + "place", { "bodies" : qUnion([tray, refs]), "transform" : trayToWorld(d, definition.trayWall, definition.trayAngle) });
    warnings = concatenateArrays([warnings, placementWarnings(context, d, definition.trayWall, tray, refs)]);

    if (size(warnings) > 0)
        reportFeatureWarning(context, id, joinStrings(warnings, "; "));
}

annotation { "Feature Type Name" : "P1 encoder tray",
        "Feature Type Description" : "Printed tray for the PinSim's CY-822B USB encoder, glued to the inner face of the PinSim front (or back) panel." }
export const encoderTray = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Placement (on a PinSim wall's inner face)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Wall", "Default" : EncoderTrayWall.FRONT }
            definition.trayWall is EncoderTrayWall;
            annotation { "Name" : "Board centre X" }
            isLength(definition.trayX, { (millimeter) : [0, 303, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Board centre Z" }
            isLength(definition.trayZ, { (millimeter) : [0, 33, 300] } as LengthBoundSpec);
            annotation { "Name" : "Rotation in the panel plane (0 = USB end towards -X, 90 = USB end down)" }
            isAngle(definition.trayAngle, ANGLE_360_ZERO_DEFAULT_BOUNDS);
            annotation { "Name" : "Mount style" }
            definition.mountStyle is EncoderTrayMount;
            annotation { "Name" : "Min clearance to the T-nut flanges" }
            isLength(definition.flangeClearance, { (millimeter) : [0, 5, 100] } as LengthBoundSpec);
            annotation { "Name" : "Min clearance to the PinSim top / bottom / side panels" }
            isLength(definition.wallClearance, { (millimeter) : [0, 4, 100] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Board (CY-822B)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Board length" }
            isLength(definition.boardLength, { (millimeter) : [20, 88, 300] } as LengthBoundSpec);
            annotation { "Name" : "Board width" }
            isLength(definition.boardWidth, { (millimeter) : [10, 38, 300] } as LengthBoundSpec);
            annotation { "Name" : "Board thickness" }
            isLength(definition.boardThickness, { (millimeter) : [0.5, 1.6, 5] } as LengthBoundSpec);
            annotation { "Name" : "Hole spacing along the board" }
            isLength(definition.holeSpanX, { (millimeter) : [5, 80, 300] } as LengthBoundSpec);
            annotation { "Name" : "Hole spacing across the board" }
            isLength(definition.holeSpanY, { (millimeter) : [5, 30, 300] } as LengthBoundSpec);
            annotation { "Name" : "Board hole diameter" }
            isLength(definition.boardHoleDiameter, { (millimeter) : [1, 3, 10] } as LengthBoundSpec);
            annotation { "Name" : "Solder / pin protrusion under the board" }
            isLength(definition.solderProtrusion, { (millimeter) : [0, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Board screw" }
            definition.boardScrew is EncoderBoardScrew;
        }
        annotation { "Group Name" : "USB port and plug (defaults: full-size USB-B)", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Receptacle width" }
            isLength(definition.usbWidth, { (millimeter) : [3, 12, 50] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle height above the board top" }
            isLength(definition.usbHeight, { (millimeter) : [1, 11, 50] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle depth (along the board)" }
            isLength(definition.usbDepth, { (millimeter) : [1, 16, 50] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle overhang past the board end" }
            isLength(definition.usbOverhang, { (millimeter) : [0, 0, 10] } as LengthBoundSpec);
            annotation { "Name" : "Receptacle offset across the board (from its centre line)" }
            isLength(definition.usbOffset, { (millimeter) : [-50, 0, 50] } as LengthBoundSpec);
            annotation { "Name" : "Plug overmold width" }
            isLength(definition.plugWidth, { (millimeter) : [3, 16, 50] } as LengthBoundSpec);
            annotation { "Name" : "Plug overmold height (centred on the receptacle)" }
            isLength(definition.plugHeight, { (millimeter) : [1, 15, 50] } as LengthBoundSpec);
            annotation { "Name" : "Room for the plug and cable bend beyond the receptacle" }
            isLength(definition.plugRoom, { (millimeter) : [5, 35, 200] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Tray", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Base thickness" }
            isLength(definition.baseT, { (millimeter) : [1, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Base margin around the board" }
            isLength(definition.baseMargin, { (millimeter) : [0, 4, 50] } as LengthBoundSpec);
            annotation { "Name" : "Base corner radius" }
            isLength(definition.cornerRadius, { (millimeter) : [0, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Board underside above the base top" }
            isLength(definition.boardClearance, { (millimeter) : [1, 5, 50] } as LengthBoundSpec);
            annotation { "Name" : "Standoff size (square)" }
            isLength(definition.standoffSize, { (millimeter) : [4, 9, 30] } as LengthBoundSpec);
            annotation { "Name" : "Heat-set insert hole diameter (M3 Voron 5 x 4: 4.7)" }
            isLength(definition.insertDiameter, { (millimeter) : [3, 4.7, 6] } as LengthBoundSpec);
            annotation { "Name" : "Pilot hole diameter (M2.5 self-tapping)" }
            isLength(definition.pilotDiameter, { (millimeter) : [1, 2.2, 4] } as LengthBoundSpec);
            annotation { "Name" : "Screw hole depth (from the board underside)" }
            isLength(definition.screwHoleDepth, { (millimeter) : [2, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "Locating shoulder height above the board underside" }
            isLength(definition.shoulderHeight, { (millimeter) : [0, 1.2, 5] } as LengthBoundSpec);
            annotation { "Name" : "Locating shoulder thickness" }
            isLength(definition.lipT, { (millimeter) : [0.8, 1.6, 5] } as LengthBoundSpec);
            annotation { "Name" : "Board fit clearance per side" }
            isLength(definition.boardFit, { (millimeter) : [0, 0.3, 2] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Zip-tie blocks (strip on the -y side)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Number of zip-tie blocks (0 = none)" }
            isInteger(definition.tieCount, { (unitless) : [0, 0, 6] } as IntegerBoundSpec);
            annotation { "Name" : "Zip-tie block pitch" }
            isLength(definition.tiePitch, { (millimeter) : [5, 30, 100] } as LengthBoundSpec);
            annotation { "Name" : "Gap from the board edge to the blocks" }
            isLength(definition.tieOffset, { (millimeter) : [0, 3, 30] } as LengthBoundSpec);
            annotation { "Name" : "Block length (along the tunnel)" }
            isLength(definition.tieBlockLength, { (millimeter) : [3, 7, 30] } as LengthBoundSpec);
            annotation { "Name" : "Block width" }
            isLength(definition.tieBlockWidth, { (millimeter) : [4, 8.8, 30] } as LengthBoundSpec);
            annotation { "Name" : "Tunnel width (zip-tie width)" }
            isLength(definition.tieSlotWidth, { (millimeter) : [1, 4, 20] } as LengthBoundSpec);
            annotation { "Name" : "Tunnel height (zip-tie thickness)" }
            isLength(definition.tieSlotHeight, { (millimeter) : [0.5, 2, 10] } as LengthBoundSpec);
            annotation { "Name" : "Tunnel roof thickness" }
            isLength(definition.tieRoof, { (millimeter) : [0.8, 1.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "Base margin beyond the blocks" }
            isLength(definition.tieEdge, { (millimeter) : [0, 2, 20] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Mounting holes and glue grooves", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Glue groove depth (0 = none)" }
            isLength(definition.glueGrooveDepth, { (millimeter) : [0, 0.6, 2] } as LengthBoundSpec);
            annotation { "Name" : "Glue groove width" }
            isLength(definition.glueGrooveWidth, { (millimeter) : [0.5, 2, 10] } as LengthBoundSpec);
            annotation { "Name" : "Glue groove pitch" }
            isLength(definition.glueGroovePitch, { (millimeter) : [2, 8, 50] } as LengthBoundSpec);
            annotation { "Name" : "Mount hole centre beyond the board end" }
            isLength(definition.mountGap, { (millimeter) : [3, 6, 50] } as LengthBoundSpec);
            annotation { "Name" : "Base edge beyond the mount hole centre" }
            isLength(definition.mountEdge, { (millimeter) : [3, 6, 50] } as LengthBoundSpec);
            annotation { "Name" : "Wood screw clearance hole" }
            isLength(definition.woodScrewClearance, { (millimeter) : [2, 4, 10] } as LengthBoundSpec);
            annotation { "Name" : "Countersink diameter (90 deg)" }
            isLength(definition.cskDiameter, { (millimeter) : [3, 7.5, 15] } as LengthBoundSpec);
            annotation { "Name" : "M3 bolt clearance hole" }
            isLength(definition.boltClearance, { (millimeter) : [2, 3.4, 10] } as LengthBoundSpec);
            annotation { "Name" : "M3 nut trap across flats" }
            isLength(definition.nutAcrossFlats, { (millimeter) : [3, 5.7, 15] } as LengthBoundSpec);
            annotation { "Name" : "M3 nut trap depth" }
            isLength(definition.nutTrapDepth, { (millimeter) : [1, 2.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "Nut boss diameter" }
            isLength(definition.nutBossDiameter, { (millimeter) : [4, 10, 30] } as LengthBoundSpec);
            annotation { "Name" : "Nut boss height above the base" }
            isLength(definition.nutBossHeight, { (millimeter) : [0, 2, 20] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "PinSim box (same names as Build B docking)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Gap PinSim back to U3 front" }
            isLength(definition.gap, { (millimeter) : [1, 2, 10] } as LengthBoundSpec);
            annotation { "Name" : "PinSim back panel thickness (built from the unit's 5.1 board)" }
            isLength(definition.pinsimBackT, { (millimeter) : [3, 5.1, 20] } as LengthBoundSpec);
            annotation { "Name" : "Unit / PinSim width" }
            isLength(definition.unitW, { (millimeter) : [100, 482.6, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim bottom panel thickness (S1)" }
            isLength(definition.pinsimBottomT, { (millimeter) : [0, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "PinSim front / side wall thickness" }
            isLength(definition.pinsimWallT, { (millimeter) : [0, 6.35, 20] } as LengthBoundSpec);
            annotation { "Name" : "PinSim front outer face Y" }
            isLength(definition.pinsimFrontY, { (millimeter) : [-1000, -157.2, 0] } as LengthBoundSpec);
            annotation { "Name" : "PinSim front height" }
            isLength(definition.pinsimFrontH, { (millimeter) : [20, 60, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim top panel underside Z at the back panel" }
            isLength(definition.pinsimTopInnerZ, { (millimeter) : [20, 90, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable hole X" }
            isLength(definition.usbX, { (millimeter) : [0, 241.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable hole Z" }
            isLength(definition.pinsimHoleZ, { (millimeter) : [5, 20.6, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable hole diameter" }
            isLength(definition.pinsimHoleD, { (millimeter) : [5, 21, 100] } as LengthBoundSpec);
            annotation { "Name" : "High bolts X from the outer side faces" }
            isLength(definition.jointBoltHighX, { (millimeter) : [0, 100, 1000] } as LengthBoundSpec);
            annotation { "Name" : "High bolts Z" }
            isLength(definition.jointBoltHighZ, { (millimeter) : [0, 69.25, 300] } as LengthBoundSpec);
            annotation { "Name" : "Low bolts X from the outer side faces" }
            isLength(definition.jointBoltLowX, { (millimeter) : [0, 26.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Low bolts Z" }
            isLength(definition.jointBoltLowZ, { (millimeter) : [0, 25, 300] } as LengthBoundSpec);
            annotation { "Name" : "T-nut flange diameter" }
            isLength(definition.tnutFlangeDiameter, { (millimeter) : [5, 19, 40] } as LengthBoundSpec);
            annotation { "Name" : "Show the REF board and plug envelope", "Default" : true }
            definition.showRefs is boolean;
        }
    }
    {
        var stage = new box("parameters");
        try
        {
            buildEncoderTray(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("P1 encoder tray failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
