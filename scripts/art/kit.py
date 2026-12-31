"""Shapes, colours, light and camera for the pictures of the categories (see scenes.py).

Everything faces the camera along -Y, with Z up, and is about two units across: the
camera moves until the whole of it fits.
"""

import math
from math import cos, pi, radians, sin

import bpy
from mathutils import Vector
from shapely.geometry import Polygon

COLOURS = {
    "white": "FFFFFF",
    "cream": "FFF3DC",
    "grey": "B9C2D0",
    "steel": "8792A6",
    "navy": "27325A",
    "ink": "171C33",
    "red": "F0413E",
    "coral": "FF6F5B",
    "orange": "FF8A24",
    "yellow": "FFC21F",
    "gold": "FFB000",
    "green": "2FBF66",
    "leaf": "7BD63C",
    "teal": "12B8A6",
    "sky": "4FC3FF",
    "blue": "2F7BFF",
    "violet": "7A54F5",
    "purple": "A345E6",
    "pink": "FF6FA8",
    "rose": "FFB3CB",
    "brown": "8A4B26",
    "bun": "F2A23F",
    "tan": "E3B983",
}


def _linear(channel):
    return channel / 12.92 if channel <= 0.04045 else ((channel + 0.055) / 1.055) ** 2.4


def mat(name, rough=0.36, alpha=1.0, metal=0.0, glow=0.0):
    """A soft plastic of this colour, made once."""
    key = f"{name}-{rough}-{alpha}-{metal}-{glow}"
    if key in bpy.data.materials:
        return bpy.data.materials[key]
    code = COLOURS.get(name, name)
    rgb = [_linear(int(code[i : i + 2], 16) / 255) for i in (0, 2, 4)]
    made = bpy.data.materials.new(key)
    made.use_nodes = True
    shader = made.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*rgb, 1)
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Metallic"].default_value = metal
    shader.inputs["Alpha"].default_value = alpha
    shader.inputs["Coat Weight"].default_value = 0.25
    shader.inputs["Coat Roughness"].default_value = 0.2
    if glow:
        shader.inputs["Emission Color"].default_value = (*rgb, 1)
        shader.inputs["Emission Strength"].default_value = glow
    return made


def _add(obj, colour, loc, rot):
    bpy.context.scene.collection.objects.link(obj) if obj.name not in bpy.context.scene.collection.objects else None
    if colour is not None:
        obj.data.materials.append(colour if isinstance(colour, bpy.types.Material) else mat(colour))
    obj.location = loc
    obj.rotation_euler = [radians(a) for a in rot]
    return obj


def _mesh(verts, faces, colour, loc=(0, 0, 0), rot=(0, 0, 0), sharp=40):
    data = bpy.data.meshes.new("shape")
    data.from_pydata(verts, [], faces)
    data.validate()
    for face in data.polygons:
        face.use_smooth = True
    if sharp:
        data.set_sharp_from_angle(angle=radians(sharp))
    return _add(bpy.data.objects.new("shape", data), colour, loc, rot)


def _rounded(obj, bevel, steps=6):
    if bevel:
        mod = obj.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = steps
        mod.limit_method = "ANGLE"
        mod.angle_limit = radians(35)
        obj.modifiers.new("normals", "WEIGHTED_NORMAL")
    return obj


def box(size, loc=(0, 0, 0), bevel=0.08, colour="white", rot=(0, 0, 0)):
    x, y, z = (s / 2 for s in size)
    verts = [(sx * x, sy * y, sz * z) for sx in (-1, 1) for sy in (-1, 1) for sz in (-1, 1)]
    faces = [(0, 1, 3, 2), (4, 6, 7, 5), (0, 4, 5, 1), (2, 3, 7, 6), (0, 2, 6, 4), (1, 5, 7, 3)]
    made = _mesh(verts, faces, colour, loc, rot, sharp=0)
    return _rounded(made, min(bevel, min(size) / 2 * 0.98))


def lathe(profile, colour, loc=(0, 0, 0), rot=(0, 0, 0), around=72, stripes=None, sharp=40, smooth=0):
    """A shape turned about the upright axis, from (radius, height) pairs. `stripes` is a
    list of colours to go round it, as (how many, colours)."""
    if smooth:
        profile = spline(profile, smooth)
    verts, faces = [], []
    for r, z in profile:
        for i in range(around):
            a = 2 * pi * i / around
            verts.append((max(r, 1e-4) * cos(a), max(r, 1e-4) * sin(a), z))
    for ring in range(len(profile) - 1):
        for i in range(around):
            j = (i + 1) % around
            faces.append((ring * around + i, ring * around + j, (ring + 1) * around + j, (ring + 1) * around + i))
    faces.append(tuple(reversed(range(around))))
    faces.append(tuple(range((len(profile) - 1) * around, len(profile) * around)))
    made = _mesh(verts, faces, None if stripes else colour, loc, rot, sharp)
    if stripes:
        many, colours = stripes
        for c in colours:
            made.data.materials.append(mat(c))
        for face in made.data.polygons:
            if len(face.vertices) == 4:
                face.material_index = int((face.index % around) * many / around) % len(colours)
    return made


def cyl(r, h, loc=(0, 0, 0), bevel=0.04, colour="white", rot=(0, 0, 0), around=72):
    """A disc or a rod, standing up (turn it by 90 about X to face the camera)."""
    b = min(bevel, r * 0.98, h / 2 * 0.98)
    arc = [(r - b + b * sin(a), b * cos(a)) for a in [pi / 2 * k / 6 for k in range(7)]]
    top = [(x, h / 2 - b + y) for x, y in reversed(arc)]
    bottom = [(x, -h / 2 + b - y) for x, y in arc]
    return lathe([(0, -h / 2), *bottom, *top, (0, h / 2)], colour, loc, rot, around, sharp=0 if around > 12 else 30)


def disc(r, h, loc=(0, 0, 0), bevel=0.04, colour="white", rot=(0, 0, 0)):
    """The same, facing the camera."""
    return cyl(r, h, loc, bevel, colour, (90 + rot[0], rot[1], rot[2]))


def ball(r, loc=(0, 0, 0), colour="white", scale=(1, 1, 1), rot=(0, 0, 0)):
    n = 24
    made = lathe([(r * sin(pi * k / n), -r * cos(pi * k / n)) for k in range(n + 1)], colour, loc, rot, 48, sharp=0)
    made.scale = scale
    return made


def ring(r, thick, loc=(0, 0, 0), colour="white", rot=(90, 0, 0), scale=(1, 1, 1)):
    n = 16
    verts, faces, around = [], [], 72
    for i in range(around):
        a = 2 * pi * i / around
        for k in range(n):
            t = 2 * pi * k / n
            verts.append(((r + thick * cos(t)) * cos(a), (r + thick * cos(t)) * sin(a), thick * sin(t)))
    for i in range(around):
        for k in range(n):
            a, b = i * n + k, i * n + (k + 1) % n
            c, d = ((i + 1) % around) * n + (k + 1) % n, ((i + 1) % around) * n + k
            faces.append((a, d, c, b))
    made = _mesh(verts, faces, colour, loc, rot, sharp=0)
    made.scale = scale
    return made


def spline(points, steps=8, closed=False):
    """A smooth line through these points."""
    pts = [tuple(p) for p in points]
    n = len(pts)
    out = []
    last = n if closed else n - 1
    for i in range(last):
        p1, p2 = pts[i], pts[(i + 1) % n]
        p0 = pts[(i - 1) % n] if closed or i > 0 else p1
        p3 = pts[(i + 2) % n] if closed or i + 2 < n else p2
        for k in range(steps):
            t = k / steps
            out.append(
                tuple(
                    0.5
                    * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3)
                    for a, b, c, d in zip(p0, p1, p2, p3)
                )
            )
    if not closed:
        out.append(pts[-1])
    return out


def tube(points, r, colour="white", loc=(0, 0, 0), rot=(0, 0, 0), closed=False, smooth=8):
    """A round line through these points (x, z) or (x, y, z), with round ends."""
    pts = [(p[0], 0, p[1]) if len(p) == 2 else p for p in points]
    if smooth:
        pts = spline(pts, smooth, closed)
    curve = bpy.data.curves.new("line", "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = r
    curve.bevel_resolution = 6
    curve.use_fill_caps = True
    line = curve.splines.new("POLY")
    line.points.add(len(pts) - 1)
    for p, at in zip(line.points, pts):
        p.co = (*at, 1)
    line.use_cyclic_u = closed
    line.use_smooth = True
    holder = bpy.data.objects.new("line", None)
    _add_empty(holder, loc, rot)
    made = _add(bpy.data.objects.new("line", curve), colour, (0, 0, 0), (0, 0, 0))
    made.parent = holder
    if not closed:
        for end in (pts[0], pts[-1]):
            ball(r, end, colour).parent = holder
    return holder


def _add_empty(holder, loc, rot):
    bpy.context.scene.collection.objects.link(holder)
    holder.location = loc
    holder.rotation_euler = [radians(a) for a in rot]


def corners(points, r, steps=6):
    """The same outline with its corners rounded."""
    out, n = [], len(points)
    for i in range(n):
        p, a, b = Vector(points[i]), Vector(points[i - 1]), Vector(points[(i + 1) % n])
        cut = min(r, (a - p).length / 2.02, (b - p).length / 2.02)
        start, end = p + (a - p).normalized() * cut, p + (b - p).normalized() * cut
        for k in range(steps + 1):
            t = k / steps
            out.append(tuple(start * (1 - t) ** 2 + p * 2 * t * (1 - t) + end * t * t))
    return out


def _blunt(points, holes, r):
    """The outline with no corner tighter than `r`, inwards or outwards: the rounded edge
    is drawn inside the outline, and at a sharper corner it comes out as a spike."""
    shape = Polygon(points, holes).buffer(0)
    shape = shape.buffer(-r).buffer(2 * r).buffer(-r).simplify(0.0012)
    if shape.geom_type == "MultiPolygon":
        shape = max(shape.geoms, key=lambda part: part.area)
    return list(shape.exterior.coords)[:-1], [list(hole.coords)[:-1] for hole in shape.interiors]


def cut(points, depth, colour="white", loc=(0, 0, 0), rot=(0, 0, 0), bevel=0.05, holes=()):
    """An outline (x, z) given thickness, facing the camera, its edges rounded."""
    curve = bpy.data.curves.new("cut", "CURVE")
    curve.dimensions = "2D"
    curve.fill_mode = "BOTH"
    bevel = min(bevel, depth / 2 * 0.98)
    points, holes = _blunt(points, holes, bevel * 1.15)
    curve.extrude = depth / 2 - bevel
    curve.bevel_depth = bevel
    curve.bevel_resolution = 5
    curve.offset = -bevel
    for outline in (points, *holes):
        line = curve.splines.new("POLY")
        line.points.add(len(outline) - 1)
        for p, (x, y) in zip(line.points, outline):
            p.co = (x, y, 0, 1)
        line.use_cyclic_u = True
        line.use_smooth = False
    return _add(bpy.data.objects.new("cut", curve), colour, loc, (90 + rot[0], rot[1], rot[2]))


def circle(r, n=64, at=(0, 0), start=0, end=360):
    whole = abs(end - start) >= 360
    count = n if whole else n + 1
    return [
        (at[0] + r * cos(radians(start + (end - start) * i / n)), at[1] + r * sin(radians(start + (end - start) * i / n)))
        for i in range(count)
    ]


def plate(w, h, r=0.12, at=(0, 0)):
    """A rectangle's outline with round corners."""
    x, z = w / 2, h / 2
    return corners([(at[0] - x, at[1] - z), (at[0] + x, at[1] - z), (at[0] + x, at[1] + z), (at[0] - x, at[1] + z)], r)


def star(r, inner, n=5, soft=0.06, turn=90):
    pts = [
        ((r if i % 2 == 0 else inner) * cos(radians(turn + 180 * i / n)), (r if i % 2 == 0 else inner) * sin(radians(turn + 180 * i / n)))
        for i in range(2 * n)
    ]
    return corners(pts, soft)


def sparkle(r):
    pts = []
    for i in range(96):
        a = 2 * pi * i / 96
        c, s = cos(a), sin(a)
        pts.append((r * math.copysign(abs(c) ** 3, c), r * math.copysign(abs(s) ** 3, s)))
    return pts


def heart(r):
    pts = []
    for i in range(80):
        a = 2 * pi * i / 80
        x = 16 * sin(a) ** 3
        y = 13 * cos(a) - 5 * cos(2 * a) - 2 * cos(3 * a) - cos(4 * a)
        pts.append((x * r / 17, (y + 2) * r / 17))
    return pts


def cloud(loc=(0, 0, 0), size=1.0, colour="white"):
    parts = [(-0.55, -0.08, 0.32), (-0.18, 0.14, 0.44), (0.3, 0.06, 0.38), (0.62, -0.12, 0.27), (0.05, -0.15, 0.32)]
    return group([ball(r, (x, 0, z), colour, (1, 0.85, 1)) for x, z, r in parts], loc=loc, scale=size)


def group(parts, loc=(0, 0, 0), rot=(0, 0, 0), scale=1.0):
    holder = bpy.data.objects.new("group", None)
    _add_empty(holder, loc, rot)
    holder.scale = (scale,) * 3
    for part in parts:
        part.parent = holder
    return holder


def _light(kind, loc, size, power, colour=(1, 1, 1)):
    data = bpy.data.lights.new("light", kind)
    data.energy = power
    data.color = colour
    data.size = size
    lamp = bpy.data.objects.new("light", data)
    bpy.context.scene.collection.objects.link(lamp)
    lamp.location = loc
    lamp.rotation_euler = (-Vector(loc)).to_track_quat("-Z", "Y").to_euler()


def fresh(size, samples):
    """An empty stage: soft light from the upper left, a rim of light behind, no background."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.cycles.denoiser = "OPENIMAGEDENOISE"
    scene.cycles.max_bounces = 6
    scene.cycles.seed = 7
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = size
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Khronos PBR Neutral"
    world = bpy.data.worlds.new("world")
    scene.world = world
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.86, 0.9, 1.0, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.62
    _light("AREA", (-4.5, -5.5, 6.5), 4.0, 620, (1, 0.97, 0.92))
    _light("AREA", (5.5, -4.0, 1.5), 4.0, 130, (0.85, 0.92, 1))
    _light("AREA", (2.5, 5.0, 4.5), 3.0, 420)


def take(path, turn=-24, above=16):
    """The picture: everything on the stage, from the front and a little to one side."""
    scene = bpy.context.scene
    data = bpy.data.cameras.new("camera")
    data.lens = 85
    camera = bpy.data.objects.new("camera", data)
    scene.collection.objects.link(camera)
    scene.camera = camera
    a, e = radians(turn), radians(above)
    away = Vector((sin(a) * cos(e), -cos(a) * cos(e), sin(e)))
    camera.rotation_euler = (-away).to_track_quat("-Z", "Y").to_euler()
    camera.location = away * 12
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    seen = []
    for obj in scene.objects:
        if obj.type not in ("MESH", "CURVE"):
            continue
        shape = obj.evaluated_get(graph)
        made = shape.to_mesh()
        for v in made.vertices:
            seen.extend(shape.matrix_world @ v.co)
        shape.to_mesh_clear()
    where, _ = camera.camera_fit_coords(graph, seen)
    camera.location = where + away * 0.35
    scene.render.filepath = path
    bpy.ops.render.render(write_still=True)
