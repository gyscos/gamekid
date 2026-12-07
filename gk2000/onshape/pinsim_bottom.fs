/*
 * S1 PinSim bottom panel + P2 corner pieces and edge clips.
 *
 * This file has no FeatureScript header: it is appended to docking.fs and encoder_tray.fs in the "Docking FS"
 * Feature Studio and reuses their helpers (mm3, boxMM, subtractBodies, nameBodies, inMillimeters, fmt, joinStrings,
 * circleRectGap, jointBolts, cylZ, prismMM, mouthEdges, chamferWarnings, roundPrintVerticalEdges).
 *
 * Unit frame (build-b-spec.md): the PinSim occupies Y pinsimFrontY..-gap. From its laser files: front and side
 * walls 1/4" ply, all wall bottom edges straight (no tabs below), sides run the full depth with the front / back
 * panels between them. Inside outline: X pinsimWallT..unitW - pinsimWallT, Y pinsimFrontY + pinsimWallT..-gap -
 * pinsimBackT.
 *
 * S1 is laser-cut and lies inside the walls (panelClearance per side), underside at Z 0 (flush with the walls).
 * P2 pieces are epoxied into the 4 bottom corners (and optionally mid-span on the front / back walls): a collar
 * against the wall(s) from Z -sandAllowance to the top, and a ledge above Z = bottomThickness that the panel's top
 * face bears against; an M3 button head screw from below goes through a plain hole in S1 into a heat-set insert in
 * the ledge. The insert pocket (from the ledge underside, INSERT_LEAD_IN chamfer at its mouth) continues as a screw
 * clearance hole through the top of the ledge, so an over-long screw passes through; the step between them stops the
 * insert while it is heat-set. At the
 * 2 front corners that screw also holds a screw-on rubber foot, its larger face against S1 and the head recess on
 * the floor side (the box pair stands on these and on the screen unit's 2 back feet); the back corners have no feet.
 *
 * Corner-piece local frame (u, v, z): u along the front / back wall, v along the side wall, both measured into the
 * box from the inner corner; z = unit Z. The corner relief (a square pocket for an existing 1/4" corner strip)
 * starts above the bottom skin; its far wall along v is cut at 45 deg so the piece prints on its front / back-wall
 * face without supports, and capped at u + v = 2 cornerRelief (also 45 deg in print), so neither ends in a free
 * edge under the ledge. The insert sits on the diagonal (cornerInsertOffset from both inner wall faces), as close
 * to the corner as the insert wall and S1's web around its screw hole allow: the closer it is, the shorter the
 * lever from the foot to the glued collar.
 *
 * The 2 front pieces carry the feet (all the PinSim's weight), so their collar legs run up to frontCollarTop for
 * more glue area; the back pieces end at the ledge top, under the T-nut flanges. Above the ledge the side-wall leg
 * of a tall piece prints on a diagonal gusset (inner face at u + v = gussetDiagonal); the relief's cap keeps it
 * from eating that leg.
 *
 * Print: corner pieces on their front / back-wall face (print Z = unit Y; their edges along Y are rounded, the corner
 * edge below the relief is chamfered CORNER_GLUE_CHAMFER for glue squeeze-out); edge clips top face down.
 */

/** mm: hard minimum wall around a heat-set insert hole (the feature fails below it). */
const MIN_PIECE_WALL = 1.6;
/** mm: wanted wall between a corner insert hole and the corner relief (warning below it). */
const TARGET_INSERT_WALL = 2.4;
/** mm: minimum length of the screw clearance hole above the insert pocket (the shoulder that stops the insert). */
const MIN_INSERT_SHOULDER = 1.0;
/** mm: minimum laser-cut ply web between an S1 screw hole and the S1 notch edges (thinner webs crack when tightened). */
const MIN_PANEL_WEB = 3.0;
/** mm: M3 button head (ISO 7380) height, which must fit in the foot's recess. */
const M3_BUTTON_HEAD_HEIGHT = 1.65;
/** mm: M3 screw major diameter (the part of the screw that pokes out above the ledge). */
const M3_SCREW_DIAMETER = 3.0;
/** mm: minimum thread engagement in the insert (M3 x 5 x 4 inserts are 4 long, from the ledge underside). */
const MIN_THREAD_ENGAGEMENT = 3;
/** mm: 45 deg chamfer on a corner piece's outer corner edge (in the box's glued inside corner, below the relief). */
const CORNER_GLUE_CHAMFER = 1;

/** A wall-mounted frame: origin (x, y) on the wall's inner face line, unit vectors su (along X) and sv (along Y) into the box. */
function corners(d is map) returns array
{
    const x0 = d.pinsimWallT;
    const x1 = d.unitW - d.pinsimWallT;
    const yFront = d.pinsimFrontY + d.pinsimWallT;
    const yBack = -d.gap - d.pinsimBackT;
    return [
            { "label" : "front L", "x" : x0, "y" : yFront, "su" : 1, "sv" : 1, "isBack" : false },
            { "label" : "front R", "x" : x1, "y" : yFront, "su" : -1, "sv" : 1, "isBack" : false },
            { "label" : "back L", "x" : x0, "y" : yBack, "su" : 1, "sv" : -1, "isBack" : true },
            { "label" : "back R", "x" : x1, "y" : yBack, "su" : -1, "sv" : -1, "isBack" : true }
        ];
}

/** Edge clip frames (u = 0 at the clip centre), empty when the clips are off. */
function clips(d is map, definition is map) returns array
{
    if (!definition.edgeClips)
        return [];
    return [
            { "label" : "front", "x" : d.frontClipX, "y" : d.pinsimFrontY + d.pinsimWallT, "su" : 1, "sv" : 1, "isBack" : false },
            { "label" : "back", "x" : d.backClipX, "y" : -d.gap - d.pinsimBackT, "su" : 1, "sv" : -1, "isBack" : true }
        ];
}

/** World (x, y) of a frame point (u, v), mm. */
function uvPoint(f is map, u is number, v is number) returns array
{
    return [f.x + f.su * u, f.y + f.sv * v];
}

/** Axis-aligned box given in frame coordinates (u, v ranges in any order; z in unit Z), mm. */
function boxUV(context is Context, id is Id, f is map, u0 is number, u1 is number, v0 is number, v1 is number, z0 is number, z1 is number)
{
    const a = uvPoint(f, u0, v0);
    const b = uvPoint(f, u1, v1);
    boxMM(context, id, [min(a[0], b[0]), min(a[1], b[1]), z0], [max(a[0], b[0]), max(a[1], b[1]), z1]);
}

/**
 * Levels shared by the panel and the pieces (mm). rampZ0: Z where the relief's 45 deg far wall (v = R + z - rampZ0)
 * starts at v = R; at most cornerSkin, lower when needed for that wall to meet the ledge underside no further than
 * u + v = 2R - collarWall, where the cap leaves the side-wall collar: past it the wall would end in a free edge over
 * the open space under the ledge.
 */
function pieceLevels(d is map) returns map
{
    const top = d.bottomThickness + d.ledgeT;
    return {
            "top" : top,
            "rampZ0" : min(d.cornerSkin, d.bottomThickness - d.cornerRelief + d.collarWall),
            "frontTop" : d.frontCollarTop,
            "gussetDiagonal" : 2 * d.cornerRelief + d.gussetWall * sqrt(2),
            "bottom" : -d.sandAllowance,
            "cornerInsert" : d.cornerInsertOffset,
            "clipInsert" : (d.collarWall + d.clipDepth) / 2
        };
}

/** Collar top Z of a corner piece (mm): tall front pieces, back pieces at the ledge top. */
function collarTop(lv is map, f is map) returns number
{
    return f.isBack ? lv.top : lv.frontTop;
}

/**
 * One P2 corner piece: collars along both walls (up to collarTop), filled bottom skin in the corner, ledge above
 * the panel; the corner relief (with its 45 deg far wall) and a stepped insert hole: the insert pocket from the
 * ledge underside, then the screw clearance hole through the ledge top. Both are flat-topped teardrops in print (peak away from
 * the front / back wall, i.e. up when printed on that face). Front pieces are tall: they also get the diagonal
 * gusset. Returns the body.
 */
function buildCornerPiece(context is Context, id is Id, d is map, lv is map, f is map) returns Query
{
    const L = d.collarLength;
    const S = d.ledgeSize;
    const R = d.cornerRelief;
    const c = d.collarWall;
    const top = collarTop(lv, f);
    const isTall = !f.isBack;
    boxUV(context, id + "add" + "collarA", f, 0, L, 0, c, lv.bottom, top);
    boxUV(context, id + "add" + "collarB", f, 0, c, 0, L, lv.bottom, top);
    boxUV(context, id + "add" + "skin", f, 0, R, 0, R, lv.bottom, d.cornerSkin);
    boxUV(context, id + "add" + "ledge", f, 0, S, 0, S, d.bottomThickness, lv.top);
    if (isTall)
    {
        const g = lv.gussetDiagonal;
        prismMM(context, id + "add" + "gusset", mm3(0, 0, d.bottomThickness), vector(1, 0, 0), vector(0, 1, 0),
            [uvPoint(f, 0, 0), uvPoint(f, g, 0), uvPoint(f, 0, g)], top - d.bottomThickness);
    }
    const piece = qCreatedBy(id + "add" + "collarA", EntityType.BODY);
    opBoolean(context, id + "fuse", { "tools" : qCreatedBy(id + "add", EntityType.BODY), "operationType" : BooleanOperationType.UNION });

    // 45 deg far wall: profile in (v, z), extruded along u through the relief width. Above the bottom skin only: when
    // it starts below the skin top (rampZ0), the relief floor runs on to the wall's foot.
    const skin = d.cornerSkin;
    const rise = top + 1 - lv.rampZ0;
    var profile = [[R, skin], [R + rise, top + 1], [R, top + 1]];
    if (lv.rampZ0 < skin - 1e-6)
        profile = [[R, skin], [R + skin - lv.rampZ0, skin], [R + rise, top + 1], [R, top + 1]];
    const o = uvPoint(f, -1, 0);
    prismMM(context, id + "ramp", mm3(o[0], o[1], 0), vector(0, f.sv, 0), vector(0, 0, 1), profile, (R + 1) * f.su * f.sv);
    // Cap: keep the far wall below u + v = 2R (a 45 deg roof in print, anchored on the side-wall collar, the ledge
    // and, on tall pieces, the gusset). Without it the ramp would meet the ledge underside in a free edge.
    const vMax = R + rise + 2;
    prismMM(context, id + "cap", mm3(0, 0, d.cornerSkin - 1), vector(1, 0, 0), vector(0, 1, 0),
        [uvPoint(f, -2, 2 * R + 2), uvPoint(f, R + 1, R - 1), uvPoint(f, R + 1, vMax), uvPoint(f, -2, vMax)], rise + 2);
    subtractBodies(context, id + "capSub", qCreatedBy(id + "ramp", EntityType.BODY), qCreatedBy(id + "cap", EntityType.BODY));
    boxUV(context, id + "cut" + "relief", f, -1, R, -1, R, d.cornerSkin, top + 1);
    const ci = lv.cornerInsert;
    const ctr = uvPoint(f, ci, ci);
    const pocketTop = d.bottomThickness + d.insertDepth;
    cylZ(context, id + "cut" + "insert", ctr[0], ctr[1], d.insertDiameter, d.bottomThickness - 1, pocketTop);
    prismMM(context, id + "cut" + "peak", mm3(0, 0, d.bottomThickness - 1), vector(1, 0, 0), vector(0, 1, 0),
        teardropPeak(f, ci, d.insertDiameter / 2), d.insertDepth + 1);
    cylZ(context, id + "cut" + "through", ctr[0], ctr[1], d.screwClearance, pocketTop - 0.01, lv.top + 1);
    prismMM(context, id + "cut" + "throughPeak", mm3(0, 0, pocketTop - 0.01), vector(1, 0, 0), vector(0, 1, 0),
        teardropPeak(f, ci, d.screwClearance / 2), lv.top + 1.01 - pocketTop);
    subtractBodies(context, id + "sub", piece, qUnion([qCreatedBy(id + "cut", EntityType.BODY), qCreatedBy(id + "ramp", EntityType.BODY)]));
    return piece;
}

/**
 * Print finishing of one corner piece: insert mouth lead-in on the ledge underside (the face S1 bears against), glue
 * chamfer on the outer corner edge below the relief, fillets on the edges vertical in print (along Y). Returns the
 * warning messages.
 */
function finishCornerPiece(context is Context, id is Id, d is map, lv is map, f is map, piece is Query, label is string) returns array
{
    const ctr = uvPoint(f, lv.cornerInsert, lv.cornerInsert);
    const mouth = mouthEdges(context, piece, plane(mm3(0, 0, d.bottomThickness), vector(0, 0, 1)), mm3(ctr[0], ctr[1], d.bottomThickness),
        d.insertDiameter / 2 + SCREW_LEAD_IN);
    var w = chamferWarnings(context, id + "mouth", mouth, INSERT_LEAD_IN, label ~ " insert mouth");
    const corner = qContainsPoint(qParallelEdges(qOwnedByBody(piece, EntityType.EDGE), vector(0, 0, 1)),
        mm3(f.x, f.y, (lv.bottom + d.cornerSkin) / 2));
    w = concatenateArrays([w, chamferWarnings(context, id + "corner", corner, CORNER_GLUE_CHAMFER, label ~ " corner edge")]);
    return concatenateArrays([w, roundPrintVerticalEdges(context, id + "round", piece, vector(0, 1, 0), label)]);
}

/**
 * World (x, y) outline of the flat-topped teardrop peak over a hole of radius r at (ci, ci), pointing along +v (up in
 * print): the 45 deg tangents from the circle, cut flat at the circle's top (v = ci + r).
 */
function teardropPeak(f is map, ci is number, r is number) returns array
{
    const tangent = r / sqrt(2);
    const halfFlat = r * (sqrt(2) - 1);
    var peak = [];
    for (var p in [[ci, ci], [ci + tangent, ci + tangent], [ci + halfFlat, ci + r], [ci - halfFlat, ci + r], [ci - tangent, ci + tangent]])
        peak = append(peak, uvPoint(f, p[0], p[1]));
    return peak;
}

/** One P2 edge clip: straight collar + ledge, vertical insert hole (printed top face down). Returns the body. */
function buildEdgeClip(context is Context, id is Id, d is map, lv is map, f is map) returns Query
{
    const h = d.clipLength / 2;
    boxUV(context, id + "add" + "collar", f, -h, h, 0, d.collarWall, lv.bottom, lv.top);
    boxUV(context, id + "add" + "ledge", f, -h, h, 0, d.clipDepth, d.bottomThickness, lv.top);
    const clip = qCreatedBy(id + "add" + "collar", EntityType.BODY);
    opBoolean(context, id + "fuse", { "tools" : qCreatedBy(id + "add", EntityType.BODY), "operationType" : BooleanOperationType.UNION });
    const ctr = uvPoint(f, 0, lv.clipInsert);
    cylZ(context, id + "hole", ctr[0], ctr[1], d.insertDiameter, d.bottomThickness - 1, d.bottomThickness + d.insertDepth);
    subtractBodies(context, id + "sub", clip, qCreatedBy(id + "hole", EntityType.BODY));
    return clip;
}

/** Print finishing of one edge clip: insert mouth lead-in, fillets on the edges vertical in print (along Z). */
function finishEdgeClip(context is Context, id is Id, d is map, lv is map, f is map, clip is Query, label is string) returns array
{
    const ctr = uvPoint(f, 0, lv.clipInsert);
    const mouth = mouthEdges(context, clip, plane(mm3(0, 0, d.bottomThickness), vector(0, 0, 1)), mm3(ctr[0], ctr[1], d.bottomThickness),
        d.insertDiameter / 2 + SCREW_LEAD_IN);
    const w = chamferWarnings(context, id + "mouth", mouth, INSERT_LEAD_IN, label ~ " insert mouth");
    return concatenateArrays([w, roundPrintVerticalEdges(context, id + "round", clip, vector(0, 0, 1), label)]);
}

/** Screw positions (x, y) through S1: one per corner piece and per clip. */
function screwPoints(d is map, definition is map, lv is map) returns array
{
    var pts = [];
    for (var f in corners(d))
        pts = append(pts, uvPoint(f, lv.cornerInsert, lv.cornerInsert));
    for (var f in clips(d, definition))
        pts = append(pts, uvPoint(f, 0, lv.clipInsert));
    return pts;
}

/** S1 panel: inset outline, notches around the piece footprints (+ notchClearance), plain screw holes. */
function buildPanel(context is Context, id is Id, d is map, definition is map, lv is map) returns Query
{
    const k = d.panelClearance;
    boxMM(context, id + "plate", [d.pinsimWallT + k, d.pinsimFrontY + d.pinsimWallT + k, 0],
        [d.unitW - d.pinsimWallT - k, -d.gap - d.pinsimBackT - k, d.bottomThickness]);
    const panel = qCreatedBy(id + "plate", EntityType.BODY);
    const n = d.notchClearance;
    const z0 = -1;
    const z1 = d.bottomThickness + 1;
    var i = 0;
    for (var f in corners(d))
    {
        boxUV(context, id + "cut" + ("a" ~ i), f, -1, d.collarLength + n, -1, d.collarWall + n, z0, z1);
        boxUV(context, id + "cut" + ("b" ~ i), f, -1, d.collarWall + n, -1, d.collarLength + n, z0, z1);
        boxUV(context, id + "cut" + ("r" ~ i), f, -1, d.cornerRelief + n, -1, d.cornerRelief + n, z0, z1);
        i += 1;
    }
    for (var f in clips(d, definition))
    {
        boxUV(context, id + "cut" + ("clip" ~ i), f, -d.clipLength / 2 - n, d.clipLength / 2 + n, -1, d.collarWall + n, z0, z1);
        i += 1;
    }
    for (var p in screwPoints(d, definition, lv))
    {
        cylZ(context, id + "cut" + ("hole" ~ i), p[0], p[1], d.screwClearance, z0, z1);
        i += 1;
    }
    subtractBodies(context, id + "sub", panel, qCreatedBy(id + "cut", EntityType.BODY));
    return panel;
}

/** REF PinSim front and side walls (the back panel REF comes from Build B docking), flipper bodies, feet. Returns the flipper bodies by name. */
function buildPinsimRefs(context is Context, id is Id, d is map, lv is map) returns map
{
    const wood = color(0.8, 0.7, 0.55, 0.35);
    boxMM(context, id + "front", [0, d.pinsimFrontY, 0], [d.unitW, d.pinsimFrontY + d.pinsimWallT, d.pinsimFrontH]);
    nameBodies(context, qCreatedBy(id + "front", EntityType.BODY), "REF PinSim front panel", wood);
    const profile = [[d.pinsimFrontY, 0], [-d.gap, 0], [-d.gap, d.pinsimBackH], [d.pinsimFrontY, d.pinsimFrontH]];
    prismMM(context, id + "sideL", mm3(0, 0, 0), vector(0, 1, 0), vector(0, 0, 1), profile, d.pinsimWallT);
    nameBodies(context, qCreatedBy(id + "sideL", EntityType.BODY), "REF PinSim side L", wood);
    prismMM(context, id + "sideR", mm3(d.unitW - d.pinsimWallT, 0, 0), vector(0, 1, 0), vector(0, 0, 1), profile, d.pinsimWallT);
    nameBodies(context, qCreatedBy(id + "sideR", EntityType.BODY), "REF PinSim side R", wood);

    const fy = d.pinsimFrontY + d.flipperFromFront;
    const steel = color(0.55, 0.57, 0.6);
    fCylinder(context, id + "flipL", { "bottomCenter" : mm3(d.pinsimWallT, fy, d.flipperZ),
                "topCenter" : mm3(d.pinsimWallT + d.flipperDepth, fy, d.flipperZ), "radius" : d.flipperDiameter / 2 * millimeter });
    nameBodies(context, qCreatedBy(id + "flipL", EntityType.BODY), "REF flipper button L", steel);
    fCylinder(context, id + "flipR", { "bottomCenter" : mm3(d.unitW - d.pinsimWallT, fy, d.flipperZ),
                "topCenter" : mm3(d.unitW - d.pinsimWallT - d.flipperDepth, fy, d.flipperZ), "radius" : d.flipperDiameter / 2 * millimeter });
    nameBodies(context, qCreatedBy(id + "flipR", EntityType.BODY), "REF flipper button R", steel);

    var i = 0;
    for (var p in footPoints(d, lv))
    {
        fCone(context, id + "feet" + ("f" ~ i), {
                    "bottomCenter" : mm3(p[0], p[1], -d.footThickness),
                    "bottomRadius" : d.footFloorDiameter / 2 * millimeter,
                    "topCenter" : mm3(p[0], p[1], 0),
                    "topRadius" : d.footBoxDiameter / 2 * millimeter
                });
        i += 1;
    }
    nameBodies(context, qCreatedBy(id + "feet", EntityType.BODY), "REF foot", color(0.15, 0.15, 0.15));
    return { "REF flipper button L" : qCreatedBy(id + "flipL", EntityType.BODY), "REF flipper button R" : qCreatedBy(id + "flipR", EntityType.BODY) };
}

/** Foot centres (x, y): the 2 front corner screw positions (foot -> S1 -> P2 insert). */
function footPoints(d is map, lv is map) returns array
{
    var points = [];
    for (var s in cornerScrews(d, lv))
        if (s.hasFoot)
            points = append(points, [s.x, s.y]);
    return points;
}

/**
 * The 4 corner screws: label, axis (x, y) and tip Z (from S1's underside, Z 0). The front ones go through a foot,
 * their head on footRubber of rubber; the back ones (no foot) have their head on S1.
 */
function cornerScrews(d is map, lv is map) returns array
{
    var screws = [];
    for (var f in corners(d))
    {
        const p = uvPoint(f, lv.cornerInsert, lv.cornerInsert);
        const hasFoot = !f.isBack;
        screws = append(screws, {
                    "label" : (hasFoot ? "Foot screw " : "Back screw ") ~ f.label,
                    "x" : p[0],
                    "y" : p[1],
                    "hasFoot" : hasFoot,
                    "tip" : hasFoot ? d.footScrewLength - d.footRubber : d.backScrewLength
                });
    }
    return screws;
}

/** Z of the PinSim top panel underside at y (mm): pinsimTopInnerZ at the back panel, parallel to the side walls' top edge. */
function topPanelUndersideZ(d is map, y is number) returns number
{
    const slope = (d.pinsimBackH - d.pinsimFrontH) / (-d.gap - d.pinsimFrontY);
    return d.pinsimTopInnerZ - (-d.gap - d.pinsimBackT - y) * slope;
}

/**
 * Screw and foot checks (Z from S1's underside, Z 0): each corner screw engages at least MIN_THREAD_ENGAGEMENT in
 * the insert above the panel; one poking out above the ledge (through the clearance hole) keeps minClearance below
 * the PinSim top panel (the other bodies are checked in screwClearanceWarnings). The button head must fit in the
 * foot recess, and the foot's face against S1 must stay inside the box outline. It may cover the S1 corner notch and
 * the P2 collar / skin bottom: once the sand allowance is sanded flush it bears partly on the glued piece.
 */
function footScrewWarnings(d is map, lv is map) returns array
{
    var w = [];
    for (var s in cornerScrews(d, lv))
    {
        if (s.tip - d.bottomThickness < MIN_THREAD_ENGAGEMENT - 1e-6)
            w = append(w, s.label ~ " engages only " ~ fmt(s.tip - d.bottomThickness) ~ " in the insert (min " ~ MIN_THREAD_ENGAGEMENT ~ "): use a longer screw");
        const topGap = topPanelUndersideZ(d, s.y) - s.tip;
        if (topGap < d.minClearance - 1e-6)
            w = append(w, s.label ~ " tip (Z " ~ fmt(s.tip) ~ ") within " ~ fmt(topGap) ~ " of the PinSim top panel underside: use a shorter screw");
    }
    if (d.footThickness - d.footRubber < M3_BUTTON_HEAD_HEIGHT - 1e-6)
        w = append(w, "M3 button head (" ~ M3_BUTTON_HEAD_HEIGHT ~ ") stands proud of the foot recess (" ~ fmt(d.footThickness - d.footRubber) ~ " deep)");
    if (lv.cornerInsert + d.pinsimWallT < d.footBoxDiameter / 2 - 1e-6)
        w = append(w, "Foot sticks out past the PinSim's outer faces");
    return w;
}

/** Distance (mm) from point (px, py) to the segment (ax, ay)-(bx, by). */
function segmentDistance(px is number, py is number, ax is number, ay is number, bx is number, by is number) returns number
{
    const dx = bx - ax;
    const dy = by - ay;
    const lengthSq = dx * dx + dy * dy;
    const t = lengthSq < 1e-12 ? 0 : min(max(((px - ax) * dx + (py - ay) * dy) / lengthSq, 0), 1);
    return sqrt((px - ax - t * dx) ^ 2 + (py - ay - t * dy) ^ 2);
}

/**
 * Gap (mm, frame u / v) from a hole of radius r at (ci, ci) to the corner relief section {u <= R, v <= h,
 * v <= 2R - u}, where h is how far the 45 deg far wall reaches at that height.
 */
function reliefGap(ci is number, r is number, R is number, h is number) returns number
{
    if (h <= R)
        return circleRectGap(ci, ci, r, -1, -1, R, h);
    if (ci <= R)
        return -r;
    const vTop = min(h, 2 * R + 1);
    const uTop = 2 * R - vTop;
    const toSide = min(segmentDistance(ci, ci, R, -1, R, R), segmentDistance(ci, ci, R, R, uTop, vTop));
    return min(toSide, segmentDistance(ci, ci, uTop, vTop, -1, vTop)) - r;
}

/**
 * Wall (mm) from a corner piece's insert pocket (its lead-in mouth included) and the clearance hole above it to the
 * corner relief (whose 45 deg far wall reaches further along v the higher it is, so the worst slice is each hole
 * section's top) and to the ledge's outer edges.
 */
function insertWall(d is map, lv is map) returns number
{
    const ci = lv.cornerInsert;
    const R = d.cornerRelief;
    const r = d.insertDiameter / 2;
    const pocketTop = d.bottomThickness + d.insertDepth;
    const mouthGap = reliefGap(ci, r + INSERT_LEAD_IN, R, R + d.bottomThickness + INSERT_LEAD_IN - lv.rampZ0);
    const pocketGap = reliefGap(ci, r, R, R + pocketTop - lv.rampZ0);
    const holeGap = reliefGap(ci, d.screwClearance / 2, R, R + lv.top - lv.rampZ0);
    return min(min(mouthGap, pocketGap), min(holeGap, d.ledgeSize - ci - r - INSERT_LEAD_IN));
}

/**
 * Corner insert position limits: the insert wall (insertWall) is at least TARGET_INSERT_WALL (warning) and never
 * below MIN_PIECE_WALL (throws); S1 keeps MIN_PANEL_WEB of MDF between its screw hole and the corner notches
 * (collar legs and corner square, + notchClearance).
 */
function cornerInsertWarnings(d is map, lv is map) returns array
{
    var w = [];
    const ci = lv.cornerInsert;
    const R = d.cornerRelief;
    const wall = insertWall(d, lv);
    if (wall < MIN_PIECE_WALL - 1e-6)
        throw regenError("P2 corner insert wall " ~ fmt(wall) ~ " is below the hard minimum " ~ MIN_PIECE_WALL ~ ": move cornerInsertOffset");
    if (wall < TARGET_INSERT_WALL - 1e-6)
        w = append(w, "P2 corner insert wall " ~ fmt(wall) ~ " (target " ~ TARGET_INSERT_WALL ~ ") to the corner relief or the ledge edge: move cornerInsertOffset");
    const n = d.notchClearance;
    const L = d.collarLength + n;
    const c = d.collarWall + n;
    const legWeb = min(circleRectGap(ci, ci, d.screwClearance / 2, -1, -1, L, c), circleRectGap(ci, ci, d.screwClearance / 2, -1, -1, c, L));
    const panelWeb = min(legWeb, circleRectGap(ci, ci, d.screwClearance / 2, -1, -1, R + n, R + n));
    if (panelWeb < MIN_PANEL_WEB - 1e-6)
        w = append(w, "S1 web " ~ fmt(panelWeb) ~ " between a corner screw hole and the notch (min " ~ MIN_PANEL_WEB ~ "): move cornerInsertOffset");
    return w;
}

/**
 * Tall front piece checks: collars not below the ledge top (throws), the gusset within the collar legs, the collar
 * tops minClearance below the PinSim top panel underside (lowest at the front wall), and a front screw poking out
 * above the ledge minClearance from the gusset's inner face.
 */
function tallPieceWarnings(d is map, lv is map) returns array
{
    if (lv.frontTop < lv.top - 1e-6)
        throw regenError("frontCollarTop " ~ fmt(lv.frontTop) ~ " is below the ledge top " ~ fmt(lv.top));
    var w = [];
    if (lv.gussetDiagonal > d.collarLength + 1e-6)
        w = append(w, "P2 front gusset (u + v " ~ fmt(lv.gussetDiagonal) ~ ") runs past the collar legs (" ~ fmt(d.collarLength) ~ "): thinner gussetWall");
    const topGap = topPanelUndersideZ(d, d.pinsimFrontY + d.pinsimWallT) - lv.frontTop;
    if (topGap < d.minClearance - 1e-6)
        w = append(w, "P2 front collar top (Z " ~ fmt(lv.frontTop) ~ ") within " ~ fmt(topGap) ~ " of the PinSim top panel underside: lower frontCollarTop");
    const gussetGap = (2 * lv.cornerInsert - lv.gussetDiagonal) / sqrt(2) - M3_SCREW_DIAMETER / 2;
    for (var s in cornerScrews(d, lv))
        if (s.hasFoot && s.tip > lv.top && gussetGap < d.minClearance - 1e-6)
            w = append(w, s.label ~ " pokes out above the ledge within " ~ fmt(gussetGap) ~ " of the P2 gusset: use a shorter screw or a thinner gussetWall");
    return w;
}

/**
 * The corner screws above S1 (M3 major diameter, from S1's top face to the tip; a long one pokes out above the
 * ledge through the clearance hole) keep minClearance from every solid body other than S1 and the P2 pieces:
 * T-nuts and #8-32 screws of Build B docking, P1, the REF walls and flippers. Builds temporary bodies and deletes
 * them.
 */
function screwClearanceWarnings(context is Context, id is Id, d is map, lv is map, own is Query) returns array
{
    const screws = cornerScrews(d, lv);
    for (var i = 0; i < size(screws); i += 1)
        cylZ(context, id + "probe" + ("s" ~ i), screws[i].x, screws[i].y, M3_SCREW_DIAMETER, d.bottomThickness, max(screws[i].tip, d.bottomThickness + 0.1));
    const others = qSubtraction(qAllModifiableSolidBodies(), qUnion([own, qCreatedBy(id + "probe", EntityType.BODY)]));
    var w = [];
    if (size(evaluateQuery(context, others)) > 0)
        for (var i = 0; i < size(screws); i += 1)
        {
            const dist = evDistance(context, { "side0" : qCreatedBy(id + "probe" + ("s" ~ i), EntityType.BODY), "side1" : others }).distance / millimeter;
            if (dist < d.minClearance - 1e-6)
                w = append(w, screws[i].label ~ " (tip Z " ~ fmt(screws[i].tip) ~ ", " ~ fmt(screws[i].tip - lv.top) ~ " above the ledge) within " ~ fmt(dist) ~ " of another body: use a shorter screw");
        }
    opDeleteBodies(context, id + "probeDelete", { "entities" : qCreatedBy(id + "probe", EntityType.BODY) });
    return w;
}

/** Rule checks: clip insert walls, the insert shoulder, the back-wall pieces against the T-nut flanges and the cable hole. */
function pieceRuleWarnings(d is map, definition is map, lv is map) returns array
{
    var w = [];
    const r = d.insertDiameter / 2;
    if ((d.clipDepth - d.collarWall) / 2 - r < MIN_PIECE_WALL - 1e-6)
        w = append(w, "Clip insert wall too thin: enlarge clipDepth");
    if (d.ledgeT - d.insertDepth < MIN_INSERT_SHOULDER - 1e-6)
        w = append(w, "Ledge " ~ fmt(d.ledgeT) ~ " leaves less than " ~ MIN_INSERT_SHOULDER ~ " of clearance hole above the " ~ fmt(d.insertDepth) ~ " insert pocket (no shoulder to stop the insert)");
    if (d.screwClearance >= d.insertDiameter)
        w = append(w, "Screw clearance hole is not smaller than the insert pocket: no shoulder to stop the insert");
    if (d.cornerRelief <= d.collarWall)
        w = append(w, "Corner relief is not wider than the collar wall");
    const flangeR = d.tnutFlangeDiameter / 2;
    const holeR = d.pinsimHoleD / 2;
    var backRects = [];
    for (var f in corners(d))
        if (f.isBack)
            backRects = append(backRects, { "label" : "corner " ~ f.label, "x0" : min(f.x, f.x + f.su * d.collarLength), "x1" : max(f.x, f.x + f.su * d.collarLength) });
    for (var f in clips(d, definition))
        if (f.isBack)
            backRects = append(backRects, { "label" : "clip " ~ f.label, "x0" : f.x - d.clipLength / 2, "x1" : f.x + d.clipLength / 2 });
    for (var b in backRects)
    {
        for (var j in jointBolts(d))
        {
            const gap = circleRectGap(j.x, j.z, flangeR, b.x0, lv.bottom, b.x1, lv.top);
            if (gap < d.flangeClearance - 1e-6)
                w = append(w, "P2 " ~ b.label ~ " within " ~ fmt(gap) ~ " of the T-nut flange " ~ j.label);
        }
        if (circleRectGap(d.usbX, d.pinsimHoleZ, holeR, b.x0, lv.bottom, b.x1, lv.top) < d.minClearance - 1e-6)
            w = append(w, "P2 " ~ b.label ~ " too close to the PinSim cable hole");
    }
    return w;
}

/**
 * Distance check of every P2 piece against the keep-out bodies of other features (attribute PINSIM_KEEPOUT, e.g.
 * P1) and the flipper REFs. Body names of other features can't be read inside a feature, hence the attribute.
 * The T-nut flanges are checked analytically in pieceRuleWarnings.
 */
function clearanceWarnings(context is Context, d is map, pieces is array, flippers is map) returns array
{
    var targets = [];
    for (var b in evaluateQuery(context, qHasAttribute(PINSIM_KEEPOUT)))
        targets = append(targets, { "name" : getAttribute(context, { "entity" : b, "name" : PINSIM_KEEPOUT }), "body" : b });
    for (var name, body in flippers)
        targets = append(targets, { "name" : name, "body" : body });
    var w = [];
    for (var p in pieces)
        for (var t in targets)
        {
            const dist = evDistance(context, { "side0" : p.body, "side1" : t.body }).distance / millimeter;
            if (dist < d.minClearance - 1e-6)
                w = append(w, p.name ~ " within " ~ fmt(dist) ~ " of " ~ t.name);
        }
    return w;
}

function buildPinsimBottom(context is Context, id is Id, definition is map, stage is box)
{
    const d = inMillimeters(definition);
    const lv = pieceLevels(d);
    var warnings = concatenateArrays([pieceRuleWarnings(d, definition, lv), cornerInsertWarnings(d, lv), tallPieceWarnings(d, lv),
            footScrewWarnings(d, lv)]);
    const orange = color(0.85, 0.35, 0.1);

    stage[] = "panel";
    const panel = buildPanel(context, id + "panel", d, definition, lv);
    nameBodies(context, panel, "S1 PinSim bottom", color(0.75, 0.6, 0.4));

    var pieces = [];
    var i = 0;
    for (var f in corners(d))
    {
        stage[] = "corner piece " ~ f.label;
        const name = "P2 Corner piece " ~ f.label;
        const body = buildCornerPiece(context, id + ("corner" ~ i), d, lv, f);
        warnings = concatenateArrays([warnings, finishCornerPiece(context, id + ("cornerFinish" ~ i), d, lv, f, body, name)]);
        nameBodies(context, body, name, orange);
        pieces = append(pieces, { "name" : name, "body" : body });
        i += 1;
    }
    for (var f in clips(d, definition))
    {
        stage[] = "edge clip " ~ f.label;
        const name = "P2 Edge clip " ~ f.label;
        const body = buildEdgeClip(context, id + ("clip" ~ i), d, lv, f);
        warnings = concatenateArrays([warnings, finishEdgeClip(context, id + ("clipFinish" ~ i), d, lv, f, body, name)]);
        nameBodies(context, body, name, orange);
        pieces = append(pieces, { "name" : name, "body" : body });
        i += 1;
    }

    var flippers = {};
    if (definition.showRefs)
    {
        stage[] = "references";
        flippers = buildPinsimRefs(context, id + "ref", d, lv);
    }
    stage[] = "clearances";
    warnings = concatenateArrays([warnings, clearanceWarnings(context, d, pieces, flippers)]);
    stage[] = "screw clearances";
    var own = [panel];
    for (var p in pieces)
        own = append(own, p.body);
    warnings = concatenateArrays([warnings, screwClearanceWarnings(context, id, d, lv, qUnion(own))]);
    if (size(warnings) > 0)
        reportFeatureWarning(context, id, joinStrings(warnings, "; "));
}

annotation { "Feature Type Name" : "PinSim bottom",
        "Feature Type Description" : "S1 laser-cut PinSim bottom panel with P2 glued corner pieces and edge clips (M3 inserts, screwed from below)." }
export const pinsimBottom = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "S1 panel", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Bottom thickness (unit ply, 1/4 in PureBond 5.16)" }
            isLength(definition.bottomThickness, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "Clearance to the walls per side" }
            isLength(definition.panelClearance, { (millimeter) : [0, 0.5, 5] } as LengthBoundSpec);
            annotation { "Name" : "Notch clearance around the pieces" }
            isLength(definition.notchClearance, { (millimeter) : [0, 0.3, 5] } as LengthBoundSpec);
            annotation { "Name" : "Screw clearance hole (M3)" }
            isLength(definition.screwClearance, { (millimeter) : [2, 3.4, 10] } as LengthBoundSpec);
            annotation { "Name" : "Back corner screw length (M3 button head, no foot)" }
            isLength(definition.backScrewLength, { (millimeter) : [4, 10, 30] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "P2 pieces", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Collar wall thickness" }
            isLength(definition.collarWall, { (millimeter) : [1, 3, 10] } as LengthBoundSpec);
            annotation { "Name" : "Collar length along each wall (corner pieces)" }
            isLength(definition.collarLength, { (millimeter) : [10, 30, 100] } as LengthBoundSpec);
            annotation { "Name" : "Corner ledge size (square)" }
            isLength(definition.ledgeSize, { (millimeter) : [10, 24, 100] } as LengthBoundSpec);
            annotation { "Name" : "Ledge thickness above the panel" }
            isLength(definition.ledgeT, { (millimeter) : [3, 7.5, 30] } as LengthBoundSpec);
            annotation { "Name" : "Corner relief (square pocket for a corner strip)" }
            isLength(definition.cornerRelief, { (millimeter) : [0, 7.5, 20] } as LengthBoundSpec);
            annotation { "Name" : "Corner bottom skin (relief starts above it)" }
            isLength(definition.cornerSkin, { (millimeter) : [0.5, 2, 10] } as LengthBoundSpec);
            annotation { "Name" : "Sand allowance below the wall edges" }
            isLength(definition.sandAllowance, { (millimeter) : [0, 0.3, 2] } as LengthBoundSpec);
            annotation { "Name" : "Heat-set insert hole diameter (M3 Voron 5 x 4: 4.7)" }
            isLength(definition.insertDiameter, { (millimeter) : [3, 4.7, 6] } as LengthBoundSpec);
            annotation { "Name" : "Heat-set insert pocket depth (screw clearance hole above it)" }
            isLength(definition.insertDepth, { (millimeter) : [3, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "Corner insert centre from the inner wall faces (diagonal)" }
            isLength(definition.cornerInsertOffset, { (millimeter) : [3, 12.1, 50] } as LengthBoundSpec);
            annotation { "Name" : "Front corner pieces: collar top Z (back pieces end at the ledge top)" }
            isLength(definition.frontCollarTop, { (millimeter) : [5, 28, 200] } as LengthBoundSpec);
            annotation { "Name" : "Front corner pieces: diagonal gusset wall over the corner relief" }
            isLength(definition.gussetWall, { (millimeter) : [0.5, 2.5, 20] } as LengthBoundSpec);
            annotation { "Name" : "Edge clips on the front and back walls (off: corners only)" }
            definition.edgeClips is boolean;
            annotation { "Name" : "Edge clip length" }
            isLength(definition.clipLength, { (millimeter) : [10, 24, 100] } as LengthBoundSpec);
            annotation { "Name" : "Edge clip ledge depth from the wall" }
            isLength(definition.clipDepth, { (millimeter) : [8, 16, 100] } as LengthBoundSpec);
            annotation { "Name" : "Front clip centre X" }
            isLength(definition.frontClipX, { (millimeter) : [0, 241.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Back clip centre X (clear of the cable hole and P1)" }
            isLength(definition.backClipX, { (millimeter) : [0, 180, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Min clearance (cable hole, P1, flippers, T-nuts)" }
            isLength(definition.minClearance, { (millimeter) : [0, 2, 50] } as LengthBoundSpec);
            annotation { "Name" : "Min clearance below the T-nut flanges" }
            isLength(definition.flangeClearance, { (millimeter) : [0, 1.5, 50] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "Feet (screw-on rubber, on the 2 front corner screws)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Foot face diameter against S1" }
            isLength(definition.footBoxDiameter, { (millimeter) : [5, 18, 60] } as LengthBoundSpec);
            annotation { "Name" : "Foot floor face diameter (head recess side)" }
            isLength(definition.footFloorDiameter, { (millimeter) : [5, 15, 60] } as LengthBoundSpec);
            annotation { "Name" : "Foot thickness" }
            isLength(definition.footThickness, { (millimeter) : [1, 5, 30] } as LengthBoundSpec);
            annotation { "Name" : "Rubber under the screw head (to measure)" }
            isLength(definition.footRubber, { (millimeter) : [0, 2, 20] } as LengthBoundSpec);
            annotation { "Name" : "Foot screw length (M3 button head, under the head)" }
            isLength(definition.footScrewLength, { (millimeter) : [4, 12, 40] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "PinSim box (from its laser files; shared names with Build B docking)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Unit / PinSim width" }
            isLength(definition.unitW, { (millimeter) : [100, 482.6, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim front outer face Y" }
            isLength(definition.pinsimFrontY, { (millimeter) : [-1000, -157.2, 0] } as LengthBoundSpec);
            annotation { "Name" : "PinSim front / side wall thickness" }
            isLength(definition.pinsimWallT, { (millimeter) : [3, 6.35, 20] } as LengthBoundSpec);
            annotation { "Name" : "Gap PinSim back to U3 front" }
            isLength(definition.gap, { (millimeter) : [1, 2, 10] } as LengthBoundSpec);
            annotation { "Name" : "PinSim back panel thickness" }
            isLength(definition.pinsimBackT, { (millimeter) : [3, 6, 20] } as LengthBoundSpec);
            annotation { "Name" : "PinSim front height" }
            isLength(definition.pinsimFrontH, { (millimeter) : [20, 60, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim back height" }
            isLength(definition.pinsimBackH, { (millimeter) : [20, 98.3, 300] } as LengthBoundSpec);
            annotation { "Name" : "PinSim top panel underside Z at the back panel" }
            isLength(definition.pinsimTopInnerZ, { (millimeter) : [20, 90, 300] } as LengthBoundSpec);
            annotation { "Name" : "Flipper button centre from the front outer face" }
            isLength(definition.flipperFromFront, { (millimeter) : [0, 95.25, 300] } as LengthBoundSpec);
            annotation { "Name" : "Flipper button centre Z" }
            isLength(definition.flipperZ, { (millimeter) : [0, 37.84, 300] } as LengthBoundSpec);
            annotation { "Name" : "Flipper button body diameter (nut / switch envelope)" }
            isLength(definition.flipperDiameter, { (millimeter) : [5, 34, 100] } as LengthBoundSpec);
            annotation { "Name" : "Flipper button body depth from the side wall" }
            isLength(definition.flipperDepth, { (millimeter) : [5, 45, 200] } as LengthBoundSpec);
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
            annotation { "Name" : "Show REF walls, flipper bodies and feet", "Default" : true }
            definition.showRefs is boolean;
        }
    }
    {
        var stage = new box("parameters");
        try
        {
            buildPinsimBottom(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("PinSim bottom failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
