"""Blender (Cycles) renders of the GameKid 2000 (screen unit + docked PinSim) with a resin P16 cartridge in the slot,
or of the cartridge alone, from the meshes that meshes.py writes.

Run: blender -b -P scene.py -- MESH_DIR SHOT OUT.png [SAMPLES]
SHOT: front | player | side | inside (the README's), full | full_left | full_high | full_slot | full_io | full_stick (the
console), cart_front | cart_back (the cartridge alone). inside: from behind, without the back panel, with the wiring
and the small parts of wiring.py.
Renders on the GPU (OptiX) when there is one.

Colours as built: maple ply with laser-charred cut edges, charcoal ASA prints, purple handhold cups (P10), very
light pink resin cartridge. The PinSim's controls (30 mm buttons, ball-top stick) and the front I/O (P12 knob,
3.5 mm jack, USB 3.0 socket) are simple stand-ins placed from the PinSim SVG and P3's spec.
"""
import json
import math
import re
import sys
from pathlib import Path

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

sys.path.append(str(Path(__file__).resolve().parent))
import wiring

GK = Path(__file__).resolve().parent.parent
EXPORTS = GK / "exports/build-b"
SCREEN_IMG = GK / "software/plymouth/gamekid/splash.png"
MM = 0.001
CAB_W_MM = 482.6
CART_W_MM = 143.36  # P16 across (model x)

args = sys.argv[sys.argv.index("--") + 1:]
MESH_DIR, SHOT, OUT = Path(args[0]), args[1], args[2]
SAMPLES = int(args[3]) if len(args) > 3 else 256

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene


# ----------------------------------------------------------------------------- materials
def srgb(c):
    return tuple((v / 255) ** 2.2 for v in c)


def principled(name, rgb, rough=0.5, metal=0.0, coat=0.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*srgb(rgb), 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    b.inputs["Coat Weight"].default_value = coat
    return m


def wood(name, light, dark, scale=0.12, direction="Z"):
    """Veneer: distorted saw-wave bands varying along `direction` (object coordinates, mm)."""
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    n, link = m.node_tree.nodes, m.node_tree.links.new
    b = n["Principled BSDF"]
    b.inputs["Roughness"].default_value = 0.55
    tc = n.new("ShaderNodeTexCoord")
    wave = n.new("ShaderNodeTexWave")
    wave.bands_direction = direction
    wave.wave_profile = "SAW"
    wave.inputs["Scale"].default_value = scale
    wave.inputs["Distortion"].default_value = 2.2
    wave.inputs["Detail"].default_value = 3.0
    wave.inputs["Detail Scale"].default_value = 0.6
    link(tc.outputs["Object"], wave.inputs["Vector"])
    ramp = n.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].color = (*srgb(dark), 1)
    ramp.color_ramp.elements[1].color = (*srgb(light), 1)
    link(wave.outputs["Fac"], ramp.inputs["Fac"])
    link(ramp.outputs["Color"], b.inputs["Base Color"])
    return m


PLY = wood("ply", (200, 156, 104), (176, 128, 80))
PLY_SLOPED = wood("ply sloped", (200, 156, 104), (176, 128, 80), direction="Y")  # grain along X on a slope or flat
PINE = wood("pine", (205, 160, 100), (170, 120, 66), 0.08)
CHAR = principled("laser char", (62, 40, 24), 0.85)
MDF = principled("mdf", (150, 118, 82), 0.9)
RUBBER = principled("rubber", (25, 25, 27), 0.9)
STEEL = principled("steel", (190, 192, 196), 0.3, metal=1.0)
ALU = principled("aluminium", (200, 202, 206), 0.35, metal=1.0)
PCB_GREEN = principled("pcb", (20, 90, 45), 0.35, coat=0.3)
PCB_BLUE = principled("pcb blue", (20, 50, 120), 0.35, coat=0.3)
BLACK = principled("black plastic", (22, 22, 24), 0.45)
VOID = principled("void", (5, 5, 6), 0.9)
ASA = principled("ASA charcoal", (45, 45, 48), 0.55)
WHITE = principled("ASA white", (235, 235, 230), 0.5)
PURPLE = principled("ASA purple", (110, 40, 180), 0.5)
PINK = principled("resin light pink", (248, 200, 215), 0.3, coat=0.2)
USB_BLUE = principled("usb3 blue", (20, 70, 200), 0.4)
BEELINK = principled("mini PC", (26, 28, 38), 0.4)
BTN_RING = principled("button ring", (20, 50, 150), 0.35, coat=0.4)
BTN_CAP = principled("button cap", (60, 140, 230), 0.25, coat=0.6)
BALL = principled("ball top", (210, 30, 30), 0.15, coat=0.8)
PCB_BLACK = principled("pcb black", (16, 17, 20), 0.3, coat=0.4)
WIRING = {  # materials named in wiring.py
    "black": BLACK, "steel": STEEL, "print": ASA, "pcb green": PCB_GREEN,
    "white cable": principled("white cable", (225, 226, 228), 0.4),
    "grey": principled("grey cable", (120, 122, 128), 0.4),
    "wire red": principled("wire red", (190, 20, 20), 0.35),
    "wire green": principled("wire green", (20, 130, 50), 0.35),
    "wire yellow": principled("wire yellow", (230, 190, 20), 0.35),
    "white plastic": principled("white plastic", (222, 222, 216), 0.4),
    "vga blue": principled("vga blue", (30, 70, 190), 0.4),
    "buck blue": principled("heat-shrink blue", (40, 90, 200), 0.25),
    "terminal blue": principled("terminal blue", (25, 95, 200), 0.4),
    "lever orange": principled("lever orange", (235, 120, 20), 0.4),
    "pcb yellow": principled("pcb yellow", (200, 150, 40), 0.4, coat=0.2),
    "coil red": principled("coil red", (200, 40, 70), 0.35),
    "black chip": principled("chip", (40, 41, 44), 0.35),
}
BLACK_OXIDE = principled("black oxide", (40, 40, 44), 0.35, metal=0.8)

MATERIAL_RULES = [  # first key found in the mesh name wins; anything else is a charcoal print
    ("P16", PINK), ("foot", RUBBER), ("screw", STEEL), ("washer", STEEL), ("T-nut", STEEL),
    ("encoder board", PCB_GREEN), ("flipper", BTN_CAP), ("reader", PCB_BLACK), ("PinSim bottom", MDF),
    ("PinSim top", PLY_SLOPED), ("PinSim", PLY), ("W2", PINE),
]
EXPORTED_PARTS = [  # exports/build-b meshes in cabinet coordinates that the STEP files lack
    ("P3_front_io_plate", ASA), ("P4L_speaker_mount", ASA), ("P4R_speaker_mount", ASA),
    ("P5a_pc_cradle_front", ASA), ("P5b_pc_cradle_back", ASA), ("P5c_pc_clamp_bar", ASA), ("P6_cable_anchor", ASA),
    ("P7_usbc_inlet", ASA), ("P13_screen_retainer_frame", ASA), ("P14_driver_board_mount", ASA),
    ("P10_handhold_cup", PURPLE), ("ref/REF_Beelink", BEELINK), ("ref/REF_speaker_L", BLACK),
    ("ref/REF_speaker_R", BLACK), ("ref/REF_driver_board", PCB_GREEN), ("ref/REF_buck_12V", ALU),
    ("ref/REF_keypad", PCB_GREEN), ("ref/REF_PD_PD_trigger_PCB", PCB_BLUE), ("ref/REF_PD_USB_C_receptacle", STEEL),
    ("ref/REF_PD_DIP_switch_body", USB_BLUE), ("ref/REF_PD_screw_terminal_block", USB_BLUE),
    ("ref/W1_carrier_plate", PLY),
]


def material_for(name):
    if re.match(r"U\d", name):  # the screen unit's panels; U5 (top) and U6 (floor) lie flat
        return PLY_SLOPED if name.startswith(("U5", "U6")) else PLY
    return next((m for key, m in MATERIAL_RULES if key in name), ASA)


# ----------------------------------------------------------------------------- loading
def char_edges(ob):
    """Laser-cut edges (faces along the panel's thin axis) in CHAR, its two faces in the panel's wood."""
    verts = np.array([v.co[:] for v in ob.data.vertices])
    c = verts - verts.mean(axis=0)
    axis = Vector(np.linalg.eigh(c.T @ c)[1][:, 0])
    ob.data.materials.append(CHAR)
    for poly in ob.data.polygons:
        poly.material_index = 1 if abs(poly.normal.dot(axis)) < 0.3 else 0


def load(path, mat, mirror_x=False):
    bpy.ops.wm.stl_import(filepath=str(path))
    ob = bpy.context.selected_objects[0]
    ob.scale = (-MM if mirror_x else MM, MM, MM)
    if mirror_x:
        ob.location.x = CAB_W_MM * MM
    ob.data.materials.append(mat)
    bpy.ops.object.shade_auto_smooth(angle=math.radians(30))
    if mat in (PLY, PLY_SLOPED):
        char_edges(ob)
    return ob


M3_HEAD_DIA_MM = 6.72  # ISO 10642, 90 degree countersunk head
M3_HEX_AF_MM = 2.0


def countersunk_m3(surface_mm, outward):
    """Flush M3 countersunk hex-socket screw head: its top at `surface_mm`, `outward` the face's normal."""
    n = Vector(outward).normalized()
    rotation = Vector((0, 0, 1)).rotation_difference(n).to_euler()
    depth = (M3_HEAD_DIA_MM - 3.0) / 2  # 90 degrees: from the head's edge down to the shank
    bpy.ops.mesh.primitive_cone_add(vertices=48, radius1=1.5 * MM, radius2=M3_HEAD_DIA_MM / 2 * MM, depth=depth * MM,
                                    location=(Vector(surface_mm) - n * (depth / 2 - 0.02)) * MM, rotation=rotation)
    bpy.context.object.data.materials.append(STEEL)
    socket_depth = 1.3
    bpy.ops.mesh.primitive_cylinder_add(vertices=6, radius=M3_HEX_AF_MM / math.sqrt(3) * MM, depth=socket_depth * MM,
                                        location=(Vector(surface_mm) - n * (socket_depth / 2 - 0.04)) * MM,
                                        rotation=rotation)
    bpy.context.object.data.materials.append(VOID)


def cylinder(centre_mm, axis_rotation, r, h, mat, vertices=64):
    bpy.ops.mesh.primitive_cylinder_add(vertices=vertices, radius=r * MM, depth=h * MM,
                                        location=Vector(centre_mm) * MM, rotation=axis_rotation)
    ob = bpy.context.object
    ob.data.materials.append(mat)
    bpy.ops.object.shade_auto_smooth(angle=math.radians(40))
    return ob


# ----------------------------------------------------------------------------- PinSim controls
class PinSimTop:
    """The PinSim top panel's upper face (from meshes.py): u across from the left edge, v up the slope, mm."""

    def __init__(self, surface):
        self.origin = Vector(surface["origin"])
        self.slope = Vector(surface["slope"])
        self.normal = Vector(surface["normal"])
        self.rotation = (math.atan2(-self.normal.y, self.normal.z), 0, 0)  # local Z -> normal

    def point(self, u, v, lift=0.0):
        return Vector((u, 0, 0)) + self.origin + self.slope * v + self.normal * lift

    def disc(self, u, v, r, z0, h, mat, vertices=64):
        """Cylinder (or prism) standing on the panel, its base z0 above the face."""
        return cylinder(self.point(u, v, z0 + h / 2), self.rotation, r, h, mat, vertices)


# M5 pan head (ISO 14583: 9.5 across, 3.65 tall), as (radius, height) up its side, mm
PAN_HEAD_PROFILE = [(4.75, 0.0), (4.75, 1.6), (4.65, 2.6), (4.3, 3.3), (3.6, 3.65), (0.0, 3.65)]
PAN_HEAD_SOCKET_AF_MM = 4.0


def pan_head(top: PinSimTop, u, v):
    """Pan head screw sitting on the PinSim top at (u, v): the head turned from its profile, a hex socket."""
    bm = bmesh.new()
    profile = [bm.verts.new((r * MM, 0, z * MM)) for r, z in PAN_HEAD_PROFILE]
    edges = [bm.edges.new(pair) for pair in zip(profile, profile[1:])]
    bmesh.ops.spin(bm, geom=profile + edges, axis=(0, 0, 1), cent=(0, 0, 0), angle=2 * math.pi, steps=48,
                   use_merge=True)
    bmesh.ops.contextual_create(bm, geom=[v_ for v_ in bm.verts if abs(v_.co.z) < 1e-9])  # the underside
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("pan head")
    bm.to_mesh(me)
    ob = bpy.data.objects.new("pan head", me)
    scene.collection.objects.link(ob)
    ob.location = top.point(u, v) * MM
    ob.rotation_euler = top.rotation
    me.materials.append(STEEL)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.select_all(action="DESELECT")
    ob.select_set(True)
    bpy.ops.object.shade_auto_smooth(angle=math.radians(40))
    socket_depth = 2.0
    top.disc(u, v, PAN_HEAD_SOCKET_AF_MM / math.sqrt(3), PAN_HEAD_PROFILE[-1][1] + 0.03 - socket_depth,
             socket_depth, VOID, vertices=6)


STICK_UV = (241.3, 79.8)
STICK_SCREWS_DUV = (20.0, 41.25)
BUTTON_UVS = [(96.3, 79.8), (146.3, 79.8), (336.3, 61.8), (336.3, 97.8), (367.6, 79.8), (367.6, 115.8),
              (403.6, 79.8), (403.6, 115.8)]
FLIPPER_YZ = (-157.2 + 95.25, 37.84)


def add_pinsim_controls(top: PinSimTop):
    for u, v in BUTTON_UVS:  # 30 mm arcade buttons
        top.disc(u, v, 16.5, 0, 2.5, BTN_RING)
        top.disc(u, v, 12.0, 2.5, 4.0, BTN_CAP)
    su, sv = STICK_UV
    top.disc(su, sv, 12.5, -5.0, 0.2, BLACK)  # dark inside the stick hole
    du, dv = STICK_SCREWS_DUV
    for a in (-1, 1):
        for b in (-1, 1):
            pan_head(top, su + a * du, sv + b * dv)  # the stick plate's screws
    top.disc(su, sv, 4.0, 0, 32, STEEL)  # shaft
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64, ring_count=32, radius=17.5 * MM,
                                         location=top.point(su, sv, 32 + 14) * MM)
    bpy.context.object.data.materials.append(BALL)
    bpy.ops.object.shade_smooth()
    y, z = FLIPPER_YZ
    for x, nx in ((0.0, -1.0), (CAB_W_MM, 1.0)):  # flipper buttons, caps outside the side panels
        for r, z0, h, mat in ((16.5, 0, 2.5, BTN_RING), (12.0, 2.5, 4.0, BTN_CAP)):
            cylinder((x + nx * (z0 + h / 2), y, z), (0, math.radians(90), 0), r, h, mat)


# ----------------------------------------------------------------------------- screen unit details
U4_N = Vector((0, -math.cos(math.radians(20)), math.sin(math.radians(20))))
U4_UP = Vector((0, math.sin(math.radians(20)), math.cos(math.radians(20))))
U4_ROTATION = (math.radians(70), 0, 0)  # local Z -> U4_N, local Y -> U4_UP
CUP_SCREWS_YZ = [(37, 34), (123, 34), (37, 101), (123, 101)]  # P10, through U1 / U2 (build-b-parts.md)
P3_V_MM = 27.5
KNOB_U_MM, JACK_U_MM, USB_U_MM = 38.0, 68.5, 90.5
KNOB_POINTER_Z_MM = 14.4  # P12's second filament, in its print pose
P3_RECESS_MM = 0.6  # P3's face graphics: the second filament shows through


def u4_point(u, v):
    """U4's outer surface at screen-face coordinates (u across, v up the face from its bottom edge), mm."""
    return Vector((u, 0, 98.3)) + U4_UP * v


def on_u4(ob, u, v, lift):
    ob.rotation_euler = U4_ROTATION
    ob.location = (u4_point(u, v) + U4_N * lift) * MM


def box_on_u4(u, v, w, h, top, depth, mat=None):
    """Box on P3's face: w across, h up the face, its top `top` mm out from U4's surface, `depth` mm deep."""
    bpy.ops.mesh.primitive_cube_add(size=1)
    ob = bpy.context.object
    ob.scale = (w * MM, h * MM, depth * MM)
    on_u4(ob, u, v, top - depth / 2)
    if mat:
        ob.data.materials.append(mat)
    return ob


def cut(ob, cutter):
    """ob minus cutter (deleted), applied."""
    mod = ob.modifiers.new("cut", "BOOLEAN")
    mod.operation = "DIFFERENCE"
    mod.object = cutter
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.modifier_apply(modifier=mod.name)
    bpy.data.objects.remove(cutter)


USB_FRAME_MM = (28.0, 18.8, 2.5)  # snap-in USB 3.0 socket's face frame (measured)
USB_PORT_MM = (13.2, 5.8)  # USB-A receptacle opening
USB_PORT_DEPTH_MM = 9.0


def add_usb_socket(u, v, face):
    """The snap-in USB 3.0 socket on P3 (`face`: P3's face, mm out from U4): a rounded frame, the steel receptacle
    shell seen through the port, and its blue tongue (upper half of the port, set back)."""
    fw, fh, ft = USB_FRAME_MM
    pw, ph = USB_PORT_MM
    frame = box_on_u4(u, v, fw, fh, face + ft, ft, BLACK)
    bpy.context.view_layer.objects.active = frame
    bpy.ops.object.select_all(action="DESELECT")
    frame.select_set(True)
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)  # the bevel width is in mesh units
    bevel = frame.modifiers.new("round", "BEVEL")
    bevel.width = 1.0 * MM
    bevel.segments = 4
    bpy.context.view_layer.objects.active = frame
    bpy.ops.object.modifier_apply(modifier=bevel.name)
    cut(frame, box_on_u4(u, v, pw, ph, face + ft + 1, ft + 2))
    shell = box_on_u4(u, v, pw, ph, face + ft - 0.3, USB_PORT_DEPTH_MM, STEEL)
    cut(shell, box_on_u4(u, v, pw - 0.6, ph - 0.6, face + ft, USB_PORT_DEPTH_MM - 0.5))
    box_on_u4(u, v + ph / 2 - 0.3 - 1.0, 11.0, 2.0, face + ft - 1.0, USB_PORT_DEPTH_MM - 1.5, USB_BLUE)
    box_on_u4(u, v, pw - 0.6, ph - 0.6, face + ft - USB_PORT_DEPTH_MM + 0.6, 0.1, VOID)


def add_cup_screws():
    """P10 cups: 4 M3 countersunk hex-socket screws, flush, from outside each side panel."""
    for x, nx in ((0.0, -1.0), (CAB_W_MM, 1.0)):
        for y, z in CUP_SCREWS_YZ:
            countersunk_m3((x, y, z), (nx, 0, 0))


def add_front_io():
    """P3's second filament, P12 on the pot, the 3.5 mm jack and the snap-in USB 3.0 socket."""
    p3 = next(o for o in scene.objects if o.name.startswith("P3_front_io_plate"))
    face = max((p3.matrix_world @ v.co).dot(U4_N) for v in p3.data.vertices) / MM
    p3.data.materials.append(WHITE)
    for poly in p3.data.polygons:
        depth = face - (p3.matrix_world @ poly.center).dot(U4_N) / MM
        if poly.normal.dot(U4_N) > 0.9 and abs(depth - P3_RECESS_MM) < 0.3:
            poly.material_index = 1
    lift = face - u4_point(0, 0).dot(U4_N)
    bpy.ops.wm.stl_import(filepath=str(EXPORTS / "P12_volume_knob_print.stl"))  # underside on the bed
    knob = bpy.context.selected_objects[0]
    me = knob.data
    xs, ys = [v.co.x for v in me.vertices], [v.co.y for v in me.vertices]
    cx, cy = (min(xs) + max(xs)) / 2, (min(ys) + max(ys)) / 2
    for v in me.vertices:
        v.co.x -= cx
        v.co.y -= cy
    me.materials.append(ASA)
    me.materials.append(WHITE)
    for poly in me.polygons:
        poly.material_index = 1 if poly.center.z > KNOB_POINTER_Z_MM else 0
    knob.scale = (MM, MM, MM)
    on_u4(knob, KNOB_U_MM, P3_V_MM, lift + 1.0)  # its underside 1 mm off P3
    bpy.ops.object.shade_auto_smooth(angle=math.radians(30))
    for r, h, mat, vertices in ((4.6, 1.6, STEEL, 6), (3.0, 1.8, STEEL, 32), (1.8, 1.9, BLACK, 32)):  # jack nut
        ob = cylinder((0, 0, 0), (0, 0, 0), r, h, mat, vertices)
        on_u4(ob, JACK_U_MM, P3_V_MM, lift + h / 2)
    add_usb_socket(USB_U_MM, P3_V_MM, lift)


def add_lcd():
    """The splash screen, emissive, just behind U4's screen opening."""
    centre = Vector((241.3, 32.5, 187.55)) - U4_N * 6
    bpy.ops.mesh.primitive_plane_add(size=1, location=centre * MM, rotation=U4_ROTATION)
    lcd = bpy.context.object
    lcd.scale = (230 * MM, 130 * MM, 1)
    m = bpy.data.materials.new("lcd")
    m.use_nodes = True
    n = m.node_tree.nodes
    b = n["Principled BSDF"]
    b.inputs["Base Color"].default_value = (0.005, 0.005, 0.006, 1)
    b.inputs["Roughness"].default_value = 0.08
    b.inputs["Specular IOR Level"].default_value = 0.15  # the splash stays readable under the lights
    tex = n.new("ShaderNodeTexImage")
    tex.image = bpy.data.images.load(str(SCREEN_IMG))
    m.node_tree.links.new(tex.outputs["Color"], b.inputs["Emission Color"])
    b.inputs["Emission Strength"].default_value = 2.0
    lcd.data.materials.append(m)


# ----------------------------------------------------------------------------- wiring and small parts
def basis(axes, origin_mm):
    """Transform from a frame of three axes (columns), its origin in mm."""
    m = Matrix([Vector(a) for a in axes]).transposed().to_4x4()
    m.translation = Vector(origin_mm) * MM
    return m


def lying_on(axis, base_mm):
    """Frame with Z along `axis` from `base_mm`."""
    m = Vector((0, 0, 1)).rotation_difference(Vector(axis)).to_matrix().to_4x4()
    m.translation = Vector(base_mm) * MM
    return m


def add_box(b: wiring.Box):
    bpy.ops.mesh.primitive_cube_add(size=1)
    ob = bpy.context.object
    for v in ob.data.vertices:
        v.co = [c * s * MM for c, s in zip(v.co, b.size)]
    ob.matrix_world = basis(b.axes, b.centre)
    bevel = ob.modifiers.new("round", "BEVEL")
    bevel.width = min(b.bevel, min(b.size) * 0.3) * MM
    bevel.segments = 3
    ob.data.materials.append(WIRING[b.material])
    bpy.ops.object.shade_auto_smooth(angle=math.radians(40))


def add_rod(r: wiring.Rod):
    ob = cylinder((0, 0, 0), (0, 0, 0), r.radius, r.length, WIRING[r.material], 48)
    ob.matrix_world = lying_on(r.axis, r.base) @ Matrix.Translation((0, 0, r.length / 2 * MM))


def add_cable(c: wiring.Cable):
    curve = bpy.data.curves.new(c.name, "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = c.radius * MM
    curve.bevel_resolution = 6
    curve.use_fill_caps = True
    points = wiring.smooth(c.points)
    spline = curve.splines.new("POLY")
    spline.points.add(len(points) - 1)
    for point, p in zip(spline.points, points):
        point.co = (*(v * MM for v in p), 1)
    spline.use_smooth = True
    curve.materials.append(WIRING[c.material])
    scene.collection.objects.link(bpy.data.objects.new(c.name, curve))


BUTTON_HEAD_PROFILE = [(2.85, 0.0), (2.85, 0.3), (2.4, 1.2), (1.5, 1.6), (0.0, 1.65)]  # ISO 7380 M3: (radius, height)


def button_head_mesh():
    bm = bmesh.new()
    profile = [bm.verts.new((r * MM, 0, z * MM)) for r, z in BUTTON_HEAD_PROFILE]
    edges = [bm.edges.new(pair) for pair in zip(profile, profile[1:])]
    bmesh.ops.spin(bm, geom=profile + edges, axis=(0, 0, 1), cent=(0, 0, 0), angle=2 * math.pi, steps=32,
                   use_merge=True)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    me = bpy.data.meshes.new("button head")
    bm.to_mesh(me)
    me.materials.append(BLACK_OXIDE)
    return me


def add_button_head(screw: wiring.ButtonHead, me):
    ob = bpy.data.objects.new("button head", me)
    scene.collection.objects.link(ob)
    ob.matrix_world = lying_on(screw.axis, screw.base)
    socket = cylinder((0, 0, 0), (0, 0, 0), M3_HEX_AF_MM / math.sqrt(3), 1.0, VOID, 6)
    socket.matrix_world = lying_on(screw.axis, screw.base) @ Matrix.Translation((0, 0, 1.18 * MM))


def add_reader_antenna():
    """The antenna's loops printed on the NFC reader's front."""
    x0, x1, z0, z1 = 222.0, 260.0, 225.5, 259.3
    for i in range(4):
        inset, r = 1.1 * i, 5.0
        corners = [(x1 - inset, z1 - inset, 0), (x0 + inset, z1 - inset, 90), (x0 + inset, z0 + inset, 180),
                   (x1 - inset, z0 + inset, 270)]
        loop = []
        for x, z, start in corners:
            sx, sz = (1 if x > 240 else -1), (1 if z > 242 else -1)
            loop += [(x - sx * r + r * math.cos(math.radians(start + a)), 125.12,
                      z - sz * r + r * math.sin(math.radians(start + a))) for a in range(0, 91, 15)]
        curve = bpy.data.curves.new("antenna", "CURVE")
        curve.dimensions = "3D"
        curve.bevel_depth = 0.2 * MM
        spline = curve.splines.new("POLY")
        spline.points.add(len(loop) - 1)
        for point, p in zip(spline.points, loop):
            point.co = (*(v * MM for v in p), 1)
        spline.use_cyclic_u = True
        curve.materials.append(WIRING["white plastic"])
        scene.collection.objects.link(bpy.data.objects.new("antenna", curve))


def add_wiring():
    head = button_head_mesh()
    for part in [*wiring.fittings(), *wiring.screws()]:
        match part:
            case wiring.Box():
                add_box(part)
            case wiring.Rod():
                add_rod(part)
            case wiring.ButtonHead():
                add_button_head(part, head)
    for cable in wiring.cables():
        add_cable(cable)
    add_reader_antenna()


# ----------------------------------------------------------------------------- PinSim engraving
COIN_PLATE_MM = (34.0, 38.0)  # on the PinSim's front, below the stick (from the user's photos)
COIN_PLATE_CENTRE = (241.3, 32.0)  # X, Z


def add_coin_engraving():
    """The "25c, insert coin to play" plate engraved on the PinSim's front."""
    y = -157.2 - 0.03
    cx, cz = COIN_PLATE_CENTRE
    w, h = COIN_PLATE_MM
    line = 2.0

    def bar(x, z, bw, bh):
        bpy.ops.mesh.primitive_cube_add(size=1, location=Vector((x, y, z)) * MM)
        bpy.context.object.scale = (bw * MM, 0.05 * MM, bh * MM)
        bpy.context.object.data.materials.append(CHAR)

    def text(body, x, z, size, squeeze=1.0):
        curve = bpy.data.curves.new("coin text", "FONT")
        curve.body = body
        curve.font = bpy.data.fonts.load("/usr/share/fonts/liberation/LiberationSans-Bold.ttf", check_existing=True)
        curve.size = size * MM
        curve.align_x = "CENTER"
        curve.align_y = "CENTER"
        curve.extrude = 0.02 * MM
        curve.offset = 0.08 * MM  # engraving burns the strokes wider
        curve.materials.append(CHAR)
        ob = bpy.data.objects.new("coin text", curve)
        scene.collection.objects.link(ob)
        ob.location = Vector((x, y, z)) * MM
        ob.rotation_euler = (math.radians(90), 0, 0)
        ob.scale.x = squeeze

    for dz in (-1, 1):
        bar(cx, cz + dz * (h - line) / 2, w, line)
    for dx in (-1, 1):
        bar(cx + dx * (w - line) / 2, cz, line, h)
    bar(cx - w / 2 + 7.6, cz, 2.4, h)  # beside the slot
    middle = cx + 3.6
    text("25", middle - 2.9, cz + 10.2, 23.0, 0.85)
    text("¢", middle + 8.1, cz + 13.0, 12.5, 0.9)
    bar(middle, cz + 3.0, 19.5, 0.5)
    for body, dz in (("INSERT", -1.2), ("COIN TO", -7.0), ("PLAY", -12.8)):
        text(body, middle, cz + dz, 7.8, 0.88)


# ----------------------------------------------------------------------------- scene
SHOTS = {  # azimuth (0 = from the front, -Y; positive toward +X), elevation, distance mm, target mm, lens mm
    "front": (-28, 20, 1300, (241, -20, 112), 50),
    "player": (0, 34, 1080, (241, -20, 118), 45),
    "side": (-78, 14, 1350, (241, -10, 128), 60),
    "inside": (150, 15, 1150, (241, 70, 130), 58),
    "full": (-35, 24, 1250, (241, -10, 130), 50),
    "full_left": (-70, 18, 1250, (241, 0, 130), 50),
    "full_high": (25, 50, 1400, (241, -10, 120), 50),
    "full_slot": (-20, 38, 620, (241, 100, 250), 60),
    "full_io": (-10, 12, 330, (64, 6, 124), 60),
    "full_stick": (-25, 40, 420, (241, -80, 90), 60),
    "cart_front": (-30, 22, 620, (0, -10, 48), 85),
    "cart_back": (150, 22, 620, (0, -10, 48), 85),
}
HIDDEN = {"inside": ("U7",)}  # name prefixes
manifest = json.loads((MESH_DIR / "manifest.json").read_text())
is_console = not SHOT.startswith("cart")
for e in manifest["meshes"]:
    path = MESH_DIR / e["file"]
    if not is_console:
        if e["role"] == "cart_model":
            ob = load(path, PINK)
            ob.rotation_euler = (math.radians(90), 0, 0)  # model axes (y up, front at +z) -> upright, front to -Y
            ob.location = (-CART_W_MM / 2 * MM, 0, 0)
            for x, y in manifest["cart_screws_xy"]:  # P16b's 4 screws, flush with the back (world Y 0, facing +Y)
                countersunk_m3((x - CART_W_MM / 2, 0, y), (0, 1, 0))
        continue
    if e["role"] == "cart_model" or e["name"].startswith(HIDDEN.get(SHOT, ("-",))):
        continue
    mat = CHAR if e["role"] == "mark" else material_for(e["name"])
    load(path, mat)
if is_console:
    for name, mat in EXPORTED_PARTS:
        load(EXPORTS / f"{name}.stl", mat)
    load(EXPORTS / "P10_handhold_cup.stl", PURPLE, mirror_x=True)  # the right cup: same part, turned
    add_pinsim_controls(PinSimTop(manifest["pinsim_top"]))
    add_cup_screws()
    add_front_io()
    add_lcd()
    add_wiring()
    add_coin_engraving()

bpy.ops.mesh.primitive_plane_add(size=8, location=(0.24, 0, -0.0051 if is_console else 0))
bpy.context.object.data.materials.append(principled("floor", (70, 72, 78), 0.35))
world = bpy.data.worlds.new("world")
scene.world = world
world.use_nodes = True
bg = world.node_tree.nodes["Background"]
bg.inputs["Color"].default_value = (*srgb((150, 160, 180)), 1)
bg.inputs["Strength"].default_value = 0.25

az, el, dist, target, lens = SHOTS[SHOT]
target = Vector(target) * MM


def direction(azim, elev):
    a, e = math.radians(azim), math.radians(elev)
    return Vector((math.sin(a) * math.cos(e), -math.cos(a) * math.cos(e), math.sin(e)))


def light(name, energy, size, azim, elev, d):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = energy * (d / 2.0) ** 2
    data.size = size * d / 2.0
    ob = bpy.data.objects.new(name, data)
    scene.collection.objects.link(ob)
    v = direction(azim, elev)
    ob.location = target + v * d
    ob.rotation_euler = (-v).to_track_quat("-Z", "Y").to_euler()


light_dist = 2.0 if is_console else 0.6
light("key", 420, 1.2, az - 55, 50, light_dist)
light("fill", 110, 2.0, az + 70, 25, light_dist * 1.1)
light("rim", 380, 0.8, az + 180, 35, light_dist * 0.9)
if SHOT == "inside":  # into the open back
    light("inside", 90, 0.9, az, 12, light_dist * 0.8)

cam_data = bpy.data.cameras.new("cam")
cam_data.lens = lens
cam_data.clip_start = 0.01
cam = bpy.data.objects.new("cam", cam_data)
scene.collection.objects.link(cam)
view = direction(az, el)
cam.location = target + view * dist * MM
cam.rotation_euler = (-view).to_track_quat("-Z", "Y").to_euler()
scene.camera = cam

prefs = bpy.context.preferences.addons["cycles"].preferences
prefs.compute_device_type = "OPTIX"
prefs.get_devices()
for d in prefs.devices:
    d.use = True
scene.render.engine = "CYCLES"
scene.cycles.device = "GPU" if any(d.type == "OPTIX" for d in prefs.devices) else "CPU"
scene.cycles.samples = SAMPLES
scene.cycles.use_denoising = True
scene.render.resolution_x, scene.render.resolution_y = 1800, 1200
scene.view_settings.view_transform = "AgX"
scene.view_settings.look = "AgX - Punchy"
scene.render.filepath = OUT
bpy.ops.render.render(write_still=True)
