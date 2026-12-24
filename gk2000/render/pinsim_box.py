"""The user's Mini PinSim Mini box (Thingiverse 4396382), measured from its laser SVGs, in cabinet coordinates (mm).

Built from 0.203 in ply, so every finger is T_MM deep instead of the SVGs' 1/4 in. Front at Y -157.2, back at
Y -2 (the PinSim docks 2 mm in front of U3), X 0..482.6. The SVG's top edge is the box's back: v here runs up the
slope from the front edge. The bottom (S1) and the hardware are in docking.step.
"""
import math

from build123d import Face, Solid, Vector, Wire, extrude
from shapely.geometry import Point, Polygon, box

T_MM = 0.203 * 25.4
W_MM, D_MM = 482.6, 155.2
FRONT_H_MM, BACK_EDGE_H_MM, BACK_PANEL_H_MM = 60.0, 98.2, 95.0
Y0 = -157.2  # front face
SLOPE = Vector(0, D_MM, BACK_EDGE_H_MM - FRONT_H_MM).normalized()
NORMAL = Vector(0, -(BACK_EDGE_H_MM - FRONT_H_MM), D_MM).normalized()
SLOPE_LEN = math.hypot(D_MM, BACK_EDGE_H_MM - FRONT_H_MM)
SIDE_TABS = [(32.0, 64.0), (96.0, 128.0)]  # along the slope from the front edge
FRONT_TAB_Z = (20.0, 40.0)
BACK_TABS_Z = [(19.6, 39.2), (58.8, 78.4)]
FLIPPER = (95.25, 37.84, 14.2)  # side hole: Y from the front, Z, radius
STICK_UV = (241.3, 79.8)
STICK_SCREWS_DUV = (20.0, 41.25)  # the stick plate's 4 screws: half-spacing across and up the slope
STICK_HOLE_R, SCREW_HOLE_R, BUTTON_HOLE_R = 12.5, 2.75, 14.75
BUTTON_UVS = [(96.3, 79.8), (146.3, 79.8), (336.3, 61.8), (336.3, 97.8), (367.6, 79.8), (367.6, 115.8),
              (403.6, 79.8), (403.6, 115.8)]
USB_HOLE = (241.3, 20.6, 10.0)  # back panel: X, Z, radius


def solid(poly: Polygon, to3d, normal: Vector) -> Solid:
    outer = Wire.make_polygon([to3d(x, y) for x, y in poly.exterior.coords[:-1]])
    holes = [Wire.make_polygon([to3d(x, y) for x, y in r.coords[:-1]]) for r in poly.interiors]
    return extrude(Face(outer, holes), amount=T_MM, dir=normal)


def slope_point(s: float, lift: float = 0.0) -> tuple[float, float]:
    """(Y from the front, Z) of a point s along the sides' top edge, lifted along its normal."""
    p = Vector(0, 0, FRONT_H_MM) + SLOPE * s + NORMAL * lift
    return p.Y, p.Z


def side() -> Polygon:
    pts = [(0, 0), (D_MM, 0)]
    for z0, z1 in BACK_TABS_Z:
        pts += [(D_MM, z0), (D_MM - T_MM, z0), (D_MM - T_MM, z1), (D_MM, z1)]
    pts.append((D_MM, BACK_EDGE_H_MM))
    for s0, s1 in reversed(SIDE_TABS):
        pts += [slope_point(s1), slope_point(s1, T_MM), slope_point(s0, T_MM), slope_point(s0)]
    pts.append((0, FRONT_H_MM))
    z0, z1 = FRONT_TAB_Z
    pts += [(0, z1), (T_MM, z1), (T_MM, z0), (0, z0)]
    y, z, r = FLIPPER
    return Polygon(pts).difference(Point(y, z).buffer(r, 32))


def front() -> Polygon:
    z0, z1 = FRONT_TAB_Z
    return box(T_MM, 0, W_MM - T_MM, FRONT_H_MM).union(box(0, z0, W_MM, z1))


def back() -> Polygon:
    p = box(T_MM, 0, W_MM - T_MM, BACK_PANEL_H_MM)
    for z0, z1 in BACK_TABS_Z:
        p = p.union(box(0, z0, W_MM, z1))
    x, z, r = USB_HOLE
    return p.difference(Point(x, z).buffer(r, 32))


def top() -> Polygon:
    p = box(0, 0, W_MM, SLOPE_LEN)
    for v0, v1 in SIDE_TABS:
        p = p.difference(box(-1, v0, T_MM, v1)).difference(box(W_MM - T_MM, v0, W_MM + 1, v1))
    su, sv = STICK_UV
    du, dv = STICK_SCREWS_DUV
    holes = [Point(su, sv).buffer(STICK_HOLE_R, 32)]
    holes += [Point(su + a * du, sv + b * dv).buffer(SCREW_HOLE_R, 16) for a in (-1, 1) for b in (-1, 1)]
    holes += [Point(u, v).buffer(BUTTON_HOLE_R, 48) for u, v in BUTTON_UVS]
    for h in holes:
        p = p.difference(h)
    return p


def panels() -> dict[str, Solid]:
    """The five panels, as built, in cabinet coordinates."""
    return {
        "PinSim side L": solid(side(), lambda y, z: (0, Y0 + y, z), Vector(1, 0, 0)),
        "PinSim side R": solid(side(), lambda y, z: (W_MM, Y0 + y, z), Vector(-1, 0, 0)),
        "PinSim front": solid(front(), lambda x, z: (x, Y0, z), Vector(0, 1, 0)),
        "PinSim back": solid(back(), lambda x, z: (x, Y0 + D_MM, z), Vector(0, -1, 0)),
        "PinSim top": solid(top(), lambda u, v: tuple(Vector(u, Y0, FRONT_H_MM) + SLOPE * v), NORMAL),
    }


def top_surface() -> dict[str, list[float]]:
    """The top panel's upper face: origin (u 0, v 0), the slope (v) and normal directions, for placing controls."""
    origin = Vector(0, Y0, FRONT_H_MM) + NORMAL * T_MM
    return {name: [v.X, v.Y, v.Z] for name, v in (("origin", origin), ("slope", SLOPE), ("normal", NORMAL))}
