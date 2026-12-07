FeatureScript 3132;
import(path : "onshape/std/geometry.fs", version : "3132.0");

/*
 * Build B screen + PC unit: laser-cut shell (panels U1-U7) and hardwood cleats (W2).
 *
 * World = unit frame (see build-b-spec.md): X right (0 = left outer face), Y backwards (0 = front outer face),
 * Z up (0 = underside of the bottom panel). Every part is modelled in its installed position.
 *
 * Joints:
 *  - Sides U1/U2 to U3, U4, U5, U6: 90 deg finger joints. The full-width panel owns both end fingers, so it is
 *    exactly `width` long including its tabs. The side profiles are the outer profile minus the other panels.
 *  - U3-U6 (bottom front edge): 90 deg finger joint, U6 owns the end fingers (and the corner cubes). Its count is
 *    the odd one nearest the target length that puts a U3 finger under the PinSim cable opening.
 *  - U4-U5 (top front edge, 110 deg inside): glued mitre on the bisector plane (55 deg to each face, table saw
 *    blade tilt 35 deg for the default 20 deg screen tilt). Both boards are laser-cut flat to the mitre's long
 *    point (their outer faces end at the profile corner D), then bevelled by hand. Printed P9 glue blocks sit in
 *    the inside corner. The side fingers next to D belong to U4 and U5, so no side finger reaches the bevel.
 *  - U3-U4 (lower screen edge, 160 deg inside): butt joint, no fingers. U4 keeps its full 0..screenLength and
 *    its square lower end; U3 stops t * sin(tilt) (~2 mm) lower so that end rests on it. This leaves a ~2 mm
 *    wedge groove on the front face, hidden behind the PinSim's back panel. Printed P8 blocks fill the inside
 *    corner, epoxied to U3 and U4, so U4's lower edge cannot flex or open a gap between the side fingers: one in
 *    the middle, and one at each high PinSim joint bolt whose U3 leg runs down past the bolt, so the bolt (washer
 *    on the block) clamps it to U3 and the block spreads the joint load.
 *  - U7 (back): inset, no fingers, countersunk wood screws into the 12 x 12 cleats; a fabric pull tab wraps
 *    around its bottom edge through a notch (gap in the bottom cleat behind it).
 */

const X_DIR = vector(1, 0, 0);
const Y_DIR = vector(0, 1, 0);
const Z_DIR = vector(0, 0, 1);
/** mm: how far cutters reach past the surfaces they cut, so no face is coincident. */
const CUT_MARGIN = 1;

// Bolt holes for the printed holders (centres in mm, owned by the holders' designs; see build-b-spec.md).
/**
 * U6 (X, Y), plain holes for M3 button heads from below: P5 PC cradle, P6 cable anchor (2, holders anchorBoltXs) (P7a: see
 * `u6BoltHoles`).
 */
const U6_BOLT_HOLES = [[121.5, 10.5], [200.5, 10.5], [121.5, 124.5], [200.5, 124.5], [254.5, 31], [263.5, 31]];
/**
 * U1 and U2 (Y, Z), countersunk on the outer face: P10 handhold cup bolts. Same points as the P10 inserts in holders.fs
 * (Y = slotY -+ cupBoltSpacing / 2; Z = 6 below / above the cup wall: slot -+ (slotH / 2 + cupMargin + cupWall), plus
 * hookRise above), for the handhold slot 90 x 36 at (80, 62).
 */
const SIDE_CSK_HOLES = [[37, 34], [123, 34], [37, 101], [123, 101]];
/** mm: minimum U1 / U2 wood between the handhold slot and the panel's front / bottom joints and back edge. */
const HANDHOLD_MIN_EDGE_MM = 25;
/** mm: minimum U1 / U2 wood between the handhold slot and a P10 bolt countersink (outer face). */
const HANDHOLD_MIN_CSK_MM = 8;
/** mm: minimum edge distance from a U6 buck converter slot to other U6 holes, walls and cleats (M3 nut room). */
const U6_SLOT_CLEARANCE = 4;
/** mm: fillet / rounding radius for the edges of printed parts that are vertical in print. */
const PRINT_EDGE_RADIUS_MM = 1;
/** mm: depth of the 45 deg lead-in chamfer where a screw enters a printed part. */
const SCREW_LEAD_IN_MM = 0.5;
/** mm: chamfer on printed glue blocks' corner that sits in a wood joint's inside corner. */
const GLUE_CORNER_CHAMFER_MM = 1;
/** Indices in `seamBlockSection`'s points of the corners off the wood (A', K, B'). */
const SEAM_FREE_CORNERS = [4, 5, 6];
/** mm: how far the mitre cutters reach past the corner, along and across the mitre line. */
const MITRE_CUTTER_SIZE = 30;
/** mm: minimum U3 wood left below the PinSim cable opening (down to U6's top face, or to Z 0 over a U3 finger). */
const U3_MIN_WEB_MM = 2;
/** mm: minimum width of the U3 finger (U3/U6 joint) left beside the cable opening on each side. */
const U3_FINGER_MARGIN_MM = 3;

// ------------------------------------------------------------------------------------------------ frames

/**
 * A board-local frame: local (a, b) along `x` / `y` from `origin` (mm), depth along `n` = x cross y.
 * Sketches on it use the same (a, b) as sketch coordinates.
 */
function makeFrame(origin is Vector, xDir is Vector, yDir is Vector) returns map
{
    return { "origin" : origin, "x" : xDir, "y" : yDir, "n" : cross(xDir, yDir) };
}

/** World point (with units) at local (a, b) and depth n (mm). */
function framePoint(frame is map, a is number, b is number, n is number) returns Vector
{
    return (frame.origin + frame.x * a + frame.y * b + frame.n * n) * millimeter;
}

function v2(a is number, b is number) returns Vector
{
    return vector(a, b) * millimeter;
}

// ------------------------------------------------------------------------------------------------ shapes (mm)

function rectShape(a0 is number, b0 is number, a1 is number, b1 is number) returns map
{
    return { "kind" : "rect", "a0" : a0, "b0" : b0, "a1" : a1, "b1" : b1 };
}

function centredRect(ca is number, cb is number, wa is number, wb is number) returns map
{
    return rectShape(ca - wa / 2, cb - wb / 2, ca + wa / 2, cb + wb / 2);
}

function circleShape(ca is number, cb is number, diameter is number) returns map
{
    return { "kind" : "circle", "a" : ca, "b" : cb, "r" : diameter / 2 };
}

/** Closed polygon; `points` is an array of [a, b]. */
function polyShape(points is array) returns map
{
    return { "kind" : "poly", "points" : points };
}

/**
 * Opening a0..a1 (along a) x height h centred on cb: its -a end is a half circle of radius h / 2, its +a end has
 * corners rounded to `cornerR` (P3 front I/O plate: the half circle is centred on the volume knob).
 */
function knobEndShape(a0 is number, a1 is number, cb is number, h is number, cornerR is number) returns map
{
    if (cornerR <= 0 || cornerR > h / 2 || a1 - a0 < h / 2 + cornerR)
        throw regenError("Knob-end opening: corner radius or length out of range");
    return { "kind" : "knobEnd", "a0" : a0, "a1" : a1, "cb" : cb, "h" : h, "r" : cornerR };
}

function drawKnobEnd(sketch is Sketch, name is string, s is map)
{
    const hh = s.h / 2;
    const ak = s.a0 + hh; // half circle centre
    const ar = s.a1 - s.r; // corner arc centres
    const k = 1 - sqrt(0.5);
    skLineSegment(sketch, name ~ "top", { "start" : v2(ak, s.cb + hh), "end" : v2(ar, s.cb + hh) });
    skArc(sketch, name ~ "c1", { "start" : v2(ar, s.cb + hh), "mid" : v2(s.a1 - s.r * k, s.cb + hh - s.r * k),
                "end" : v2(s.a1, s.cb + hh - s.r) });
    skLineSegment(sketch, name ~ "right", { "start" : v2(s.a1, s.cb + hh - s.r), "end" : v2(s.a1, s.cb - hh + s.r) });
    skArc(sketch, name ~ "c2", { "start" : v2(s.a1, s.cb - hh + s.r), "mid" : v2(s.a1 - s.r * k, s.cb - hh + s.r * k),
                "end" : v2(ar, s.cb - hh) });
    skLineSegment(sketch, name ~ "bottom", { "start" : v2(ar, s.cb - hh), "end" : v2(ak, s.cb - hh) });
    skArc(sketch, name ~ "end", { "start" : v2(ak, s.cb - hh), "mid" : v2(s.a0, s.cb), "end" : v2(ak, s.cb + hh) });
}

/**
 * Polygon `points` with the vertices at `indices` rounded to radius r (arc approximated by `steps` segments); the
 * other vertices stay sharp. For printed parts whose section becomes vertical edges in print.
 */
function roundVertices(points is array, indices is array, r is number, steps is number) returns array
{
    var out = [];
    const n = size(points);
    for (var i = 0; i < n; i += 1)
    {
        if (!isIn(i, indices))
        {
            out = append(out, points[i]);
            continue;
        }
        const p = vector(points[i][0], points[i][1]);
        const a = normalize(vector(points[(i + n - 1) % n][0], points[(i + n - 1) % n][1]) - p);
        const b = normalize(vector(points[(i + 1) % n][0], points[(i + 1) % n][1]) - p);
        const half = acos(dot(a, b)) / 2; // half the interior angle
        const back = r / tan(half); // tangent points' distance from the vertex
        const centre = p + normalize(a + b) * (r / sin(half));
        const t0 = p + a * back - centre;
        const t1 = p + b * back - centre;
        const a0 = atan2(t0[1], t0[0]);
        var sweep = atan2(t1[1], t1[0]) - a0;
        while (sweep > 180 * degree)
            sweep -= 360 * degree;
        while (sweep < -180 * degree)
            sweep += 360 * degree;
        for (var j = 0; j <= steps; j += 1)
        {
            const ang = a0 + sweep * j / steps;
            out = append(out, [centre[0] + r * cos(ang), centre[1] + r * sin(ang)]);
        }
    }
    return out;
}

/** Rounded slot of overall size wa x wb centred at (ca, cb); the long axis is the larger size. */
function stadiumShape(ca is number, cb is number, wa is number, wb is number) returns map
{
    return { "kind" : "stadium", "ca" : ca, "cb" : cb, "wa" : wa, "wb" : wb };
}

function drawStadium(sketch is Sketch, name is string, s is map)
{
    if (abs(s.wa - s.wb) < 1e-6)
    {
        skCircle(sketch, name, { "center" : v2(s.ca, s.cb), "radius" : s.wa / 2 * millimeter });
        return;
    }
    // Draw in a frame where the long axis is along +p; (p, q) -> (a, b).
    const alongB = s.wb > s.wa;
    const r = (alongB ? s.wa : s.wb) / 2;
    const h = (alongB ? s.wb : s.wa) / 2 - r;
    const pt = function(p is number, q is number)
        {
            return alongB ? v2(s.ca + q, s.cb + p) : v2(s.ca + p, s.cb + q);
        };
    skLineSegment(sketch, name ~ "l1", { "start" : pt(-h, r), "end" : pt(h, r) });
    skArc(sketch, name ~ "a1", { "start" : pt(h, r), "mid" : pt(h + r, 0), "end" : pt(h, -r) });
    skLineSegment(sketch, name ~ "l2", { "start" : pt(h, -r), "end" : pt(-h, -r) });
    skArc(sketch, name ~ "a2", { "start" : pt(-h, -r), "mid" : pt(-h - r, 0), "end" : pt(-h, r) });
}

function drawShape(sketch is Sketch, name is string, s is map)
{
    if (s.kind == "rect")
    {
        skRectangle(sketch, name, { "firstCorner" : v2(s.a0, s.b0), "secondCorner" : v2(s.a1, s.b1) });
        return;
    }
    if (s.kind == "circle")
    {
        skCircle(sketch, name, { "center" : v2(s.a, s.b), "radius" : s.r * millimeter });
        return;
    }
    if (s.kind == "poly")
    {
        var pts = [];
        for (var p in s.points)
            pts = append(pts, v2(p[0], p[1]));
        skPolyline(sketch, name, { "points" : append(pts, pts[0]) });
        return;
    }
    if (s.kind == "stadium")
    {
        drawStadium(sketch, name, s);
        return;
    }
    if (s.kind == "knobEnd")
    {
        drawKnobEnd(sketch, name, s);
        return;
    }
    throw regenError("Unknown shape kind " ~ s.kind);
}

/** Extrudes the union of `shapes` (frame-local, mm) from depth n0 to n1 along the frame normal. */
function prism(context is Context, id is Id, frame is map, shapes is array, n0 is number, n1 is number) returns Query
{
    if (size(shapes) == 0)
        return qNothing();
    const sketchPlane = plane(framePoint(frame, 0, 0, n0), frame.n, frame.x);
    var sketch = newSketchOnPlane(context, id + "sketch", { "sketchPlane" : sketchPlane });
    for (var i = 0; i < size(shapes); i += 1)
        drawShape(sketch, "s" ~ i, shapes[i]);
    skSolve(sketch);
    opExtrude(context, id + "extrude", {
                "entities" : qSketchRegion(id + "sketch"),
                "direction" : frame.n,
                "endBound" : BoundingType.BLIND,
                "endDepth" : (n1 - n0) * millimeter
            });
    opDeleteBodies(context, id + "deleteSketch", { "entities" : qCreatedBy(id + "sketch", EntityType.BODY) });
    return qCreatedBy(id + "extrude", EntityType.BODY);
}

/** Cuts `shapes` through `target`, whose material lies between depths n0 and n1 of `frame`. */
function cutThrough(context is Context, id is Id, target is Query, frame is map, shapes is array, n0 is number, n1 is number)
{
    if (size(shapes) == 0)
        return;
    const tools = prism(context, id + "tool", frame, shapes, n0 - CUT_MARGIN, n1 + CUT_MARGIN);
    opBoolean(context, id + "subtract", { "targets" : target, "tools" : tools, "operationType" : BooleanOperationType.SUBTRACTION });
}

/**
 * Countersink cones at frame-local points (a, b) on the board face at depth nFace; `intoSign` (+1 / -1) gives
 * the direction into the board along the frame normal. Returns the cone bodies (cutters).
 */
function countersinks(context is Context, id is Id, frame is map, points is array, nFace is number, intoSign is number,
    countersink is map) returns Query
{
    const halfAngleTan = tan(countersink.angle / 2);
    const depth = (countersink.headDiameter - countersink.holeDiameter) / 2 / halfAngleTan;
    const into = frame.n * intoSign;
    for (var i = 0; i < size(points); i += 1)
    {
        const centre = framePoint(frame, points[i][0], points[i][1], nFace);
        fCone(context, id + ("cone" ~ i), {
                    "topCenter" : centre - into * CUT_MARGIN * millimeter,
                    "topRadius" : (countersink.headDiameter / 2 + CUT_MARGIN * halfAngleTan) * millimeter,
                    "bottomCenter" : centre + into * depth * millimeter,
                    "bottomRadius" : countersink.holeDiameter / 2 * millimeter
                });
    }
    return qCreatedBy(id, EntityType.BODY);
}

/** Cuts countersinks (see `countersinks`) into `target`. */
function cutCountersinks(context is Context, id is Id, target is Query, frame is map, points is array, nFace is number,
    intoSign is number, countersink is map)
{
    if (size(points) == 0)
        return;
    const tools = countersinks(context, id + "tool", frame, points, nFace, intoSign, countersink);
    opBoolean(context, id + "subtract", { "targets" : target, "tools" : tools, "operationType" : BooleanOperationType.SUBTRACTION });
}

function circles(points is array, diameter is number) returns array
{
    return mapArray(points, function(p)
        {
            return circleShape(p[0], p[1], diameter);
        });
}

// ------------------------------------------------------------------------------------------------ fingers

/** Splits [s0, s1] into the odd number (>= 3) of equal fingers closest to (s1 - s0) / target (see `equalFingers`). */
function fingerSegments(s0 is number, s1 is number, target is number) returns array
{
    return equalFingers(s0, s1, max(3, 2 * round(((s1 - s0) / target - 1) / 2) + 1));
}

/**
 * Odd finger count (>= 3) for [s0, s1], closest to (s1 - s0) / target, whose segment under [a0, a1] is a secondary
 * one (owned by the joint's other board) reaching at least `margin` past both ends. Throws if no count does.
 */
function fingerCountAround(s0 is number, s1 is number, target is number, a0 is number, a1 is number, margin is number) returns number
{
    const span = s1 - s0;
    const ideal = span / target;
    var best = undefined;
    for (var count = 3; span / count >= a1 - a0 + 2 * margin; count += 2)
    {
        const i = floor((a0 - margin - s0) * count / span);
        const isAround = i % 2 == 1 && s0 + span * (i + 1) / count >= a1 + margin - 1e-9;
        if (!isAround)
            continue;
        if (best == undefined || abs(count - ideal) < abs(best - ideal))
            best = count;
    }
    if (best == undefined)
        throw regenError("No odd finger count over " ~ roundToPrecision(span, 1) ~ " mm puts a secondary finger under "
                    ~ roundToPrecision(a0, 1) ~ ".." ~ roundToPrecision(a1, 1) ~ " with " ~ margin ~ " mm each side");
    return best;
}

/**
 * Splits [s0, s1] into `count` (odd) equal fingers. Each segment is { start, end, isPrimary }: primary segments
 * (both ends included) belong to the joint's primary board. The first start and last end are pushed out by
 * CUT_MARGIN, since segments are only used as cutters.
 */
function equalFingers(s0 is number, s1 is number, count is number) returns array
{
    var segments = [];
    for (var i = 0; i < count; i += 1)
    {
        segments = append(segments, {
                    "start" : i == 0 ? s0 - CUT_MARGIN : s0 + (s1 - s0) * i / count,
                    "end" : i == count - 1 ? s1 + CUT_MARGIN : s0 + (s1 - s0) * (i + 1) / count,
                    "isPrimary" : i % 2 == 0
                });
    }
    return segments;
}

/**
 * Z (mm) where U3 ends under the circle `opening` (front-view X, Z): 0 if only U3 fingers of the U3/U6 joint
 * `segments` lie under it, else U6's top face `t`.
 */
function u3BottomUnder(segments is array, opening is map, t is number) returns number
{
    for (var s in segmentsOwnedBy(segments, true))
        if (s.start < opening.a + opening.r && s.end > opening.a - opening.r)
            return t;
    return 0;
}

function segmentsOwnedBy(segments is array, isPrimary is boolean) returns array
{
    return filter(segments, function(s)
        {
            return s.isPrimary == isPrimary;
        });
}

/**
 * Notches for the side panels' fingers in a full-width board whose local `a` is X: one rect per side per
 * side-owned segment (local `b` range).
 */
function sideNotches(g is map, segments is array) returns array
{
    var shapes = [];
    for (var s in segmentsOwnedBy(segments, false))
    {
        shapes = append(shapes, rectShape(-CUT_MARGIN, s.start, g.t, s.end));
        shapes = append(shapes, rectShape(g.W - g.t, s.start, g.W + CUT_MARGIN, s.end));
    }
    return shapes;
}

// ------------------------------------------------------------------------------------------------ geometry

/** Derived dimensions (mm, plain numbers). */
function shellGeometry(definition is map) returns map
{
    const t = definition.thickness / millimeter;
    const Ls = definition.screenLength / millimeter;
    const hF = definition.frontHeight / millimeter;
    const tilt = definition.screenTilt;
    var g = {
        "t" : t,
        "W" : definition.width / millimeter,
        "depth" : definition.depth / millimeter,
        "hF" : hF,
        "Ls" : Ls,
        "sinT" : sin(tilt),
        "cosT" : cos(tilt),
        "tanT" : tan(tilt),
        "finger" : definition.fingerTarget / millimeter
    };
    g.H = hF + Ls * g.cosT; // top outer surface
    g.dY = Ls * g.sinT; // Y of the top front outer edge D
    g.hU3 = hF - t * g.sinT; // U3 top: U4's square lower end rests on it
    // Inner corner of the U4-U5 mitre: U4's inner face meets U5's underside. The mitre runs from D to here.
    g.mitreInnerY = t * g.cosT + (g.H - t - g.hU3) * g.tanT;
    return g;
}

/**
 * P8 block profile in the side frame (Y, Z): fills the 160 deg inside corner of the U3-U4 butt joint, with a leg
 * of `legU3` down U3's back face and a leg up U4's back face, `seamBlockDepth` thick off each. Includes the small
 * corner behind U4's square lower end, above U3's top edge.
 */
function seamBlockSection(g is map, definition is map, legU3 is number) returns array
{
    const t = g.t;
    const legU4 = definition.seamBlockLegU4 / millimeter;
    const d = definition.seamBlockDepth / millimeter;
    const e = [t * g.cosT, g.hU3]; // U4's lower inner corner (n = t, v = 0)
    const b = [e[0] + legU4 * g.sinT, e[1] + legU4 * g.cosT];
    // Where the face offset d behind U4 meets the face offset d behind U3 (Y = t + d).
    const s = (t + d) * (1 - g.cosT) / g.sinT;
    const k = [t + d, e[1] - d * g.sinT + s * g.cosT];
    if (s >= legU4 || k[1] <= g.hU3 - legU3)
        throw regenError("P8 seam block legs are too short for its depth");
    // The joint's inside corner (U3's inner top edge to U4's lower inner corner) is chamfered for glue squeeze-out.
    const gc = GLUE_CORNER_CHAMFER_MM;
    return [[t, g.hU3 - legU3], [t, g.hU3 - gc], [e[0] + gc * g.sinT, e[1] + gc * g.cosT], b,
            [b[0] + d * g.cosT, b[1] - d * g.sinT], k, [t + d, g.hU3 - legU3]];
}

/**
 * Flat-topped teardrop (a, b) outline for a horizontal hole in a frame-local plane: circle of `diameter` plus 45 deg
 * slopes towards `tipSign` along a (the print's up direction), cut flat at the circle's top (a short bridge,
 * 0.83 r wide).
 */
function teardropShape(ca is number, cb is number, diameter is number, tipSign is number) returns map
{
    const r = diameter / 2;
    const flatHalf = r * (sqrt(2) - 1);
    var points = [[ca + tipSign * r, cb - flatHalf], [ca + tipSign * r, cb + flatHalf]];
    const steps = 24;
    for (var i = 0; i <= steps; i += 1)
    {
        const angle = (45 + 270 * i / steps) * degree;
        points = append(points, [ca + tipSign * r * cos(angle), cb + r * sin(angle)]);
    }
    return polyShape(points);
}

// ------------------------------------------------------------------------------------------------ build

function buildShell(context is Context, id is Id, definition is map, stage is box)
{
    stage[] = "geometry";
    const g = shellGeometry(definition);
    const t = g.t;
    const W = g.W;
    const depth = g.depth;
    const H = g.H;
    const m = CUT_MARGIN;

    const sideFrame = makeFrame(vector(0, 0, 0), Y_DIR, Z_DIR); // (Y, Z), depth +X
    const frontFrame = makeFrame(vector(0, 0, 0), X_DIR, Z_DIR); // (X, Z), depth -Y
    const floorFrame = makeFrame(vector(0, 0, 0), X_DIR, Y_DIR); // (X, Y), depth +Z
    // (u, v) as in the spec; frame depth is outwards, so the spec's n (inwards) is minus the frame depth.
    const screenFrame = makeFrame(vector(0, 0, g.hF), X_DIR, vector(0, g.sinT, g.cosT));

    const sideZ = fingerSegments(0, g.hU3, g.finger); // U1/U2 - U3, primary U3
    const sideV = fingerSegments(0, g.Ls, g.finger); // U1/U2 - U4, primary U4
    const sideTopY = fingerSegments(g.dY, depth, g.finger); // U1/U2 - U5, primary U5
    const sideBottomY = fingerSegments(0, depth, g.finger); // U1/U2 - U6, primary U6
    const cableOpening = circleShape(definition.usbX / millimeter, definition.usbZ / millimeter, definition.usbDiameter / millimeter);
    // U3 - U6, primary U6 (both end fingers); a U3 finger under the cable opening, so U3 runs down to Z 0 there.
    const frontBottomX = equalFingers(0, W, fingerCountAround(0, W, g.finger, cableOpening.a - cableOpening.r,
                cableOpening.a + cableOpening.r, U3_FINGER_MARGIN_MM));
    const mitre = mitreCutters(g);

    // ---------------------------------------------------------------- full-width boards
    stage[] = "U3 front";
    const u3 = prism(context, id + "u3", frontFrame, [rectShape(0, 0, W, g.hU3)], -t, 0);
    var u3Cuts = sideNotches(g, sideZ);
    for (var s in segmentsOwnedBy(frontBottomX, true))
        u3Cuts = append(u3Cuts, rectShape(s.start, -m, s.end, t));
    const u3Web = cableOpening.b - cableOpening.r - u3BottomUnder(frontBottomX, cableOpening, t);
    if (u3Web < U3_MIN_WEB_MM - 1e-9)
        throw regenError("U3 cable opening leaves " ~ roundToPrecision(u3Web, 2) ~ " mm of U3 below it (min " ~ U3_MIN_WEB_MM ~ ")");
    u3Cuts = append(u3Cuts, cableOpening);
    // U3's joint holes take the T-nut barrel tips (see the docking feature), so they are larger than the screw
    // clearance used in the P8 bolt blocks behind U3.
    if (definition.jointBoltU3Hole < definition.jointBoltClearance)
        reportFeatureWarning(context, id, "U3 joint holes are smaller than the joint bolt clearance");
    u3Cuts = concatenateArrays([u3Cuts, circles(jointBoltPositions(definition, W), definition.jointBoltU3Hole / millimeter)]);
    cutThrough(context, id + "u3cut", u3, frontFrame, u3Cuts, -t, 0);

    stage[] = "U4 screen face";
    const u4 = prism(context, id + "u4", screenFrame, [rectShape(0, 0, W, g.Ls)], -t, 0);
    var u4Cuts = sideNotches(g, sideV);
    u4Cuts = append(u4Cuts, centredRect(definition.windowU / millimeter, definition.windowV / millimeter,
                definition.windowWidth / millimeter, definition.windowHeight / millimeter));
    // Speaker cutouts: P4L / P4R (speakers feature) carry the grilles; their ridges fit these stadiums.
    const grilleU = definition.grilleU / millimeter;
    for (var u in [grilleU, W - grilleU])
        u4Cuts = append(u4Cuts, stadiumShape(u, definition.grilleV / millimeter, definition.grilleWidth / millimeter,
                    definition.grilleHeight / millimeter));
    const ioU = definition.frontIoU / millimeter;
    const ioW = definition.frontIoWidth / millimeter;
    u4Cuts = append(u4Cuts, knobEndShape(ioU - ioW / 2, ioU + ioW / 2, definition.frontIoV / millimeter,
                definition.frontIoHeight / millimeter, definition.frontIoCornerRadius / millimeter));
    cutThrough(context, id + "u4cut", u4, screenFrame, u4Cuts, -t, 0);
    cutThrough(context, id + "u4mitre", u4, sideFrame, [mitre.u4], 0, W);

    stage[] = "U5 top";
    const u5 = prism(context, id + "u5", floorFrame, [rectShape(0, g.dY, W, depth)], H - t, H);
    cutThrough(context, id + "u5cut", u5, floorFrame, sideNotches(g, sideTopY), H - t, H);
    cutThrough(context, id + "u5mitre", u5, sideFrame, [mitre.u5], 0, W);

    stage[] = "U6 bottom";
    const u6 = prism(context, id + "u6", floorFrame, [rectShape(0, 0, W, depth)], 0, t);
    var u6Cuts = sideNotches(g, sideBottomY);
    for (var s in segmentsOwnedBy(frontBottomX, false))
        u6Cuts = append(u6Cuts, rectShape(s.start, -m, s.end, t));
    // Plain holes: M3 button heads from below (the unit stands on 5 mm feet, so the heads clear the floor).
    const boltHole = definition.boltDiameter / millimeter;
    const boltHead = definition.u6HeadDiameter / millimeter;
    const u6Holes = u6BoltHoles(definition);
    u6Cuts = concatenateArrays([u6Cuts, circles(u6Holes, boltHole)]);
    const u6Blocked = u6KeepOuts(definition, g, boltHead);
    const feet = footPositions(definition, W);
    const footDiameter = definition.footBoxDiameter / millimeter;
    const buckSlots = buckConverterSlots(definition);
    checkFootBolts(definition, g, feet, boltHead, buckSlots);
    checkClearance("U6 buck converter slot", buckSlots, concatenateArrays([u6Blocked, circles(feet, footDiameter)]), U6_SLOT_CLEARANCE);
    u6Cuts = concatenateArrays([u6Cuts, buckSlots, circles(feet, boltHole)]);
    cutThrough(context, id + "u6cut", u6, floorFrame, u6Cuts, 0, t);

    // ---------------------------------------------------------------- sides
    stage[] = "sides";
    const sideProfile = polyShape([[0, 0], [depth, 0], [depth, H], [g.dY, H], [0, g.hF]]);
    // Sliver between U3's top and U4's lower end; the part of this polygon above that end lies inside U4's
    // first finger, which the sides never own.
    const zInnerAtT = g.hU3 + (t - t * g.cosT) / g.tanT;
    const seamWedge = polyShape([[-m, g.hU3], [t, g.hU3], [t, zInnerAtT], [0, g.hF], [-m, g.hF]]);
    const handhold = stadiumShape(definition.handholdY / millimeter, definition.handholdZ / millimeter,
            definition.handholdLength / millimeter, definition.handholdHeight / millimeter);
    const boards = qUnion([u3, u4, u5, u6]);
    const boltCountersink = {
            "holeDiameter" : boltHole,
            "headDiameter" : definition.boltCskDiameter / millimeter,
            "angle" : definition.cskAngle
        };
    checkClearance("U1/U2 handhold slot", [handhold], sidePanelEdgeStrips(g), HANDHOLD_MIN_EDGE_MM);
    checkClearance("U1/U2 handhold slot (to a P10 bolt countersink)", [handhold],
        circles(SIDE_CSK_HOLES, boltCountersink.headDiameter), HANDHOLD_MIN_CSK_MM);
    const sideX0 = [0, W - t];
    const sideOuterFace = [0, W]; // frame depth (X) of each side's outer face
    const sideInto = [1, -1];
    var sides = [];
    for (var i = 0; i < 2; i += 1)
    {
        const sideId = id + ("side" ~ i);
        const side = prism(context, sideId + "base", sideFrame, [sideProfile], sideX0[i], sideX0[i] + t);
        opBoolean(context, sideId + "joints", {
                    "targets" : side,
                    "tools" : boards,
                    "operationType" : BooleanOperationType.SUBTRACTION,
                    "keepTools" : true
                });
        cutThrough(context, sideId + "cut", side, sideFrame,
            concatenateArrays([[seamWedge, handhold], circles(SIDE_CSK_HOLES, boltCountersink.holeDiameter)]),
            sideX0[i], sideX0[i] + t);
        cutCountersinks(context, sideId + "csk", side, sideFrame, SIDE_CSK_HOLES, sideOuterFace[i], sideInto[i], boltCountersink);
        sides = append(sides, side);
    }

    // ---------------------------------------------------------------- back
    stage[] = "U7 back";
    const backGap = definition.backGap / millimeter;
    const cleat = definition.cleatSize / millimeter;
    const yBack = depth - t; // inner face of U7, back face of the cleats
    const u7 = prism(context, id + "u7", frontFrame, [rectShape(t + backGap, t + backGap, W - t - backGap, H - t - backGap)],
            -depth, -yBack);
    const screwHoles = backScrewPositions(definition, g, cleat);
    const u7Holes = circles(screwHoles, definition.screwClearance / millimeter);
    // Optional pull tab (pullTabWidth 0 = none): notch in U7's bottom edge; the ribbon is glued to the inside face
    // above it.
    const tabX = definition.pullTabX / millimeter;
    const tabHalfW = definition.pullTabWidth / millimeter / 2;
    const u7Bottom = t + backGap;
    const tabNotches = tabHalfW > 0
        ? [rectShape(tabX - tabHalfW, u7Bottom - CUT_MARGIN, tabX + tabHalfW, u7Bottom + definition.pullTabNotch / millimeter)]
        : [];
    // Power inlet: plain hole around the nose of P7a (USB-C inlet insert, IO plates tab), which is bolted to U6.
    const inletCutout = inletHole(definition);
    checkClearance("U7 power inlet hole", [rectPoly(inletCutout)], u7EdgeStrips(g, backGap),
        definition.inletEdgeClearance / millimeter);
    const ventZones = [
            rectShape(definition.intakeX0 / millimeter, definition.intakeZ0 / millimeter,
                definition.intakeX1 / millimeter, definition.intakeZ1 / millimeter),
            rectShape(definition.exhaustX0 / millimeter, definition.exhaustZ0 / millimeter,
                definition.exhaustX1 / millimeter, definition.exhaustZ1 / millimeter)
        ];
    const vents = concatenateArrays(mapArray(ventZones, function(zone)
            {
                return ventShapes(definition, zone);
            }));
    checkClearance("U7 vent", vents, concatenateArrays([u7Holes, [inletCutout], tabNotches]), definition.ventHoleClearance / millimeter);
    const u7Cuts = concatenateArrays([u7Holes, vents, [inletCutout], tabNotches]);
    cutThrough(context, id + "u7cut", u7, frontFrame, u7Cuts, -depth, -yBack);
    // Countersunk on the outer face (Y = depth, frame depth -depth), into -Y (frame depth increasing).
    const backCountersink = {
            "holeDiameter" : definition.screwClearance / millimeter,
            "headDiameter" : definition.screwCskDiameter / millimeter,
            "angle" : definition.cskAngle
        };
    cutCountersinks(context, id + "u7csk", u7, frontFrame, screwHoles, -depth, 1, backCountersink);

    // ---------------------------------------------------------------- cleats
    stage[] = "back cleats";
    const nCleatBack = -yBack; // frame depth of the cleats' back face (Y = yBack)
    const nCleatFront = -(yBack - cleat);
    const bottomPieces = bottomCleatPieces(definition, g, screwHoles, cleat);
    var cleatShapes = [
            rectShape(bottomPieces[0][0], t, bottomPieces[0][1], t + cleat),
            rectShape(t, H - t - cleat, W - t, H - t),
            rectShape(t, t + cleat, t + cleat, H - t - cleat),
            rectShape(W - t - cleat, t + cleat, W - t, H - t - cleat)
        ];
    for (var i = 1; i < size(bottomPieces); i += 1)
        cleatShapes = append(cleatShapes, rectShape(bottomPieces[i][0], t, bottomPieces[i][1], t + cleat));
    var backCleats = [];
    for (var i = 0; i < size(cleatShapes); i += 1)
        backCleats = append(backCleats, prism(context, id + ("cleatBack" ~ i), frontFrame, [cleatShapes[i]], nCleatBack, nCleatFront));
    var pilots = [];
    for (var p in screwHoles)
        pilots = append(pilots, circleShape(p[0], p[1], definition.screwPilotDiameter / millimeter));
    const pilotDepth = definition.screwPilotDepth / millimeter;
    // Blind holes from the cleats' back face; cutThrough adds the margin behind it.
    cutThrough(context, id + "cleatBackPilots", qUnion(backCleats), frontFrame, pilots, nCleatBack, nCleatBack + pilotDepth - CUT_MARGIN);

    stage[] = "mitre blocks";
    const blockLeg = definition.mitreBlockLeg / millimeter;
    const blockLength = definition.mitreBlockLength / millimeter;
    const corner = [g.mitreInnerY, H - t];
    // The corner that sits in the joint's inside corner is chamfered: room for glue squeeze-out and an imperfect
    // wood corner, so both legs seat flat.
    const gc = GLUE_CORNER_CHAMFER_MM;
    const blockSection = polyShape([[corner[0] + gc, corner[1]], [corner[0] + blockLeg, corner[1]],
                [corner[0] - blockLeg * g.sinT, corner[1] - blockLeg * g.cosT], [corner[0] - gc * g.sinT, corner[1] - gc * g.cosT]]);
    var blockCentres = [];
    for (var x in [definition.mitreBlockX1 / millimeter, definition.mitreBlockX2 / millimeter])
        blockCentres = concatenateArrays([blockCentres, [x, W - x]]);
    var mitreBlocks = [];
    for (var i = 0; i < size(blockCentres); i += 1)
        mitreBlocks = append(mitreBlocks, prism(context, id + ("mitreBlock" ~ i), sideFrame, [blockSection],
                    blockCentres[i] - blockLength / 2, blockCentres[i] + blockLength / 2));
    // Printed lying on the free (hypotenuse) face: round the end edges rising from the bed, so no perimeter has a
    // sharp corner (the edges on the bed stay square).
    const hypotenuse = vector(blockSection.points[2][0] - blockSection.points[1][0], blockSection.points[2][1] - blockSection.points[1][1]);
    const bedNormal = vector(0, -hypotenuse[1], hypotenuse[0]); // in (X, Y, Z): the side frame is (Y, Z)
    for (var i = 0; i < size(mitreBlocks); i += 1)
    {
        const faces = qOwnedByBody(mitreBlocks[i], EntityType.FACE);
        const ends = qParallelPlanes(faces, X_DIR, true);
        const bed = qParallelPlanes(faces, normalize(bedNormal), true);
        const edges = qSubtraction(qAdjacent(ends, AdjacencyType.EDGE, EntityType.EDGE),
            qAdjacent(bed, AdjacencyType.EDGE, EntityType.EDGE));
        opFillet(context, id + ("mitreBlockRound" ~ i), { "entities" : edges, "radius" : PRINT_EDGE_RADIUS_MM * millimeter });
    }

    stage[] = "seam blocks";
    const seamLength = definition.seamBlockLength / millimeter;
    const seamDepth = definition.seamBlockDepth / millimeter;
    // Printed standing on an X end: the section's free corners (A', K, B') become vertical edges: rounded.
    const centreBlock = prism(context, id + "seamBlockCentre", sideFrame,
        [polyShape(roundVertices(seamBlockSection(g, definition, definition.seamBlockLegU3 / millimeter),
                    SEAM_FREE_CORNERS, PRINT_EDGE_RADIUS_MM, 6))], W / 2 - seamLength / 2, W / 2 + seamLength / 2);
    // Bolt blocks: on the high joint bolts, their U3 leg reaching boltBlockMargin below the bolt's washer.
    const highX = definition.jointBoltHighX / millimeter;
    const highZ = definition.jointBoltHighZ / millimeter;
    const boltBlockBottom = highZ - definition.boltBlockWasherDiameter / millimeter / 2 - definition.boltBlockMargin / millimeter;
    const boltSection = polyShape(roundVertices(seamBlockSection(g, definition, g.hU3 - boltBlockBottom),
            SEAM_FREE_CORNERS, PRINT_EDGE_RADIUS_MM, 6));
    const leftLegX0 = definition.boltBlockLeftLegX0 / millimeter;
    if (leftLegX0 > highX + seamLength / 2 - seamDepth)
        throw regenError("Left P8 bolt block: its U4 leg notch (X < " ~ leftLegX0 ~ ") leaves almost no seam leg");
    var boltBlocks = [];
    const boltCentres = [highX, W - highX];
    for (var i = 0; i < 2; i += 1)
    {
        const blockId = id + ("boltBlock" ~ i);
        const block = prism(context, blockId, sideFrame, [boltSection], boltCentres[i] - seamLength / 2,
            boltCentres[i] + seamLength / 2);
        // Printed standing on its +X end (the left block's full profile; its U4 leg notch is then at the top), so
        // print up is -X: the teardrop points to -X.
        cutThrough(context, blockId + "hole", block, frontFrame,
            [teardropShape(boltCentres[i], highZ, definition.jointBoltClearance / millimeter, -1)], -t - seamDepth, -t);
        // Lead-in for the screw, which enters from the block's back face (Y = t + depth).
        const clearance = definition.jointBoltClearance / millimeter;
        cutCountersinks(context, blockId + "leadIn", block, frontFrame, [[boltCentres[i], highZ]], -t - seamDepth, 1,
            { "angle" : 90 * degree, "headDiameter" : clearance + 2 * SCREW_LEAD_IN_MM, "holeDiameter" : clearance });
        boltBlocks = append(boltBlocks, block);
    }
    // Left block: no U4 leg over P3's flange (the U3 leg stays).
    cutThrough(context, id + "boltBlockNotch", boltBlocks[0], frontFrame,
        [rectShape(highX - seamLength / 2 - CUT_MARGIN, g.hU3, leftLegX0, g.H)], -depth, -t);

    // ---------------------------------------------------------------- kerf, names, colours
    stage[] = "kerf";
    const kerf = definition.kerf / millimeter;
    if (kerf > 0)
    {
        const panels = [
                { "body" : sides[0], "normal" : X_DIR }, { "body" : sides[1], "normal" : X_DIR },
                { "body" : u3, "normal" : Y_DIR }, { "body" : u4, "normal" : screenFrame.n },
                { "body" : u5, "normal" : Z_DIR }, { "body" : u6, "normal" : Z_DIR }, { "body" : u7, "normal" : Y_DIR }
            ];
        for (var i = 0; i < size(panels); i += 1)
        {
            const faces = qOwnedByBody(panels[i].body, EntityType.FACE);
            opOffsetFace(context, id + ("kerf" ~ i), {
                        "moveFaces" : qSubtraction(faces, qParallelPlanes(faces, panels[i].normal, true)),
                        "offsetDistance" : kerf / 2 * millimeter
                    });
        }
    }

    stage[] = "names";
    const mdf = color(0.78, 0.62, 0.42);
    const mdfBack = color(0.55, 0.42, 0.28);
    const hardwood = color(0.85, 0.75, 0.55);
    nameBody(context, sides[0], "U1 Side L", mdf);
    nameBody(context, sides[1], "U2 Side R", mdf);
    nameBody(context, u3, "U3 Front", mdf);
    // Table saw blade tilt for the mitre: each face is cut at (90 + tilt) / 2 from the face.
    const bevel = "bevel " ~ roundToPrecision(45 - definition.screenTilt / degree / 2, 1) ~ " deg after cutting";
    nameBody(context, u4, "U4 Screen face (top edge: " ~ bevel ~ ")", mdf);
    nameBody(context, u5, "U5 Top (front edge: " ~ bevel ~ ")", mdf);
    nameBody(context, u6, "U6 Bottom", mdf);
    nameBody(context, u7, "U7 Back", mdfBack);
    var backCleatNames = ["W2 Cleat back top", "W2 Cleat back L", "W2 Cleat back R"];
    for (var i = 0; i < size(bottomPieces); i += 1)
    {
        const label = "W2 Cleat back bottom " ~ (i + 1) ~ " (" ~ roundToPrecision(bottomPieces[i][1] - bottomPieces[i][0], 1) ~ " long)";
        backCleatNames = i == 0 ? concatenateArrays([[label], backCleatNames]) : append(backCleatNames, label);
    }
    for (var i = 0; i < size(backCleats); i += 1)
        nameBody(context, backCleats[i], backCleatNames[i], hardwood);
    const asa = color(0.25, 0.25, 0.28);
    for (var i = 0; i < size(mitreBlocks); i += 1)
        nameBody(context, mitreBlocks[i], "P9 Mitre block " ~ (i + 1), asa);
    nameBody(context, centreBlock, "P8 Seam block centre", asa);
    nameBody(context, boltBlocks[0], "P8 Bolt block L", asa);
    nameBody(context, boltBlocks[1], "P8 Bolt block R", asa);

    // Built last so the ids of the other bodies do not depend on it.
    stage[] = "REF feet";
    for (var i = 0; i < size(feet); i += 1)
    {
        fCone(context, id + "feet" + ("f" ~ i), {
                    "bottomCenter" : vector(feet[i][0], feet[i][1], -definition.footThickness / millimeter) * millimeter,
                    "bottomRadius" : definition.footFloorDiameter / 2,
                    "topCenter" : vector(feet[i][0], feet[i][1], 0) * millimeter,
                    "topRadius" : footDiameter / 2 * millimeter
                });
    }
    nameBody(context, qCreatedBy(id + "feet", EntityType.BODY), "REF foot", color(0.15, 0.15, 0.15));
}

/**
 * Side-frame (Y, Z) polygons that cut the U4-U5 mitre: `u4` removes what lies on U5's side of the line from the
 * outer corner D to the inner corner, `u5` what lies on U4's side.
 */
function mitreCutters(g is map) returns map
{
    const outer = vector(g.dY, g.H);
    const inner = vector(g.mitreInnerY, g.H - g.t);
    const along = normalize(inner - outer);
    const towardsU5 = vector(-along[1], along[0]); // back and up
    const a = outer - along * MITRE_CUTTER_SIZE;
    const b = inner + along * MITRE_CUTTER_SIZE;
    const side = function(offset is Vector)
        {
            return polyShape(mapArray([a, b, b + offset, a + offset], function(p)
                    {
                        return [p[0], p[1]];
                    }));
        };
    return {
            "u4" : side(towardsU5 * MITRE_CUTTER_SIZE),
            "u5" : side(-towardsU5 * MITRE_CUTTER_SIZE)
        };
}

function nameBody(context is Context, body is Query, name is string, appearance is Color)
{
    setProperty(context, { "entities" : body, "propertyType" : PropertyType.NAME, "value" : name });
    setProperty(context, { "entities" : body, "propertyType" : PropertyType.APPEARANCE, "value" : appearance });
}

/**
 * X ranges [x0, x1] of the bottom back cleat pieces, left to right: the cleat is cut around P7a and, if there is
 * a pull tab (pullTabWidth > 0), behind it. Throws if a gap overlaps another or if a U7 screw on that cleat comes closer than `screwEndDistance` to a
 * piece end (splitting).
 */
function bottomCleatPieces(definition is map, g is map, screwHoles is array, cleat is number) returns array
{
    const inletX = definition.inletX / millimeter;
    var gaps = [[inletX - definition.inletCleatGapLeft / millimeter, inletX + definition.inletCleatGapRight / millimeter]];
    if (definition.pullTabWidth > 0 * millimeter)
    {
        const tabX = definition.pullTabX / millimeter;
        const tabHalf = definition.pullTabCleatGap / millimeter / 2;
        gaps = append(gaps, [tabX - tabHalf, tabX + tabHalf]);
    }
    gaps = sort(gaps, function(a, b)
        {
            return a[0] - b[0];
        });
    var pieces = [];
    var x = g.t;
    for (var gap in gaps)
    {
        if (gap[0] < x + 1e-9)
            throw regenError("Bottom back cleat gaps overlap or reach the side panel at X " ~ gap[0]);
        pieces = append(pieces, [x, gap[0]]);
        x = gap[1];
    }
    pieces = append(pieces, [x, g.W - g.t]);
    const minEnd = definition.screwEndDistance / millimeter;
    for (var p in screwHoles)
    {
        if (abs(p[1] - (g.t + cleat / 2)) > 1e-6)
            continue; // not on the bottom cleat
        for (var piece in pieces)
        {
            if (p[0] < piece[0] || p[0] > piece[1])
                continue;
            if (min(p[0] - piece[0], piece[1] - p[0]) < minEnd - 1e-9)
                throw regenError("U7 screw at X " ~ roundToPrecision(p[0], 1) ~ " is under " ~ minEnd ~ " mm from a bottom cleat piece end");
        }
    }
    return pieces;
}

/**
 * Back-view (X, Z) centres of the U7 screws (= cleat screw pilots), on the cleat centrelines: `screwsLong`
 * evenly spaced on the top and bottom cleats, `screwsShort` on each side cleat (between the top and bottom ones).
 */
function backScrewPositions(definition is map, g is map, cleat is number) returns array
{
    const t = g.t;
    var points = [];
    const nLong = definition.screwsLong;
    for (var i = 0; i < nLong; i += 1)
    {
        const x = t + (g.W - 2 * t) * (i + 0.5) / nLong;
        points = append(points, [x, t + cleat / 2]);
        points = append(points, [x, g.H - t - cleat / 2]);
    }
    const nShort = definition.screwsShort;
    const z0 = t + cleat;
    const z1 = g.H - t - cleat;
    for (var i = 0; i < nShort; i += 1)
    {
        const z = z0 + (z1 - z0) * (i + 0.5) / nShort;
        points = append(points, [t + cleat / 2, z]);
        points = append(points, [g.W - t - cleat / 2, z]);
    }
    return points;
}

/** U6 (X, Y) M3 bolt holes: the fixed holder holes plus the 2 P7a USB-C inlet bolts (at inletX). */
function u6BoltHoles(definition is map) returns array
{
    const x = definition.inletX / millimeter;
    return concatenateArrays([U6_BOLT_HOLES, [[x, definition.inletBoltY1 / millimeter], [x, definition.inletBoltY2 / millimeter]]]);
}

/**
 * U6 (X, Y) centres of the 2 back-corner feet: screw-on rubber feet on M3 through-bolts (washer and nut inside),
 * `footBoltX` from each side outer face at `footBoltY`. Order: L, R. The PinSim's 2 front feet (on S1) carry the
 * front of the bolted pair; U6 has no front feet.
 */
function footPositions(definition is map, width is number) returns array
{
    const x = definition.footBoltX / millimeter;
    const y = definition.footBoltY / millimeter;
    return [[x, y], [width - x, y]];
}

/**
 * Throws if a foot bolt is too close to something. Underneath, the foot (face against U6) keeps `footClearance`
 * from the U6 bolt holes (at button head diameter `headDiameter`) and the buck converter slots. Inside, the washer (the nut on it is
 * smaller) keeps `footNutClearance` from the side / front panels (finger joints) and the back cleat, so it sits flat.
 */
function checkFootBolts(definition is map, g is map, feet is array, headDiameter is number, buckSlots is array)
{
    const footDiameter = definition.footBoxDiameter / millimeter;
    const footClearance = definition.footClearance / millimeter;
    checkClearance("U6 foot", footDiscs(feet, footDiameter), circles(u6BoltHoles(definition), headDiameter), footClearance);
    checkClearance("U6 buck converter slot (to a foot)", buckSlots, circles(feet, footDiameter), footClearance);
    checkClearance("U6 foot bolt washer", footDiscs(feet, definition.footWasherDiameter / millimeter), u6PanelStrips(definition, g),
        definition.footNutClearance / millimeter);
}

/** Feet as round stadium shapes (equal sides), for `checkClearance`. */
function footDiscs(points is array, diameter is number) returns array
{
    return mapArray(points, function(p)
        {
            return stadiumShape(p[0], p[1], diameter, diameter);
        });
}

/** Back-view (X, Z) rect of the U7 hole around P7a's nose: nose + clearance per side, centred on the receptacle axis. */
function inletHole(definition is map) returns map
{
    const clearance = 2 * definition.inletHoleClearance / millimeter;
    return centredRect(definition.inletX / millimeter, definition.inletZ / millimeter,
        definition.inletNoseWidth / millimeter + clearance, definition.inletNoseHeight / millimeter + clearance);
}

/** The corners of a rect shape, as a poly shape. */
function rectPoly(r is map) returns map
{
    return polyShape([[r.a0, r.b0], [r.a1, r.b0], [r.a1, r.b1], [r.a0, r.b1]]);
}

/**
 * Side-view (Y, Z) strips of U1 / U2 that a cut-out must keep away from, for edge-distance checks: the U3 joint
 * (Y <= t), the U6 joint (Z <= t) and the back edge (Y >= depth). The U4 / U5 joints are far above the handhold.
 */
function sidePanelEdgeStrips(g is map) returns array
{
    const far = 1000;
    return [rectShape(-far, -far, g.t, far), rectShape(-far, -far, g.depth + far, g.t), rectShape(g.depth, -far, g.depth + far, far)];
}

/** Back-view (X, Z) strips just outside U7's four edges, for edge-distance checks. */
function u7EdgeStrips(g is map, backGap is number) returns array
{
    const x0 = g.t + backGap;
    const x1 = g.W - g.t - backGap;
    const z0 = g.t + backGap;
    const z1 = g.H - g.t - backGap;
    const far = 100;
    return [rectShape(x0 - far, z0 - far, x0, z1 + far), rectShape(x1, z0 - far, x1 + far, z1 + far),
            rectShape(x0 - far, z0 - far, x1 + far, z0), rectShape(x0 - far, z1, x1 + far, z1 + far)];
}

/**
 * Throws if one of `shapes` (stadium or poly shapes) comes closer than `clearance` (edge to edge) to one of the
 * `openings` (circle or rect shapes). `label` names the shapes in the error.
 */
function checkClearance(label is string, shapes is array, openings is array, clearance is number)
{
    for (var shape in shapes)
    {
        for (var opening in openings)
        {
            const gap = shapeGap(shape, opening);
            if (gap >= clearance - 1e-9)
                continue;
            const at = shapeCentre(shape);
            throw regenError(label ~ " at (" ~ roundToPrecision(at[0], 1) ~ ", " ~ roundToPrecision(at[1], 1) ~ ") is "
                        ~ roundToPrecision(gap, 2) ~ " mm from a " ~ opening.kind ~ " opening (limit " ~ clearance ~ ")");
        }
    }
}

/** Edge-to-edge distance (0 if they overlap) from a stadium or poly shape to a circle or rect opening. */
function shapeGap(shape is map, opening is map) returns number
{
    if (shape.kind == "stadium")
        return stadiumGap(shape, opening);
    if (shape.kind == "poly")
        return polyGap(shape.points, opening);
    throw regenError("Unsupported shape kind " ~ shape.kind);
}

/** [a, b] of a stadium's centre or of a polygon's vertex centroid. */
function shapeCentre(shape is map) returns array
{
    if (shape.kind == "stadium")
        return [shape.ca, shape.cb];
    if (shape.kind == "poly")
        return vertexCentroid(shape.points);
    throw regenError("Unsupported shape kind " ~ shape.kind);
}

/** Edge-to-edge distance (0 if they overlap) from a stadium shape (either orientation) to a circle or rect opening. */
function stadiumGap(slot is map, opening is map) returns number
{
    const isAlongB = slot.wb >= slot.wa;
    const radius = min(slot.wa, slot.wb) / 2;
    const halfStraight = max(slot.wa, slot.wb) / 2 - radius; // straight part of the slot centreline
    const ha = isAlongB ? 0 : halfStraight;
    const hb = isAlongB ? halfStraight : 0;
    return max(0, boxGap(slot.ca - ha, slot.ca + ha, slot.cb - hb, slot.cb + hb, opening) - radius);
}

/**
 * Distance from the box a in [a0, a1], b in [b0, b1] (possibly degenerate, e.g. a segment) to the edge of a circle
 * or rect shape (0 if they overlap).
 */
function boxGap(a0 is number, a1 is number, b0 is number, b1 is number, opening is map) returns number
{
    if (opening.kind == "circle")
    {
        const da = max(0, max(a0 - opening.a, opening.a - a1));
        const db = max(0, max(b0 - opening.b, opening.b - b1));
        return max(0, sqrt(da ^ 2 + db ^ 2) - opening.r);
    }
    if (opening.kind == "rect")
        return sqrt(max(0, max(opening.a0 - a1, a0 - opening.a1)) ^ 2 + max(0, max(opening.b0 - b1, b0 - opening.b1)) ^ 2);
    throw regenError("Unsupported opening kind " ~ opening.kind);
}

/**
 * U3 (X, Z) holes of the PinSim joint: 4 #8-32 bolts (same parameters as the docking feature), a high and a low
 * pair, each mirrored about the centre.
 */
function jointBoltPositions(definition is map, width is number) returns array
{
    const highX = definition.jointBoltHighX / millimeter;
    const highZ = definition.jointBoltHighZ / millimeter;
    const lowX = definition.jointBoltLowX / millimeter;
    const lowZ = definition.jointBoltLowZ / millimeter;
    return [[highX, highZ], [width - highX, highZ], [lowX, lowZ], [width - lowX, lowZ]];
}

/**
 * U6 (X, Y) holes for the buck converter's 2 mounting ears (UENPO 12 V: holes 51 apart): laser-cut pilots for
 * #4 x 5/16" pan head wood screws driven from above through the ears' U-notches. `buckSlotLength` > 0 turns them into slots along X (end-arc centre distance = bolt travel); 0 = plain holes.
 */
function buckConverterSlots(definition is map) returns array
{
    const y = definition.buckSlotY / millimeter;
    const width = definition.buckSlotWidth / millimeter;
    const length = definition.buckSlotLength / millimeter + width;
    return mapArray([definition.buckSlotX1, definition.buckSlotX2], function(x)
        {
            return stadiumShape(x / millimeter, y, length, width);
        });
}

/**
 * U6 (X, Y) areas the buck converter slots must keep clear of: the holder bolt heads (button head diameter
 * `headDiameter`) and `u6PanelStrips`.
 */
function u6KeepOuts(definition is map, g is map, headDiameter is number) returns array
{
    return concatenateArrays([circles(u6BoltHoles(definition), headDiameter), u6PanelStrips(definition, g)]);
}

/** U6 (X, Y) strips under the side and front panels (finger joints) and the back bottom cleat. */
function u6PanelStrips(definition is map, g is map) returns array
{
    const yBack = g.depth - g.t;
    const cleat = definition.cleatSize / millimeter;
    return [
            rectShape(0, 0, g.t, g.depth),
            rectShape(g.W - g.t, 0, g.W, g.depth),
            rectShape(0, 0, g.W, g.t),
            rectShape(g.t, yBack - cleat, g.W - g.t, yBack)
        ];
}

// ------------------------------------------------------------------------------------------------ polygon distances
// Points are [a, b] arrays (mm); polygons are arrays of points, implicitly closed.

function vertexCentroid(points is array) returns array
{
    var sum = [0, 0];
    for (var p in points)
        sum = [sum[0] + p[0], sum[1] + p[1]];
    return [sum[0] / size(points), sum[1] / size(points)];
}

function pointSegmentDistance(p is array, s0 is array, s1 is array) returns number
{
    const da = s1[0] - s0[0];
    const db = s1[1] - s0[1];
    const lengthSq = da ^ 2 + db ^ 2;
    const along = lengthSq == 0 ? 0 : min(1, max(0, ((p[0] - s0[0]) * da + (p[1] - s0[1]) * db) / lengthSq));
    return sqrt((s0[0] + along * da - p[0]) ^ 2 + (s0[1] + along * db - p[1]) ^ 2);
}

/** Sign of the turn s0 -> s1 -> p: positive if counter-clockwise. */
function turn(s0 is array, s1 is array, p is array) returns number
{
    return (s1[0] - s0[0]) * (p[1] - s0[1]) - (s1[1] - s0[1]) * (p[0] - s0[0]);
}

function segmentDistance(p0 is array, p1 is array, q0 is array, q1 is array) returns number
{
    const crosses = turn(p0, p1, q0) * turn(p0, p1, q1) < 0 && turn(q0, q1, p0) * turn(q0, q1, p1) < 0;
    if (crosses)
        return 0;
    return min([pointSegmentDistance(p0, q0, q1), pointSegmentDistance(p1, q0, q1),
                pointSegmentDistance(q0, p0, p1), pointSegmentDistance(q1, p0, p1)]);
}

/** Even-odd rule; points on the boundary may count either way. */
function isInsidePolygon(p is array, polygon is array) returns boolean
{
    var isInside = false;
    const n = size(polygon);
    for (var i = 0; i < n; i += 1)
    {
        const s0 = polygon[i];
        const s1 = polygon[(i + n - 1) % n];
        if ((s0[1] > p[1]) != (s1[1] > p[1]) && p[0] < (s1[0] - s0[0]) * (p[1] - s0[1]) / (s1[1] - s0[1]) + s0[0])
            isInside = !isInside;
    }
    return isInside;
}

function boundaryDistance(p is array, polygon is array) returns number
{
    const n = size(polygon);
    var distance = inf;
    for (var i = 0; i < n; i += 1)
        distance = min(distance, pointSegmentDistance(p, polygon[i], polygon[(i + 1) % n]));
    return distance;
}

/** Edge-to-edge distance between two polygons, 0 if they overlap. */
function polygonsGap(p is array, q is array) returns number
{
    if (isInsidePolygon(p[0], q) || isInsidePolygon(q[0], p))
        return 0;
    var gap = inf;
    for (var i = 0; i < size(p); i += 1)
    {
        for (var j = 0; j < size(q); j += 1)
            gap = min(gap, segmentDistance(p[i], p[(i + 1) % size(p)], q[j], q[(j + 1) % size(q)]));
    }
    return gap;
}

/** Edge-to-edge distance (0 if they overlap) from a polygon to a circle or rect opening. */
function polyGap(polygon is array, opening is map) returns number
{
    if (opening.kind == "circle")
    {
        const centre = [opening.a, opening.b];
        if (isInsidePolygon(centre, polygon))
            return 0;
        return max(0, boundaryDistance(centre, polygon) - opening.r);
    }
    if (opening.kind == "rect")
    {
        const corners = [[opening.a0, opening.b0], [opening.a1, opening.b0], [opening.a1, opening.b1], [opening.a0, opening.b1]];
        return polygonsGap(polygon, corners);
    }
    throw regenError("Unsupported opening kind " ~ opening.kind);
}

// ------------------------------------------------------------------------------------------------ U7 vents
// A vent zone is a rect shape in back-view (X, Z) coordinates; every vent shape lies inside it.

/** The vent shapes of `zone` for the chosen `ventStyle`. */
function ventShapes(definition is map, zone is map) returns array
{
    if (definition.ventStyle == VentStyle.SLOTS)
        return ventSlots(zone, definition.ventWidth / millimeter, definition.ventPitch / millimeter);
    if (definition.ventStyle == VentStyle.TRIANGLES)
        return ventTriangles(zone, definition.triangleSide / millimeter, definition.triangleWeb / millimeter,
            definition.triangleEdgeScale);
    throw regenError("Unknown vent style " ~ definition.ventStyle);
}

/** Vertical rounded slots spanning the zone's Z range, every `pitch` along X, as many as fit, centred in X. */
function ventSlots(zone is map, width is number, pitch is number) returns array
{
    const count = floor((zone.a1 - zone.a0 - width) / pitch + 1e-9) + 1;
    const start = (zone.a0 + zone.a1) / 2 - (count - 1) * pitch / 2;
    var slots = [];
    for (var k = 0; k < count; k += 1)
        slots = append(slots, stadiumShape(start + k * pitch, (zone.b0 + zone.b1) / 2, width, zone.b1 - zone.b0));
    return slots;
}

/**
 * Graded triangle tiling: rows (from the zone's bottom-left corner) of alternating up / down equilateral triangles
 * of side `side`, row height side * sqrt(3) / 2, odd rows shifted by -side / 2. Each triangle is shrunk about its
 * centroid so that neighbours are `web` apart, and kept only if that shrunk version lies inside the zone. Kept
 * triangles are scaled again about their centroid by 1 - (1 - edgeScale) * t^2, where t is the centroid's X distance
 * from the zone centre over the zone's half width (so 1 in the middle, edgeScale at the ends). The whole pattern is
 * then shifted so its bounding box is centred in the zone. Returns poly shapes.
 */
function ventTriangles(zone is map, side is number, web is number, edgeScale is number) returns array
{
    const rowHeight = side * sqrt(3) / 2;
    const inradius = side / (2 * sqrt(3));
    const webScale = (inradius - web / 2) / inradius;
    if (webScale <= 0)
        throw regenError("Vent triangle web " ~ web ~ " mm leaves no opening in " ~ side ~ " mm triangles");
    const centreX = (zone.a0 + zone.a1) / 2;
    const halfWidth = (zone.a1 - zone.a0) / 2;
    var triangles = [];
    var row = 0;
    for (var z = zone.b0; z < zone.b1; z += rowHeight)
    {
        for (var x = zone.a0 - (row % 2 == 1 ? side / 2 : 0); x < zone.a1; x += side)
        {
            const up = [[x, z], [x + side, z], [x + side / 2, z + rowHeight]];
            const down = [[x + side / 2, z + rowHeight], [x + side * 1.5, z + rowHeight], [x + side, z]];
            for (var corners in [up, down])
            {
                const full = scaledAboutCentroid(corners, webScale);
                if (!isInsideRect(full, zone))
                    continue;
                const t = abs(vertexCentroid(corners)[0] - centreX) / halfWidth;
                triangles = append(triangles, scaledAboutCentroid(full, 1 - (1 - edgeScale) * t ^ 2));
            }
        }
        row += 1;
    }
    return mapArray(centredInZone(triangles, zone), function(points)
        {
            return polyShape(points);
        });
}

function scaledAboutCentroid(points is array, scale is number) returns array
{
    const c = vertexCentroid(points);
    return mapArray(points, function(p)
        {
            return [c[0] + (p[0] - c[0]) * scale, c[1] + (p[1] - c[1]) * scale];
        });
}

function isInsideRect(points is array, rect is map) returns boolean
{
    for (var p in points)
    {
        if (p[0] < rect.a0 || p[0] > rect.a1 || p[1] < rect.b0 || p[1] > rect.b1)
            return false;
    }
    return true;
}

/** `polygons` all shifted by the same offset so that their joint bounding box is centred in the `zone` rect. */
function centredInZone(polygons is array, zone is map) returns array
{
    if (size(polygons) == 0)
        return polygons;
    var lo = [inf, inf];
    var hi = [-inf, -inf];
    for (var polygon in polygons)
    {
        for (var p in polygon)
        {
            lo = [min(lo[0], p[0]), min(lo[1], p[1])];
            hi = [max(hi[0], p[0]), max(hi[1], p[1])];
        }
    }
    const da = (zone.a0 + zone.a1) / 2 - (lo[0] + hi[0]) / 2;
    const db = (zone.b0 + zone.b1) / 2 - (lo[1] + hi[1]) / 2;
    return mapArray(polygons, function(polygon)
        {
            return mapArray(polygon, function(p)
                {
                    return [p[0] + da, p[1] + db];
                });
        });
}

// ------------------------------------------------------------------------------------------------ feature

export enum VentStyle
{
    annotation { "Name" : "Graded triangles" }
    TRIANGLES,
    annotation { "Name" : "Vertical slots" }
    SLOTS
}

annotation { "Feature Type Name" : "Arcade shell",
        "Feature Type Description" : "Build B screen + PC unit: finger-jointed laser-cut shell U1-U7 and hardwood cleats, in the unit frame." }
export const arcadeShell = defineFeature(function(context is Context, id is Id, definition is map)
    precondition
    {
        annotation { "Group Name" : "Shell", "Collapsed By Default" : false }
        {
            annotation { "Name" : "Sheet thickness" }
            isLength(definition.thickness, { (millimeter) : [3, 5.16, 20] } as LengthBoundSpec);
            annotation { "Name" : "Width (X, incl. tabs)" }
            isLength(definition.width, { (millimeter) : [100, 482.6, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Depth (Y)" }
            isLength(definition.depth, { (millimeter) : [50, 150, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Front height (to screen face lower edge C)" }
            isLength(definition.frontHeight, { (millimeter) : [20, 98.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen face length (C to D)" }
            isLength(definition.screenLength, { (millimeter) : [50, 180, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen face tilt back from vertical" }
            isAngle(definition.screenTilt, { (degree) : [5, 20, 45] } as AngleBoundSpec);
            annotation { "Name" : "Target finger length (odd count per edge)" }
            isLength(definition.fingerTarget, { (millimeter) : [10, 35, 200] } as LengthBoundSpec);
            annotation { "Name" : "Kerf (outline grows by kerf / 2; 0 = nominal)" }
            isLength(definition.kerf, { (millimeter) : [0, 0, 1] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U3 front", "Collapsed By Default" : true }
        {
            // Round opening centred on the PinSim's 21 mm cable hole; same names and defaults as the docking feature.
            annotation { "Name" : "PinSim cable opening diameter" }
            isLength(definition.usbDiameter, { (millimeter) : [5, 25, 200] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable opening centre X" }
            isLength(definition.usbX, { (millimeter) : [0, 241.3, 2000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim cable opening centre Z" }
            isLength(definition.usbZ, { (millimeter) : [0, 20.6, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim joint high bolts X from the outer side faces" }
            isLength(definition.jointBoltHighX, { (millimeter) : [0, 100, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim joint high bolts Z" }
            isLength(definition.jointBoltHighZ, { (millimeter) : [0, 69.25, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim joint low bolts X from the outer side faces" }
            isLength(definition.jointBoltLowX, { (millimeter) : [0, 26.3, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim joint low bolts Z" }
            isLength(definition.jointBoltLowZ, { (millimeter) : [0, 25, 1000] } as LengthBoundSpec);
            annotation { "Name" : "PinSim joint bolt clearance hole (#8-32, P8 bolt blocks)" }
            isLength(definition.jointBoltClearance, { (millimeter) : [1, 4.6, 10] } as LengthBoundSpec);
            annotation { "Name" : "PinSim joint holes in U3 (take the T-nut barrel tips: barrel 6.4 + 0.4)" }
            isLength(definition.jointBoltU3Hole, { (millimeter) : [1, 6.8, 20] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U4 screen face (u, v)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Screen window width (u)" }
            isLength(definition.windowWidth, { (millimeter) : [10, 224, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen window height (v)" }
            isLength(definition.windowHeight, { (millimeter) : [10, 127, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Screen window centre u" }
            isLength(definition.windowU, { (millimeter) : [0, 241.3, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Screen window centre v" }
            isLength(definition.windowV, { (millimeter) : [0, 95, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Speaker cutout width (u; = speakers ridgeWidth + 2 x 0.3)" }
            isLength(definition.grilleWidth, { (millimeter) : [5, 52.3, 500] } as LengthBoundSpec);
            annotation { "Name" : "Speaker cutout height (v; = ridgeWidth + coneLength - coneWidth + 0.6)" }
            isLength(definition.grilleHeight, { (millimeter) : [5, 64.1, 500] } as LengthBoundSpec);
            annotation { "Name" : "Speaker cutout centre u from the outer side faces" }
            isLength(definition.grilleU, { (millimeter) : [5, 67.4, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Speaker cutout centre v (cone centre: speakers centreV + coneOffsetV)" }
            isLength(definition.grilleV, { (millimeter) : [0, 98.4, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Front I/O opening width (u; its left end is a half circle round the knob)" }
            isLength(definition.frontIoWidth, { (millimeter) : [5, 87, 500] } as LengthBoundSpec);
            annotation { "Name" : "Front I/O opening height (v)" }
            isLength(definition.frontIoHeight, { (millimeter) : [5, 35, 500] } as LengthBoundSpec);
            annotation { "Name" : "Front I/O opening centre u" }
            isLength(definition.frontIoU, { (millimeter) : [0, 64, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Front I/O opening centre v" }
            isLength(definition.frontIoV, { (millimeter) : [0, 27.5, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Front I/O opening right corner radius" }
            isLength(definition.frontIoCornerRadius, { (millimeter) : [0.5, 6, 50] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U4-U5 mitre blocks (P9)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Mitre block leg length" }
            isLength(definition.mitreBlockLeg, { (millimeter) : [3, 12, 50] } as LengthBoundSpec);
            annotation { "Name" : "Mitre block length (X)" }
            isLength(definition.mitreBlockLength, { (millimeter) : [5, 40, 200] } as LengthBoundSpec);
            annotation { "Name" : "Mitre block 1 centre from the outer side faces (X)" }
            isLength(definition.mitreBlockX1, { (millimeter) : [0, 42, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Mitre block 2 centre from the outer side faces (X)" }
            isLength(definition.mitreBlockX2, { (millimeter) : [0, 90, 1000] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U3-U4 seam blocks (P8)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Centre seam block leg down U3 (Z)" }
            isLength(definition.seamBlockLegU3, { (millimeter) : [8, 14, 40] } as LengthBoundSpec);
            annotation { "Name" : "Seam block leg up U4 (v, keep below P13 at v 15.25)" }
            isLength(definition.seamBlockLegU4, { (millimeter) : [5, 12, 40] } as LengthBoundSpec);
            annotation { "Name" : "Seam block thickness off the panels" }
            isLength(definition.seamBlockDepth, { (millimeter) : [5, 8, 20] } as LengthBoundSpec);
            annotation { "Name" : "Seam block length (X)" }
            isLength(definition.seamBlockLength, { (millimeter) : [10, 50, 150] } as LengthBoundSpec);
            annotation { "Name" : "Bolt blocks: joint washer diameter (on the block's back face)" }
            isLength(definition.boltBlockWasherDiameter, { (millimeter) : [5, 16, 40] } as LengthBoundSpec);
            annotation { "Name" : "Bolt blocks: U3 leg below the washer's edge" }
            isLength(definition.boltBlockMargin, { (millimeter) : [0, 3, 20] } as LengthBoundSpec);
            annotation { "Name" : "Left bolt block: U4 leg starts at X (clear of P3's flange)" }
            isLength(definition.boltBlockLeftLegX0, { (millimeter) : [0, 108.5, 500] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U1 / U2 sides, U6 bolt holes", "Collapsed By Default" : true }
        {
            annotation { "Name" : "M3 bolt hole diameter (U6 holders and foot bolts, side panel cups)" }
            isLength(definition.boltDiameter, { (millimeter) : [1, 3.4, 10] } as LengthBoundSpec);
            annotation { "Name" : "U6 M3 button head diameter (ISO 7380, from below; clearance checks)" }
            isLength(definition.u6HeadDiameter, { (millimeter) : [2, 5.7, 20] } as LengthBoundSpec);
            annotation { "Name" : "Side panel cup bolt countersink diameter" }
            isLength(definition.boltCskDiameter, { (millimeter) : [2, 6.8, 20] } as LengthBoundSpec);
            annotation { "Name" : "Countersink angle" }
            isAngle(definition.cskAngle, { (degree) : [60, 90, 120] } as AngleBoundSpec);
            annotation { "Name" : "Handhold slot length (Y)" }
            isLength(definition.handholdLength, { (millimeter) : [10, 90, 500] } as LengthBoundSpec);
            annotation { "Name" : "Handhold slot height (Z)" }
            isLength(definition.handholdHeight, { (millimeter) : [5, 36, 200] } as LengthBoundSpec);
            annotation { "Name" : "Handhold slot centre Y" }
            isLength(definition.handholdY, { (millimeter) : [0, 80, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Handhold slot centre Z" }
            isLength(definition.handholdZ, { (millimeter) : [0, 62, 1000] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U6 back feet (screw-on rubber, M3 through-bolts)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Foot bolt X from the side outer faces" }
            isLength(definition.footBoltX, { (millimeter) : [5, 22, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Foot bolt Y" }
            isLength(definition.footBoltY, { (millimeter) : [5, 125, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Foot face diameter against U6" }
            isLength(definition.footBoxDiameter, { (millimeter) : [5, 18, 60] } as LengthBoundSpec);
            annotation { "Name" : "Foot floor face diameter (head recess side)" }
            isLength(definition.footFloorDiameter, { (millimeter) : [5, 15, 60] } as LengthBoundSpec);
            annotation { "Name" : "Foot thickness (REF)" }
            isLength(definition.footThickness, { (millimeter) : [1, 5, 30] } as LengthBoundSpec);
            annotation { "Name" : "Foot bolt washer diameter (inside)" }
            isLength(definition.footWasherDiameter, { (millimeter) : [3, 7, 30] } as LengthBoundSpec);
            annotation { "Name" : "Minimum foot edge distance to U6 bolt heads and buck slots" }
            isLength(definition.footClearance, { (millimeter) : [0, 3, 50] } as LengthBoundSpec);
            annotation { "Name" : "Minimum washer edge distance to the panels and the back cleat" }
            isLength(definition.footNutClearance, { (millimeter) : [0, 1, 50] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U6 buck converter slots (X, Y)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Buck converter slot centre Y" }
            isLength(definition.buckSlotY, { (millimeter) : [0, 75, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter slot length (X, bolt travel between end-arc centres)" }
            isLength(definition.buckSlotLength, { (millimeter) : [0, 0, 200] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter slot 1 centre X" }
            isLength(definition.buckSlotX1, { (millimeter) : [0, 394.5, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter slot 2 centre X" }
            isLength(definition.buckSlotX2, { (millimeter) : [0, 445.5, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Buck converter hole diameter (pilot for #4 wood screws from above)" }
            isLength(definition.buckSlotWidth, { (millimeter) : [1, 2.0, 10] } as LengthBoundSpec);
        }
        annotation { "Group Name" : "U7 back (X, Z)", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Clearance around U7 (per edge)" }
            isLength(definition.backGap, { (millimeter) : [0, 0.3, 5] } as LengthBoundSpec);
            // Power inlet: P7a USB-C inlet insert (IO plates tab, feature "USB-C inlet"), bolted to U6, its nose
            // in a plain U7 hole. inletX / inletZ / inletNose* / inletBoltY* / inletCleatGap* must match P7a.
            annotation { "Name" : "Power inlet receptacle axis X (inletX)" }
            isLength(definition.inletX, { (millimeter) : [0, 435, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Power inlet receptacle axis Z (inletZ)" }
            isLength(definition.inletZ, { (millimeter) : [0, 21, 1000] } as LengthBoundSpec);
            annotation { "Name" : "P7a nose width X (inletNoseWidth)" }
            isLength(definition.inletNoseWidth, { (millimeter) : [5, 18, 100] } as LengthBoundSpec);
            annotation { "Name" : "P7a nose height Z (inletNoseHeight)" }
            isLength(definition.inletNoseHeight, { (millimeter) : [5, 16, 100] } as LengthBoundSpec);
            annotation { "Name" : "U7 hole clearance around the nose (per side)" }
            isLength(definition.inletHoleClearance, { (millimeter) : [0, 0.5, 5] } as LengthBoundSpec);
            annotation { "Name" : "Minimum wood from the inlet hole to U7's edges" }
            isLength(definition.inletEdgeClearance, { (millimeter) : [0, 6, 50] } as LengthBoundSpec);
            annotation { "Name" : "Bottom back cleat gap for P7a, left of inletX" }
            isLength(definition.inletCleatGapLeft, { (millimeter) : [0, 9.5, 100] } as LengthBoundSpec);
            annotation { "Name" : "Bottom back cleat gap for P7a, right of inletX" }
            isLength(definition.inletCleatGapRight, { (millimeter) : [0, 14.1, 100] } as LengthBoundSpec);
            annotation { "Name" : "P7a U6 bolt 1 Y (at inletX, countersunk from below)" }
            isLength(definition.inletBoltY1, { (millimeter) : [0, 132, 1000] } as LengthBoundSpec);
            annotation { "Name" : "P7a U6 bolt 2 Y (at inletX, countersunk from below)" }
            isLength(definition.inletBoltY2, { (millimeter) : [0, 122, 1000] } as LengthBoundSpec);
            // Vent zones: every vent shape lies inside these X / Z bounds.
            annotation { "Name" : "Vent style" }
            definition.ventStyle is VentStyle;
            if (definition.ventStyle == VentStyle.SLOTS)
            {
                annotation { "Name" : "Vent slot width" }
                isLength(definition.ventWidth, { (millimeter) : [1, 6, 50] } as LengthBoundSpec);
                annotation { "Name" : "Vent slot pitch (X)" }
                isLength(definition.ventPitch, { (millimeter) : [2, 15, 100] } as LengthBoundSpec);
            }
            if (definition.ventStyle == VentStyle.TRIANGLES)
            {
                annotation { "Name" : "Vent triangle side (tiling, before web and grading)" }
                isLength(definition.triangleSide, { (millimeter) : [5, 18, 100] } as LengthBoundSpec);
                annotation { "Name" : "Vent triangle web (between full-size neighbours)" }
                isLength(definition.triangleWeb, { (millimeter) : [0.5, 3.5, 20] } as LengthBoundSpec);
                annotation { "Name" : "Vent triangle scale at the zone ends (X, 1 = no grading)" }
                isReal(definition.triangleEdgeScale, { (unitless) : [0.05, 0.3, 1] } as RealBoundSpec);
            }
            annotation { "Name" : "Intake vent zone left X" }
            isLength(definition.intakeX0, { (millimeter) : [0, 37, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Intake vent zone right X" }
            isLength(definition.intakeX1, { (millimeter) : [0, 403, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Intake vent zone bottom Z" }
            isLength(definition.intakeZ0, { (millimeter) : [0, 20, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Intake vent zone top Z" }
            isLength(definition.intakeZ1, { (millimeter) : [0, 70, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Exhaust vent zone left X" }
            isLength(definition.exhaustX0, { (millimeter) : [0, 37, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Exhaust vent zone right X" }
            isLength(definition.exhaustX1, { (millimeter) : [0, 445.6, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Exhaust vent zone bottom Z" }
            isLength(definition.exhaustZ0, { (millimeter) : [0, 200, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Exhaust vent zone top Z" }
            isLength(definition.exhaustZ1, { (millimeter) : [0, 248, 1000] } as LengthBoundSpec);
            annotation { "Name" : "Minimum vent to hole distance" }
            isLength(definition.ventHoleClearance, { (millimeter) : [0, 5, 50] } as LengthBoundSpec);
            annotation { "Name" : "Back wood screw hole diameter (3.5 x 16 countersunk)" }
            isLength(definition.screwClearance, { (millimeter) : [2, 4, 10] } as LengthBoundSpec);
            annotation { "Name" : "Back wood screw countersink diameter (outer face, by hand)" }
            isLength(definition.screwCskDiameter, { (millimeter) : [3, 7.2, 15] } as LengthBoundSpec);
            annotation { "Name" : "Minimum screw distance to a cleat piece end" }
            isLength(definition.screwEndDistance, { (millimeter) : [0, 15, 100] } as LengthBoundSpec);
            annotation { "Name" : "Pull tab centre X (U7 bottom edge)" }
            isLength(definition.pullTabX, { (millimeter) : [0, 241.3, 2000] } as LengthBoundSpec);
            annotation { "Name" : "Pull tab notch width (X; 0 = no pull tab)" }
            isLength(definition.pullTabWidth, { (millimeter) : [0, 22, 100] } as LengthBoundSpec);
            annotation { "Name" : "Pull tab notch height (Z)" }
            isLength(definition.pullTabNotch, { (millimeter) : [0.5, 1.5, 10] } as LengthBoundSpec);
            annotation { "Name" : "Pull tab gap in the bottom back cleat (X)" }
            isLength(definition.pullTabCleatGap, { (millimeter) : [5, 30, 100] } as LengthBoundSpec);
            annotation { "Name" : "Screws per top / bottom cleat" }
            isInteger(definition.screwsLong, { (unitless) : [1, 2, 10] } as IntegerBoundSpec);
            annotation { "Name" : "Screws per side cleat" }
            isInteger(definition.screwsShort, { (unitless) : [1, 2, 10] } as IntegerBoundSpec);
        }
        annotation { "Group Name" : "W2 cleats", "Collapsed By Default" : true }
        {
            annotation { "Name" : "Back cleat section (square)" }
            isLength(definition.cleatSize, { (millimeter) : [5, 12, 50] } as LengthBoundSpec);
            annotation { "Name" : "Back cleat wood screw pilot diameter" }
            isLength(definition.screwPilotDiameter, { (millimeter) : [1, 2.5, 12] } as LengthBoundSpec);
            annotation { "Name" : "Back cleat wood screw pilot depth" }
            isLength(definition.screwPilotDepth, { (millimeter) : [2, 12, 50] } as LengthBoundSpec);
        }
    }
    {
        var stage = new box("parameters");
        try
        {
            buildShell(context, id, definition, stage);
        }
        catch (e)
        {
            throw regenError("Arcade shell failed at step '" ~ stage[] ~ "': " ~ toString(e));
        }
    });
