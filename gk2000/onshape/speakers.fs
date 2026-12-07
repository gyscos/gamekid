FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Build B screen unit: speaker mounts P4L / P4R, with the grille built in.
 *
 * U4 has one plain stadium cutout per speaker. Behind it, P4 is glued (epoxy) to the back of U4; the bought enclosed
 * speaker (3070 type, 30 x 70 x 17, 4 ear holes on 24 x 64) screws onto P4's back with M3 screws into heat-set
 * inserts, so it stays removable. The speaker's cone recess (coneWidth x coneLength) is coneOffsetV above the
 * hole-pattern centre: the cone sits towards the wire end, and both speakers sit wires down (coneOffsetV -3.4, so the
 * box reaches further up than down), so P4R is P4L mirrored.
 *
 * P4, along n (depth behind the U4 outer surface; t = board thickness, n1 = t + plateThickness):
 *  - grille: the first layers of the print (n1 - grilleThickness .. n1), right on the speaker's front face, over the
 *    cone recess: up/down triangles (rows along u, a lattice line through the cone centre, so the pattern is
 *    mirror-symmetric), shrunk by the web; all the same size unless triangleFade > 0;
 *  - funnel: from the grille's rim, a straight taper (filleted at both ends) up to the ridge top, flushGap under the
 *    U4 face; the ridge's outer wall fits the U4 cutout and locates P4 (lead-in chamfer on its top edge), centred by
 *    4 crush ribs (sides and ends) that start RIB_START_MM under the ridge top, so they stay hidden, and grow to
 *    full height over RIB_TAPER_MM (a cone lead-in, so the ribs ease into the cutout);
 *  - glue lip: lipWidth around the ridge on the bonding face (n = t), with a catch moat at the ridge and radial
 *    open-ended glue grooves out to the edge (glue on the lip only, never in the moat side of the ridge);
 *  - W1 carrier arms: two pads (M3 insert each) at u = carrierArmU from the nearer side face, +-carrierBoltDv about
 *    the cone centre, each joined to the body by the shortest route (a bar aimed at the nearer stadium end centre).
 *    W1 rests on them and bolts into them, so plateThickness must equal the screen stack's frameT;
 *  - speaker (n1 ..), REF body.
 *
 * Modelling frame: face-local (x = u - uc, y = v - centreV, z = -n), mapped to the unit frame with the spec's
 * P(u, v, n) transform, so every part is built in its installed position.
 * Print orientation: back face (speaker side, grille) down; no supports. Vertical edges in print (along n) are
 * rounded where the arms meet the lip; the insert pockets open on the back face with a lead-in chamfer.
 */

/** Small overlap so that boolean tools cross the faces they cut. */
const OVERLAP_MM = 0.5;
/** Minimum plastic wall around an insert or between two cuts. */
const MIN_WALL_MM = 1.2;
/** Depth of the 45 deg lead-in chamfer at the mouth of every heat-set insert pocket. */
const INSERT_LEAD_IN_MM = 0.4;
/** Vertical direction of P4 in print, in the face-local frame (along n). */
const PRINT_VERTICAL = vector(0, 0, 1);
/** Fillet radius on vertical edges beside a small cylindrical face (radius under SMALL_FEATURE_R_MM). */
const EDGE_ROUND_SMALL_R_MM = 0.5;
const SMALL_FEATURE_R_MM = 2;
/** Vertical edges shorter than this stay sharp. */
const EDGE_ROUND_MIN_LENGTH_MM = 1;
/** mm: the funnel cutter reaches this far in front of the U4 face and this far beyond the ridge sideways. */
const FUNNEL_CLEAR_MM = 5;
/** Minimum width of a grille web (two 0.4 perimeters). */
const MIN_WEB_MM = 0.8;
/** Crush rib diameter (half-round on the ridge wall) and how far under the ridge top the ribs start. */
const RIB_DIA_MM = 1.6;
const RIB_START_MM = 0.5;
/** Length of the cone that brings a rib from flush with the ridge wall to full height (0.5 proud: about 18 deg). */
const RIB_TAPER_MM = 1.5;
/** Smallest cone tip radius, for ribs almost as tall as their radius. */
const RIB_TIP_MIN_R_MM = 0.1;

const BOARD_BOUNDS = { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec;
const TILT_BOUNDS = { (degree) : [0, 20, 60] } as AngleBoundSpec;
const FACE_BASE_Z_BOUNDS = { (millimeter) : [0, 98.3, 1000] } as LengthBoundSpec;
const CENTRE_U_LEFT_BOUNDS = { (millimeter) : [0, 67.4, 2000] } as LengthBoundSpec;
const CENTRE_U_RIGHT_BOUNDS = { (millimeter) : [0, 415.2, 2000] } as LengthBoundSpec;
const CENTRE_V_BOUNDS = { (millimeter) : [0, 101.8, 1000] } as LengthBoundSpec;

const CONE_OFFSET_BOUNDS = { (millimeter) : [-50, -3.4, 50] } as LengthBoundSpec;
const CONE_WIDTH_BOUNDS = { (millimeter) : [5, 26.5, 200] } as LengthBoundSpec;
const CONE_LENGTH_BOUNDS = { (millimeter) : [5, 38.3, 300] } as LengthBoundSpec;
const GRILLE_T_BOUNDS = { (millimeter) : [0.6, 2, 6] } as LengthBoundSpec;
const TRI_SIDE_BOUNDS = { (millimeter) : [2, 6.5, 30] } as LengthBoundSpec;
const TRI_WEB_BOUNDS = { (millimeter) : [0.4, 0.85, 10] } as LengthBoundSpec;
const TRI_FADE_BOUNDS = { (unitless) : [0, 0, 0.9] } as RealBoundSpec;
const GRILLE_MARGIN_BOUNDS = { (millimeter) : [0, 0.6, 10] } as LengthBoundSpec;
const RIDGE_WIDTH_BOUNDS = { (millimeter) : [10, 51.7, 300] } as LengthBoundSpec;
const FLUSH_GAP_BOUNDS = { (millimeter) : [0, 0.2, 5] } as LengthBoundSpec;
const TOP_FLAT_BOUNDS = { (millimeter) : [0, 1.5, 10] } as LengthBoundSpec;
const LEAD_IN_BOUNDS = { (millimeter) : [0, 0.4, 3] } as LengthBoundSpec;
const RIB_HEIGHT_BOUNDS = { (millimeter) : [0, 0.5, 0.8] } as LengthBoundSpec;
const FILLET_BOUNDS = { (millimeter) : [0, 2, 20] } as LengthBoundSpec;
const LIP_WIDTH_BOUNDS = { (millimeter) : [2, 10, 50] } as LengthBoundSpec;
const PLATE_THICKNESS_BOUNDS = { (millimeter) : [2, 9, 30] } as LengthBoundSpec;
const GROOVE_DEPTH_BOUNDS = { (millimeter) : [0, 0.5, 2] } as LengthBoundSpec;
const GROOVE_WIDTH_BOUNDS = { (millimeter) : [0.5, 2, 6] } as LengthBoundSpec;
const GROOVE_PITCH_BOUNDS = { (millimeter) : [2, 7, 30] } as LengthBoundSpec;
const MOAT_WIDTH_BOUNDS = { (millimeter) : [0, 1, 5] } as LengthBoundSpec;

const HOLE_ACROSS_BOUNDS = { (millimeter) : [0, 24, 100] } as LengthBoundSpec;
const HOLE_ALONG_BOUNDS = { (millimeter) : [0, 64, 200] } as LengthBoundSpec;
const INSERT_DIAMETER_BOUNDS = { (millimeter) : [1, 4.7, 10] } as LengthBoundSpec;
const INSERT_DEPTH_BOUNDS = { (millimeter) : [1, 6, 20] } as LengthBoundSpec;
const SPEAKER_WIDTH_BOUNDS = { (millimeter) : [5, 30, 200] } as LengthBoundSpec;
const SPEAKER_LENGTH_BOUNDS = { (millimeter) : [5, 70, 300] } as LengthBoundSpec;
const SPEAKER_DEPTH_BOUNDS = { (millimeter) : [1, 17, 200] } as LengthBoundSpec;

function v2(x is number, y is number) returns Vector
{
    return vector(x, y) * millimeter;
}

function v3(x is number, y is number, z is number) returns Vector
{
    return vector(x, y, z) * millimeter;
}

function mm(value is ValueWithUnits) returns number
{
    return value / millimeter;
}

/** Plane at depth n behind the face (face-local frame), normal pointing out of the face; sketch (x, y) = (u, v). */
function depthPlane(n is number) returns Plane
{
    return plane(v3(0, 0, -n), vector(0, 0, 1), vector(1, 0, 0));
}

/**
 * Rounded rectangle centred at (cx, cy) with half sizes (hx, hy). The corner radius is clamped to min(hx, hy),
 * so r >= min(hx, hy) gives a stadium (or a circle when hx == hy).
 */
function skRoundedRect(sk is Sketch, name is string, cx is number, cy is number, hx is number, hy is number, r is number)
{
    const eps = 1e-6;
    const rc = min(r, min(hx, hy));
    if (rc < eps)
    {
        skRectangle(sk, name, { "firstCorner" : v2(cx - hx, cy - hy), "secondCorner" : v2(cx + hx, cy + hy) });
        return;
    }
    const sx = hx - rc;
    const sy = hy - rc;
    if (sx < eps && sy < eps)
    {
        skCircle(sk, name, { "center" : v2(cx, cy), "radius" : rc * millimeter });
        return;
    }
    // Corners counter-clockwise from (+x, +y); corner i spans the angles 90 i .. 90 (i + 1) deg.
    const signs = [[1, 1], [-1, 1], [-1, -1], [1, -1]];
    var arcEnds = [];
    var arcStarts = [];
    for (var i = 0; i < 4; i += 1)
    {
        const c = [cx + signs[i][0] * sx, cy + signs[i][1] * sy];
        const a0 = i * 90 * degree;
        const p0 = v2(c[0] + rc * cos(a0), c[1] + rc * sin(a0));
        const pm = v2(c[0] + rc * cos(a0 + 45 * degree), c[1] + rc * sin(a0 + 45 * degree));
        const p1 = v2(c[0] + rc * cos(a0 + 90 * degree), c[1] + rc * sin(a0 + 90 * degree));
        skArc(sk, name ~ "a" ~ i, { "start" : p0, "mid" : pm, "end" : p1 });
        arcStarts = append(arcStarts, p0);
        arcEnds = append(arcEnds, p1);
    }
    for (var i = 0; i < 4; i += 1)
    {
        const p0 = arcEnds[i];
        const p1 = arcStarts[(i + 1) % 4];
        if (norm(p1 - p0) > eps * millimeter)
            skLineSegment(sk, name ~ "l" ~ i, { "start" : p0, "end" : p1 });
    }
}

/** Extrudes the regions of a sketch lying at depth n0 inwards (towards +n) down to depth n1; returns the bodies. */
function extrudeDepth(context is Context, id is Id, sketchId is Id, n0 is number, n1 is number) returns Query
{
    opExtrude(context, id, {
                "entities" : qSketchRegion(sketchId),
                "direction" : vector(0, 0, -1),
                "endBound" : BoundingType.BLIND,
                "endDepth" : (n1 - n0) * millimeter
            });
    return qCreatedBy(id, EntityType.BODY);
}

/** Prism of one or more rounded rectangles (all [cx, cy, hx, hy, r]) between depths n0 < n1. */
function prismRoundedRects(context is Context, id is Id, sketches is box, rects is array, n0 is number, n1 is number) returns Query
{
    var sk = newSketchOnPlane(context, id + "sk", { "sketchPlane" : depthPlane(n0) });
    for (var i = 0; i < size(rects); i += 1)
    {
        const r = rects[i];
        skRoundedRect(sk, "r" ~ i, r[0], r[1], r[2], r[3], r[4]);
    }
    skSolve(sk);
    sketches[] = append(sketches[], id + "sk");
    return extrudeDepth(context, id + "ex", id + "sk", n0, n1);
}

/** Cylinders of the given radius at the given (x, y) centres (unitless Vectors), between depths n0 < n1. */
function prismCircles(context is Context, id is Id, sketches is box, centres is array, radius is number, n0 is number,
    n1 is number) returns Query
{
    var rects = [];
    for (var c in centres)
        rects = append(rects, [c[0], c[1], radius, radius, radius]);
    return prismRoundedRects(context, id, sketches, rects, n0, n1);
}

/** Distance from p to the core segment (0, -s)..(0, s) of a stadium whose long axis is y. */
function stadiumCoreDistance(p is Vector, s is number) returns number
{
    const yc = max(-s, min(s, p[1]));
    return sqrt(p[0] ^ 2 + (p[1] - yc) ^ 2);
}

/** Unit-frame placement of the face-local frame at the grille centre (uc, vc) on the U4 outer surface. */
function faceCoordSystem(definition is map, uc is number) returns CoordSystem
{
    const tilt = definition.faceTilt;
    const vc = mm(definition.centreV);
    const origin = v3(uc, sin(tilt) * vc, mm(definition.faceBaseZ) + cos(tilt) * vc);
    return coordSystem(origin, vector(1, 0, 0), vector(0, -cos(tilt), sin(tilt)));
}

/** Heat-set insert pocket cutters (insertDiameter x insertDepth, INSERT_LEAD_IN_MM lead-in) at `centres`, opening at depth nTop. */
function insertPockets(context is Context, id is Id, definition is map, sketches is box, centres is array, nTop is number) returns Query
{
    const r = mm(definition.insertDiameter) / 2;
    const holes = prismCircles(context, id + "hole", sketches, centres, r, nTop - mm(definition.insertDepth), nTop + OVERLAP_MM);
    for (var i = 0; i < size(centres); i += 1)
    {
        const p = centres[i];
        fCone(context, id + "leadIn" + ("c" ~ i), {
                    "bottomCenter" : v3(p[0], p[1], -(nTop + OVERLAP_MM)),
                    "topCenter" : v3(p[0], p[1], -(nTop - INSERT_LEAD_IN_MM)),
                    "bottomRadius" : (r + INSERT_LEAD_IN_MM + OVERLAP_MM) * millimeter,
                    "topRadius" : r * millimeter
                });
    }
    return qUnion([holes, qCreatedBy(id + "leadIn", EntityType.BODY)]);
}

/** Closed polygon of unitless (x, y) points as line segments. */
function skPolygon(sk is Sketch, name is string, pts is array)
{
    for (var i = 0; i < size(pts); i += 1)
    {
        const a = pts[i];
        const b = pts[(i + 1) % size(pts)];
        skLineSegment(sk, name ~ "l" ~ i, { "start" : v2(a[0], a[1]), "end" : v2(b[0], b[1]) });
    }
}

/** Prism of closed polygons (arrays of unitless (x, y) points) between depths n0 < n1. */
function prismPolygons(context is Context, id is Id, sketches is box, polys is array, n0 is number, n1 is number) returns Query
{
    var sk = newSketchOnPlane(context, id + "sk", { "sketchPlane" : depthPlane(n0) });
    for (var i = 0; i < size(polys); i += 1)
        skPolygon(sk, "p" ~ i, polys[i]);
    skSolve(sk);
    sketches[] = append(sketches[], id + "sk");
    return extrudeDepth(context, id + "ex", id + "sk", n0, n1);
}

/**
 * Fillet of radius r at `corner` of the polyline prev -> corner -> next (unitless 2D points): the tangent points p1
 * (on the incoming side) and p2 (outgoing) and the arc's midpoint. r = 0 gives p1 = p2 = corner.
 */
function cornerFillet(prev is Vector, corner is Vector, next is Vector, r is number) returns map
{
    if (r <= 0)
        return { "p1" : corner, "p2" : corner, "mid" : corner, "tangent" : 0 };
    const d1 = normalize(corner - prev);
    const d2 = normalize(next - corner);
    const turn = acos(max(-1, min(1, dot(d1, d2))));
    const tangent = r * tan(turn / 2);
    const p1 = corner - d1 * tangent;
    const p2 = corner + d2 * tangent;
    const isLeftTurn = d1[0] * d2[1] - d1[1] * d2[0] > 0;
    const inward = isLeftTurn ? vector(-d1[1], d1[0]) : vector(d1[1], -d1[0]);
    const centre = p1 + inward * r;
    return { "p1" : p1, "p2" : p2, "mid" : centre + normalize(corner - centre) * r, "tangent" : tangent };
}

/** Closed polygon (unitless points) with a fillet of radii[i] at each vertex (0 = sharp). */
function skFilletedPolygon(sk is Sketch, name is string, pts is array, radii is array)
{
    const count = size(pts);
    var corners = [];
    for (var i = 0; i < count; i += 1)
        corners = append(corners, cornerFillet(pts[(i + count - 1) % count], pts[i], pts[(i + 1) % count], radii[i]));
    for (var i = 0; i < count; i += 1)
    {
        const c = corners[i];
        if (radii[i] > 0)
            skArc(sk, name ~ "a" ~ i, { "start" : v2(c.p1[0], c.p1[1]), "mid" : v2(c.mid[0], c.mid[1]), "end" : v2(c.p2[0], c.p2[1]) });
        const nextStart = corners[(i + 1) % count].p1;
        if (norm(nextStart - c.p2) > 1e-6)
            skLineSegment(sk, name ~ "l" ~ i, { "start" : v2(c.p2[0], c.p2[1]), "end" : v2(nextStart[0], nextStart[1]) });
    }
}

/** Distance from p to the core segment (0, cy - s)..(0, cy + s) of a stadium whose long axis is y. */
function coreDistance(p is Vector, cy is number, s is number) returns number
{
    return stadiumCoreDistance(vector(p[0], p[1] - cy), s);
}

/** Sizes of one mount in its face-local frame (unitless mm), from the definition. */
function layout(definition is map, uc is number) returns map
{
    const t = mm(definition.boardThickness);
    const n1 = t + mm(definition.plateThickness);
    const rOut = mm(definition.ridgeWidth) / 2;
    const unitW = mm(definition.unitWidth);
    const isLeft = uc < unitW / 2;
    const ha = mm(definition.holeAcross) / 2;
    const hb = mm(definition.holeAlong) / 2;
    return {
            "t" : t,
            "n1" : n1,
            "nGrille" : n1 - mm(definition.grilleThickness),
            "nTop" : mm(definition.flushGap),
            "cy" : mm(definition.coneOffsetV),
            "rGrille" : mm(definition.coneWidth) / 2,
            "seg" : (mm(definition.coneLength) - mm(definition.coneWidth)) / 2,
            "rOut" : rOut,
            "rTop" : rOut - mm(definition.ridgeTopFlat),
            "rLip" : rOut + mm(definition.lipWidth),
            "inserts" : [vector(ha, hb), vector(-ha, hb), vector(-ha, -hb), vector(ha, -hb)],
            "xBolt" : (isLeft ? mm(definition.carrierArmU) : unitW - mm(definition.carrierArmU)) - uc
        };
}

/**
 * The W1 carrier arms: pads (insert centres) at (xBolt, cy +- carrierBoltDv), each joined to the body by a bar aimed
 * at the centre of the nearer stadium end (the shortest route to the lip). Returns { "pads", "bars" (polygons),
 * "axes" ([start, end] of each bar) }.
 */
function carrierArms(definition is map, lay is map) returns map
{
    const halfW = mm(definition.carrierArmWidth) / 2;
    var pads = [];
    var bars = [];
    var axes = [];
    for (var sign in [-1, 1])
    {
        const pad = vector(lay.xBolt, lay.cy + sign * mm(definition.carrierBoltDv));
        const root = vector(0, lay.cy + sign * lay.seg);
        const d = normalize(pad - root);
        const side = vector(-d[1], d[0]) * halfW;
        pads = append(pads, pad);
        bars = append(bars, [root + side, pad + side, pad - side, root - side]);
        axes = append(axes, [root, pad]);
    }
    return { "pads" : pads, "bars" : bars, "axes" : axes };
}

/** Whether p lies on one of the arms (within halfW + margin of a bar's axis, or on its pad). */
function isOnArm(arms is map, p is Vector, halfW is number, margin is number) returns boolean
{
    for (var axis in arms.axes)
    {
        const len = norm(axis[1] - axis[0]);
        const d = (axis[1] - axis[0]) / len;
        const rel = p - axis[0];
        const along = dot(rel, d);
        if (along >= 0 && along <= len + halfW && abs(rel[0] * d[1] - rel[1] * d[0]) <= halfW + margin)
            return true;
    }
    return false;
}

/**
 * Points every ~pitch along the stadium outline of radius r around the core (0, cy -+ s), with their outward normals:
 * array of { "p", "n" } (unitless Vectors).
 */
function stadiumPoints(r is number, cy is number, s is number, pitch is number) returns array
{
    const perimeter = 4 * s + 2 * PI * r;
    const count = max(4, round(perimeter / pitch));
    var out = [];
    for (var k = 0; k < count; k += 1)
    {
        var d = (k + 0.5) * perimeter / count;
        if (d < 2 * s)
        {
            out = append(out, { "p" : vector(r, cy - s + d), "n" : vector(1, 0) });
            continue;
        }
        d -= 2 * s;
        if (d < PI * r)
        {
            const a = d / r * radian;
            out = append(out, { "p" : vector(r * cos(a), cy + s + r * sin(a)), "n" : vector(cos(a), sin(a)) });
            continue;
        }
        d -= PI * r;
        if (d < 2 * s)
        {
            out = append(out, { "p" : vector(-r, cy + s - d), "n" : vector(-1, 0) });
            continue;
        }
        d -= 2 * s;
        const a = PI * radian + d / r * radian;
        out = append(out, { "p" : vector(r * cos(a), cy - s + r * sin(a)), "n" : vector(cos(a), sin(a)) });
    }
    return out;
}

/**
 * Grille triangles (unitless polygons): up/down triangle tiling with rows along x and a lattice line through the cone
 * centre (mirror-symmetric up/down and left/right), each shrunk about its centroid by the web and graded by
 * 1 - triangleFade (d / rGrille)^2; only triangles wholly inside the cone recess less grilleMargin are kept.
 */
function grilleTriangles(definition is map, lay is map) returns array
{
    const side = mm(definition.triangleSide);
    const h = side * sqrt(3) / 2;
    const inradius = side / (2 * sqrt(3));
    const kWeb = (inradius - mm(definition.triangleWeb) / 2) / inradius;
    const reach = lay.rGrille - mm(definition.grilleMargin);
    const nRows = ceil((lay.rGrille + lay.seg) / h) + 1;
    const nCols = ceil(lay.rGrille / side) + 1;
    var out = [];
    for (var row = -nRows; row <= nRows; row += 1)
    {
        const y = lay.cy + row * h;
        const shift = abs(row) % 2 == 1 ? side / 2 : 0;
        for (var col = -nCols; col <= nCols; col += 1)
        {
            const x = col * side + shift;
            for (var tri in [[vector(x - side / 2, y), vector(x + side / 2, y), vector(x, y + h)],
                    [vector(x, y + h), vector(x + side, y + h), vector(x + side / 2, y)]])
            {
                const c = (tri[0] + tri[1] + tri[2]) / 3;
                const k = kWeb * (1 - definition.triangleFade * (coreDistance(c, lay.cy, lay.seg) / lay.rGrille) ^ 2);
                var pts = [];
                var isInside = true;
                for (var q in tri)
                {
                    const p = c + (q - c) * k;
                    isInside = isInside && coreDistance(p, lay.cy, lay.seg) <= reach;
                    pts = append(pts, p);
                }
                if (isInside)
                    out = append(out, pts);
            }
        }
    }
    return out;
}

/** Funnel radius (distance from the cone core) at depth n, ignoring the end fillets. */
function funnelRadius(lay is map, n is number) returns number
{
    return lay.rGrille + (lay.nGrille - n) * (lay.rTop - lay.rGrille) / (lay.nGrille - lay.nTop);
}

/** Throws if the cone, ridge, lip, grille, inserts and arms do not fit together. */
function checkLayout(definition is map, lay is map, arms is map)
{
    if (definition.coneLength < definition.coneWidth)
        throw regenError("Cone recess length must be at least its width (long axis along v)");
    if (lay.rTop < lay.rGrille + 1)
        throw regenError("Ridge too narrow for the cone recess: no room for the funnel");
    if (lay.nTop >= lay.t)
        throw regenError("Flush gap must be smaller than the board thickness");
    const lip = cornerFillet(vector(lay.rGrille, lay.nGrille), vector(lay.rTop, lay.nTop), vector(lay.rOut, lay.nTop),
        mm(definition.funnelLipR));
    if (lip.tangent > mm(definition.ridgeTopFlat) - mm(definition.ridgeLeadIn))
        throw regenError("Ridge top flat too narrow for the funnel lip fillet and the lead-in chamfer");
    const inradius = mm(definition.triangleSide) / (2 * sqrt(3));
    if (mm(definition.triangleWeb) < MIN_WEB_MM)
        throw regenError("Grille webs under " ~ MIN_WEB_MM ~ " mm (two perimeters)");
    if (mm(definition.triangleWeb) > inradius)
        throw regenError("Grille webs too wide for the triangle size");
    const insertR = mm(definition.insertDiameter) / 2;
    const depth = mm(definition.insertDepth);
    const rFunnel = depth > mm(definition.grilleThickness) ? funnelRadius(lay, lay.n1 - depth) : lay.rGrille;
    for (var p in lay.inserts)
    {
        const d = coreDistance(p, lay.cy, lay.seg);
        if (d < rFunnel + insertR + MIN_WALL_MM)
            throw regenError("Speaker inserts too close to the funnel");
        if (d > lay.rLip - insertR - MIN_WALL_MM)
            throw regenError("Speaker inserts outside the glue lip: widen the lip");
    }
    if (mm(definition.plateThickness) - depth - mm(definition.glueGrooveDepth) < 1)
        throw regenError("Mount too thin for the insert depth (keep >= 1 mm in front of the inserts)");
    if (definition.glueGrooveWidth >= definition.glueGroovePitch)
        throw regenError("Glue groove width must be smaller than the groove pitch");
    if (mm(definition.carrierArmWidth) / 2 < insertR + MIN_WALL_MM)
        throw regenError("Carrier arms too narrow for their inserts");
}

/**
 * Funnel cutter: the profile (x, n) grille rim -> taper -> ridge top, filleted at both ends, revolved about the two
 * stadium end centres and swept along the core between them. It also clears everything in front of the ridge top.
 */
function funnelCutter(context is Context, id is Id, definition is map, lay is map, sketches is box) returns Query
{
    const rFar = lay.rOut + FUNNEL_CLEAR_MM;
    const nFront = -FUNNEL_CLEAR_MM;
    const rFoot = mm(definition.funnelFootR);
    const rLip = mm(definition.funnelLipR);
    const half = [vector(0, lay.nGrille), vector(lay.rGrille, lay.nGrille), vector(lay.rTop, lay.nTop),
            vector(rFar, lay.nTop), vector(rFar, nFront), vector(0, nFront)];
    const halfRadii = [0, rFoot, rLip, 0, 0, 0];
    const full = [vector(-rFar, nFront), vector(-rFar, lay.nTop), vector(-lay.rTop, lay.nTop), vector(-lay.rGrille, lay.nGrille),
            vector(lay.rGrille, lay.nGrille), vector(lay.rTop, lay.nTop), vector(rFar, lay.nTop), vector(rFar, nFront)];
    const fullRadii = [0, 0, rLip, rFoot, rFoot, rLip, 0, 0];
    var tools = [];
    const ends = lay.seg > 0 ? [lay.cy - lay.seg, lay.cy + lay.seg] : [lay.cy];
    for (var i = 0; i < size(ends); i += 1)
    {
        // Sketch (x, y) = (x, n): normal +y, so the sketch y axis is -z = +n.
        var sk = newSketchOnPlane(context, id + ("end" ~ i), { "sketchPlane" : plane(v3(0, ends[i], 0), vector(0, 1, 0), vector(1, 0, 0)) });
        skFilletedPolygon(sk, "p", half, halfRadii);
        skSolve(sk);
        sketches[] = append(sketches[], id + ("end" ~ i));
        opRevolve(context, id + ("rev" ~ i), { "entities" : qSketchRegion(id + ("end" ~ i)),
                    "axis" : line(v3(0, ends[i], 0), vector(0, 0, 1)), "angleForward" : 2 * PI * radian });
        tools = append(tools, qCreatedBy(id + ("rev" ~ i), EntityType.BODY));
    }
    if (lay.seg > 0)
    {
        var sk = newSketchOnPlane(context, id + "core", { "sketchPlane" : plane(v3(0, lay.cy - lay.seg, 0), vector(0, 1, 0), vector(1, 0, 0)) });
        skFilletedPolygon(sk, "p", full, fullRadii);
        skSolve(sk);
        sketches[] = append(sketches[], id + "core");
        opExtrude(context, id + "sweep", { "entities" : qSketchRegion(id + "core"), "direction" : vector(0, 1, 0),
                    "endBound" : BoundingType.BLIND, "endDepth" : 2 * lay.seg * millimeter });
        tools = append(tools, qCreatedBy(id + "sweep", EntityType.BODY));
    }
    return qUnion(tools);
}

/**
 * Glue channel cutter on the bonding face (n t - OVERLAP_MM .. t + glueGrooveDepth): a catch moat moatWidth wide around
 * the ridge, plus radial open-ended grooves every ~glueGroovePitch along the lip from the moat out through the lip's
 * edge (none where they would run into an arm). Nothing is cut under the ridge.
 */
function glueChannels(context is Context, id is Id, definition is map, lay is map, arms is map, sketches is box) returns Query
{
    const n0 = lay.t - OVERLAP_MM;
    const nGroove = lay.t + mm(definition.glueGrooveDepth);
    const halfW = mm(definition.glueGrooveWidth) / 2;
    const rMid = (lay.rOut + lay.rLip + 1) / 2;
    const halfL = (lay.rLip + 1 - lay.rOut) / 2 + OVERLAP_MM;
    const armHalfW = mm(definition.carrierArmWidth) / 2;
    var grooves = [];
    for (var sp in stadiumPoints(rMid, lay.cy, lay.seg, mm(definition.glueGroovePitch)))
    {
        if (isOnArm(arms, sp.p + sp.n * (halfL - OVERLAP_MM), armHalfW, halfW + OVERLAP_MM))
            continue;
        const along = sp.n * halfL;
        const across = vector(-sp.n[1], sp.n[0]) * halfW;
        grooves = append(grooves, [sp.p - along - across, sp.p + along - across, sp.p + along + across, sp.p - along + across]);
    }
    var channels = [prismPolygons(context, id + "grooves", sketches, grooves, n0, nGroove)];
    const moat = mm(definition.moatWidth);
    if (moat > 0)
        channels = append(channels, prismRoundedRects(context, id + "moat", sketches,
                    [[0, lay.cy, lay.rOut + moat, lay.rOut + moat + lay.seg, lay.rOut + moat]], n0, nGroove));
    const ridge = prismRoundedRects(context, id + "ridge", sketches, [[0, lay.cy, lay.rOut, lay.rOut + lay.seg, lay.rOut]],
        n0 - OVERLAP_MM, nGroove + OVERLAP_MM);
    opBoolean(context, id + "keepRidge", { "targets" : qUnion(channels), "tools" : ridge, "operationType" : BooleanOperationType.SUBTRACTION });
    return qUnion(channels);
}

/** Crush rib axes (unitless (x, y)) on the ridge wall: middle of each side and each end; crests ribHeight proud. */
function crushRibs(definition is map, lay is map) returns array
{
    const r = lay.rOut + mm(definition.ribHeight) - RIB_DIA_MM / 2;
    return [vector(r, lay.cy), vector(-r, lay.cy), vector(0, lay.cy + lay.seg + r), vector(0, lay.cy - lay.seg - r)];
}

/**
 * Rib lead-in cones on the rib axes (unitless (x, y)): radius tipR at depth n0 (the crest flush with the ridge wall)
 * growing to RIB_DIA_MM / 2 at depth n1; returns the bodies.
 */
function ribTips(context is Context, id is Id, axes is array, n0 is number, n1 is number, tipR is number) returns Query
{
    for (var i = 0; i < size(axes); i += 1)
    {
        const a = axes[i];
        fCone(context, id + ("c" ~ i), {
                    "topCenter" : v3(a[0], a[1], -n0),
                    "bottomCenter" : v3(a[0], a[1], -n1),
                    "topRadius" : tipR * millimeter,
                    "bottomRadius" : RIB_DIA_MM / 2 * millimeter
                });
    }
    return qCreatedBy(id, EntityType.BODY);
}

/** Points on the stadium loop of radius r at depth n (line midpoints and 45 deg arc points), for edge queries. */
function stadiumLoopPoints(lay is map, r is number, n is number) returns array
{
    const c = r * cos(45 * degree);
    return [v3(r, lay.cy, -n), v3(-r, lay.cy, -n), v3(c, lay.cy + lay.seg + c, -n), v3(-c, lay.cy + lay.seg + c, -n),
            v3(c, lay.cy - lay.seg - c, -n), v3(-c, lay.cy - lay.seg - c, -n)];
}

/** Builds one mount in the face-local frame; returns it. */
function buildMount(context is Context, id is Id, definition is map, lay is map, arms is map, sketches is box, stage is box,
    sideName is string) returns Query
{
    const lip = prismRoundedRects(context, id + "lip", sketches, [[0, lay.cy, lay.rLip, lay.rLip + lay.seg, lay.rLip]], lay.t, lay.n1);
    const ridge = prismRoundedRects(context, id + "ridge", sketches, [[0, lay.cy, lay.rOut, lay.rOut + lay.seg, lay.rOut]],
        lay.nTop, lay.t + OVERLAP_MM);
    const bars = prismPolygons(context, id + "bars", sketches, arms.bars, lay.t, lay.n1);
    const pads = prismCircles(context, id + "pads", sketches, arms.pads, mm(definition.carrierArmWidth) / 2, lay.t, lay.n1);
    const mount = qUnion([lip, ridge, bars, pads]);
    opBoolean(context, id + "union", { "tools" : mount, "operationType" : BooleanOperationType.UNION });

    stage[] = "arm roots " ~ sideName;
    const rounding = roundEdgesAlong(context, id + "round", mount, PRINT_VERTICAL, mm(definition.armRootR));
    if (rounding.failed > 0)
        reportFeatureWarning(context, id, "Speakers: " ~ rounding.failed ~ " arm root edges of P4" ~ sideName ~ " could not be rounded");

    stage[] = "ridge lead-in " ~ sideName;
    if (definition.ridgeLeadIn > 0)
        opChamfer(context, id + "leadIn", { "entities" : edgesThrough(qOwnedByBody(mount, EntityType.EDGE), stadiumLoopPoints(lay, lay.rOut, lay.nTop)),
                    "chamferType" : ChamferType.EQUAL_OFFSETS, "width" : definition.ridgeLeadIn });

    stage[] = "funnel " ~ sideName;
    opBoolean(context, id + "cutFunnel", { "targets" : mount, "tools" : funnelCutter(context, id + "funnel", definition, lay, sketches),
                "operationType" : BooleanOperationType.SUBTRACTION });

    stage[] = "glue channels " ~ sideName;
    if (definition.glueGrooveDepth > 0)
        opBoolean(context, id + "cutGlue", { "targets" : mount, "tools" : glueChannels(context, id + "glue", definition, lay, arms, sketches),
                    "operationType" : BooleanOperationType.SUBTRACTION });

    stage[] = "crush ribs " ~ sideName;
    if (definition.ribHeight > 0)
    {
        const axes = crushRibs(definition, lay);
        const nFull = lay.nTop + RIB_START_MM + RIB_TAPER_MM;
        // Down to the moat floor, so no rib end overhangs the moat in print.
        const ribs = prismCircles(context, id + "ribs", sketches, axes, RIB_DIA_MM / 2, nFull,
            lay.t + mm(definition.glueGrooveDepth) + OVERLAP_MM);
        const tipR = max(RIB_DIA_MM / 2 - mm(definition.ribHeight), RIB_TIP_MIN_R_MM);
        const tips = ribTips(context, id + "ribTips", axes, lay.nTop + RIB_START_MM, nFull, tipR);
        opBoolean(context, id + "uRibs", { "tools" : qUnion([mount, ribs, tips]), "operationType" : BooleanOperationType.UNION });
    }

    stage[] = "inserts " ~ sideName;
    const pockets = qUnion([insertPockets(context, id + "ins", definition, sketches, lay.inserts, lay.n1),
                insertPockets(context, id + "armIns", definition, sketches, arms.pads, lay.n1)]);
    opBoolean(context, id + "cutIns", { "targets" : mount, "tools" : pockets, "operationType" : BooleanOperationType.SUBTRACTION });

    stage[] = "grille " ~ sideName;
    const triangles = grilleTriangles(definition, lay);
    if (size(triangles) == 0)
        throw regenError("No grille triangle fits the cone recess");
    const holes = prismPolygons(context, id + "grille", sketches, triangles, lay.nGrille - OVERLAP_MM, lay.n1 + OVERLAP_MM);
    opBoolean(context, id + "cutGrille", { "targets" : mount, "tools" : holes, "operationType" : BooleanOperationType.SUBTRACTION });
    return mount;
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
 * Fillets the sharp straight edges of body running along axis (its vertical edges in print): radiusMm, or
 * EDGE_ROUND_SMALL_R_MM beside a small cylindrical face. Tangent seams and edges shorter than
 * EDGE_ROUND_MIN_LENGTH_MM are left alone. Each radius is applied in one operation when Onshape accepts it,
 * otherwise edge by edge, skipping the edges that fail.
 * Returns the edge counts { "rounded", "tooShort", "failed" }.
 */
function roundEdgesAlong(context is Context, id is Id, body is Query, axis is Vector, radiusMm is number) returns map
{
    const alongAxis = qParallelEdges(qOwnedByBody(body, EntityType.EDGE), axis);
    const radii = [radiusMm, EDGE_ROUND_SMALL_R_MM];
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

/** Builds one side (mount, optional speaker reference) and places it on the face. */
function buildSide(context is Context, id is Id, definition is map, uc is number, sideName is string, stage is box)
{
    var sketches = new box([]);
    const lay = layout(definition, uc);
    const arms = carrierArms(definition, lay);
    stage[] = "checks " ~ sideName;
    checkLayout(definition, lay, arms);

    stage[] = "mount " ~ sideName;
    const mount = buildMount(context, id + "mt", definition, lay, arms, sketches, stage, sideName);
    var bodies = [mount];
    var speaker = qNothing();
    if (definition.showSpeaker)
    {
        stage[] = "speaker reference " ~ sideName;
        speaker = prismRoundedRects(context, id + "spk", sketches,
            [[0, 0, mm(definition.speakerWidth) / 2, mm(definition.speakerLength) / 2, 2]], lay.n1,
            lay.n1 + mm(definition.speakerDepth));
        bodies = append(bodies, speaker);
    }

    stage[] = "cleanup " ~ sideName;
    var sketchBodies = [];
    for (var sid in sketches[])
        sketchBodies = append(sketchBodies, qCreatedBy(sid, EntityType.BODY));
    opDeleteBodies(context, id + "delSk", { "entities" : qUnion(sketchBodies) });

    stage[] = "placement " ~ sideName;
    opTransform(context, id + "place", { "bodies" : qUnion(bodies), "transform" : toWorld(faceCoordSystem(definition, uc)) });
    setProperty(context, { "entities" : mount, "propertyType" : PropertyType.NAME, "value" : "P4" ~ sideName ~ " Speaker mount" });
    if (definition.showSpeaker)
        setProperty(context, { "entities" : speaker, "propertyType" : PropertyType.NAME,
                    "value" : "REF Speaker 3070 " ~ sideName ~ " (bought)" });
}

annotation { "Feature Type Name" : "Speakers",
        "Feature Type Description" : "Build B speaker mounts P4L / P4R with built-in grilles, glued behind the U4 cutouts, in installed position." }
export const speakers = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Screen face", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Face board thickness" }
            isLength(definition.boardThickness, BOARD_BOUNDS);
            annotation { "Name" : "Face tilt from vertical" }
            isAngle(definition.faceTilt, TILT_BOUNDS);
            annotation { "Name" : "Face lower edge height (Z of C)" }
            isLength(definition.faceBaseZ, FACE_BASE_Z_BOUNDS);
            annotation { "Name" : "Left speaker centre u (hole pattern)" }
            isLength(definition.centreULeft, CENTRE_U_LEFT_BOUNDS);
            annotation { "Name" : "Right speaker centre u (hole pattern)" }
            isLength(definition.centreURight, CENTRE_U_RIGHT_BOUNDS);
            annotation { "Name" : "Speaker centre v (hole pattern)" }
            isLength(definition.centreV, CENTRE_V_BOUNDS);
        }

        annotation { "Group Name" : "Grille and funnel", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Grille thickness (first layers)" }
            isLength(definition.grilleThickness, GRILLE_T_BOUNDS);
            annotation { "Name" : "Triangle lattice side" }
            isLength(definition.triangleSide, TRI_SIDE_BOUNDS);
            annotation { "Name" : "Grille web width" }
            isLength(definition.triangleWeb, TRI_WEB_BOUNDS);
            annotation { "Name" : "Triangle shrink at the rim (fraction)" }
            isReal(definition.triangleFade, TRI_FADE_BOUNDS);
            annotation { "Name" : "Grille margin inside the cone recess" }
            isLength(definition.grilleMargin, GRILLE_MARGIN_BOUNDS);
            annotation { "Name" : "Ridge width (U4 cutout less 2 x 0.3 clearance, as P3)" }
            isLength(definition.ridgeWidth, RIDGE_WIDTH_BOUNDS);
            annotation { "Name" : "Ridge top below the U4 face" }
            isLength(definition.flushGap, FLUSH_GAP_BOUNDS);
            annotation { "Name" : "Ridge top flat width" }
            isLength(definition.ridgeTopFlat, TOP_FLAT_BOUNDS);
            annotation { "Name" : "Ridge lead-in chamfer" }
            isLength(definition.ridgeLeadIn, LEAD_IN_BOUNDS);
            annotation { "Name" : "Crush rib height on the ridge (0 = none; crush = height - cutout clearance)" }
            isLength(definition.ribHeight, RIB_HEIGHT_BOUNDS);
            annotation { "Name" : "Funnel fillet at the grille" }
            isLength(definition.funnelFootR, FILLET_BOUNDS);
            annotation { "Name" : "Funnel fillet at the lip" }
            isLength(definition.funnelLipR, FILLET_BOUNDS);
        }

        annotation { "Group Name" : "Mount body", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Mount thickness (= screen stack frameT)" }
            isLength(definition.plateThickness, PLATE_THICKNESS_BOUNDS);
            annotation { "Name" : "Glue lip width around the ridge" }
            isLength(definition.lipWidth, LIP_WIDTH_BOUNDS);
            annotation { "Name" : "Glue groove / moat depth (0 = none)" }
            isLength(definition.glueGrooveDepth, GROOVE_DEPTH_BOUNDS);
            annotation { "Name" : "Glue groove width (radial, open-ended)" }
            isLength(definition.glueGrooveWidth, GROOVE_WIDTH_BOUNDS);
            annotation { "Name" : "Glue groove pitch along the lip" }
            isLength(definition.glueGroovePitch, GROOVE_PITCH_BOUNDS);
            annotation { "Name" : "Catch moat width at the ridge (0 = none)" }
            isLength(definition.moatWidth, MOAT_WIDTH_BOUNDS);
            annotation { "Name" : "Unit width (W1 carrier arms are mirrored about its centre)" }
            isLength(definition.unitWidth, { (millimeter) : [100, 482.6, 2000] } as LengthBoundSpec);
            annotation { "Name" : "W1 bolt u from the nearer outer side face (screen stack carrierCleatU)" }
            isLength(definition.carrierArmU, { (millimeter) : [5, 106.5, 1000] } as LengthBoundSpec);
            annotation { "Name" : "W1 carrier arm width (= its end pad diameter)" }
            isLength(definition.carrierArmWidth, { (millimeter) : [5, 12, 50] } as LengthBoundSpec);
            annotation { "Name" : "W1 bolt offset from the cone centre, +-v (screen stack carrierScrewV0/V1)" }
            isLength(definition.carrierBoltDv, { (millimeter) : [0, 28, 500] } as LengthBoundSpec);
            annotation { "Name" : "Arm root fillet" }
            isLength(definition.armRootR, { (millimeter) : [0.5, 3, 20] } as LengthBoundSpec);
        }

        annotation { "Group Name" : "Speaker", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Cone recess centre above the hole-pattern centre (v; the cone is 3.4 towards the wire end: -3.4 = wires down)" }
            isLength(definition.coneOffsetV, CONE_OFFSET_BOUNDS);
            annotation { "Name" : "Cone recess width (u)" }
            isLength(definition.coneWidth, CONE_WIDTH_BOUNDS);
            annotation { "Name" : "Cone recess length (v)" }
            isLength(definition.coneLength, CONE_LENGTH_BOUNDS);
            annotation { "Name" : "Hole spacing across (u)" }
            isLength(definition.holeAcross, HOLE_ACROSS_BOUNDS);
            annotation { "Name" : "Hole spacing along (v)" }
            isLength(definition.holeAlong, HOLE_ALONG_BOUNDS);
            annotation { "Name" : "Insert hole diameter" }
            isLength(definition.insertDiameter, INSERT_DIAMETER_BOUNDS);
            annotation { "Name" : "Insert hole depth" }
            isLength(definition.insertDepth, INSERT_DEPTH_BOUNDS);
            annotation { "Name" : "Show speaker reference body" }
            definition.showSpeaker is boolean;
            annotation { "Name" : "Speaker width (u)" }
            isLength(definition.speakerWidth, SPEAKER_WIDTH_BOUNDS);
            annotation { "Name" : "Speaker length (v)" }
            isLength(definition.speakerLength, SPEAKER_LENGTH_BOUNDS);
            annotation { "Name" : "Speaker depth" }
            isLength(definition.speakerDepth, SPEAKER_DEPTH_BOUNDS);
        }
    }
    {
        var stage = new box("parameters");
        try
        {
            buildSide(context, id + "L", definition, mm(definition.centreULeft), "L", stage);
            buildSide(context, id + "R", definition, mm(definition.centreURight), "R", stage);
        }
        catch (e)
        {
            throw regenError("Speakers failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
