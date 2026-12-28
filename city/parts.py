"""Models everything the city is built from, in Blender, and writes it to windows/ui/city-parts.js.
Run it with a Python that has Blender in it:  pip install bpy pillow  and then  python parts.py [folder for a look at the parts]
One unit is one lot. Every part stands on the ground at 0,0 and looks to -y. All parts share one material in the page: each corner
carries its colour, and how rough, how metallic, which relief, how much of it takes the colour of the house, and whether it shines or moves."""
import base64, io, json, math, pathlib, random, sys
import bpy, bmesh, numpy
from mathutils import Matrix, Vector, noise
from PIL import Image

here = pathlib.Path(__file__).resolve().parent
RELIEF = ["none", "plaster", "tiles", "paving", "grass", "asphalt", "bark"]
# colour, roughness, metalness, relief, share of the house's colour, light: 1 is a window, 2 always shines, 3 shines at night, 4 blinks, 5 blows in the wind, 6 sways
MATTER = {
    "wall": ("#ffffff", .82, 0, "plaster", 1, 0), "trim": ("#e9e4dc", .7, 0, "plaster", .25, 0), "base": ("#8f8a86", .85, 0, "paving", .2, 0),
    "glass": ("#72838f", .06, .92, "none", 0, 1), "frame": ("#2c2f36", .45, .5, "none", 0, 0), "metal": ("#9aa3ad", .35, .9, "none", 0, 0), "steel": ("#5a626c", .42, .85, "none", 0, 0),
    "roof": ("#a04b35", .75, 0, "tiles", 0, 0), "flat": ("#6d6a6c", .92, 0, "asphalt", .12, 0), "leaf": ("#5c7f3a", .85, 0, "grass", 0, 6), "leaf2": ("#7f9a48", .85, 0, "grass", 0, 6), "pine": ("#3b5f42", .88, 0, "grass", 0, 6),
    "land": ("#6d7f5c", .95, 0, "grass", 0, 0), "bark": ("#5d4433", .95, 0, "bark", 0, 0), "wood": ("#9a6b43", .7, 0, "bark", 0, 0), "deck": ("#b98a5c", .72, 0, "bark", 0, 0), "grass": ("#7d9150", .95, 0, "grass", 0, 0), "soil": ("#6b4c36", 1, 0, "grass", 0, 0),
    "crane": ("#f2a71b", .42, .25, "none", 0, 0), "red": ("#d8432f", .5, 0, "none", 0, 0), "cloth": ("#e8604c", .9, 0, "none", 0, 0), "banner": ("#ff5a45", .8, 0, "none", 0, 5), "white": ("#f3f1ec", .55, 0, "none", 0, 0), "dark": ("#17191d", .6, .1, "none", 0, 0),
    "paint": ("#ffffff", .22, .35, "none", 1, 0), "tyre": ("#121214", .95, 0, "none", 0, 0), "lamp": ("#fff0c8", .4, 0, "none", 0, 3), "tail": ("#ff3320", .4, 0, "none", 0, 3), "beacon": ("#ff3b30", .4, 0, "none", 0, 4),
    "skin": ("#e2aa84", .7, 0, "none", 0, 0), "shirt": ("#3f7fd0", .85, 0, "none", 0, 0), "jeans": ("#2f3a55", .9, 0, "none", 0, 0), "water": ("#1f9ec4", .05, .1, "none", 0, 0), "poolside": ("#d9f0f2", .5, 0, "paving", 0, 0),
    "stone": ("#a89f95", .9, 0, "paving", 0, 0), "rock": ("#7d766f", .95, 0, "plaster", 0, 0), "rock2": ("#5f5a57", .95, 0, "plaster", 0, 0), "neon": ("#ffffff", .4, 0, "none", 1, 2),
}
NAMES = list(MATTER)


class Part:
    def __init__(self):
        self.mesh = bmesh.new()

    def put(self, verts, matter, smooth=False):
        faces = {face for vert in verts for face in vert.link_faces}
        for face in faces: face.material_index, face.smooth = NAMES.index(matter), smooth
        return verts

    def box(self, size, at, matter, bevel=0.0, turn=None, taper=1.0):
        """at is the middle of the bottom."""
        verts = bmesh.ops.create_cube(self.mesh, size=1)["verts"]
        for vert in verts:
            if vert.co.z > 0: vert.co.x, vert.co.y = vert.co.x * taper, vert.co.y * taper
            vert.co = Vector((vert.co.x * size[0], vert.co.y * size[1], (vert.co.z + .5) * size[2]))
        if bevel:
            edges = list({edge for vert in verts for edge in vert.link_edges})
            verts = list({vert for vert in bmesh.ops.bevel(self.mesh, geom=edges, offset=bevel, segments=1, affect="EDGES")["verts"]} | {vert for vert in verts if vert.is_valid})
        for vert in verts: vert.co = (turn @ vert.co if turn else vert.co) + Vector(at)
        return self.put(verts, matter)

    def rod(self, start, end, thick, matter, sides=6, thin=None, smooth=True):
        start, end = Vector(start), Vector(end)
        way = end - start
        verts = bmesh.ops.create_cone(self.mesh, cap_ends=True, segments=sides, radius1=thick, radius2=thick if thin is None else thin, depth=way.length)["verts"]
        turn = way.to_track_quat("Z", "Y").to_matrix()
        for vert in verts: vert.co = turn @ vert.co + (start + end) / 2
        self.put(verts, matter, smooth)
        for face in {face for vert in verts for face in vert.link_faces}:
            if len(face.verts) > 4: face.smooth = False
        return verts

    def ball(self, radius, at, matter, level=1, rough=0.0, squash=1.0, seed=0, smooth=True):
        verts = bmesh.ops.create_icosphere(self.mesh, subdivisions=level, radius=radius)["verts"]
        for vert in verts:
            if rough: vert.co *= 1 + rough * noise.noise(vert.co / radius * 1.7 + Vector((seed * 7.3, seed * 1.7, 0)))
            vert.co.z *= squash
            vert.co += Vector(at)
        return self.put(verts, matter, smooth)

    def flat(self, corners, matter):
        face = self.mesh.faces.new([self.mesh.verts.new(corner) for corner in corners])
        face.material_index = NAMES.index(matter)
        return face


def ring(part, w, h, x0, x1, z0, z1, front, back, matter):
    """A wall with a hole in it: its front, and the sides of the hole."""
    outer, inner = [(-w / 2, 0), (w / 2, 0), (w / 2, h), (-w / 2, h)], [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    for at in range(4):
        a, b, c, d = outer[at], outer[(at + 1) % 4], inner[(at + 1) % 4], inner[at]
        part.flat([(a[0], front, a[1]), (b[0], front, b[1]), (c[0], front, c[1]), (d[0], front, d[1])], matter)
        part.flat([(d[0], front, d[1]), (c[0], front, c[1]), (c[0], back, c[1]), (d[0], back, d[1])], matter)


W, H = .16, .17


def bay(part, kind="window"):
    if kind == "shop":
        ring(part, W, H, -.07, .07, .012, .128, -.018, 0, "wall")
        part.flat([(-.07, -.003, .012), (.07, -.003, .012), (.07, -.003, .128), (-.07, -.003, .128)], "glass")
        for x in [-.0695, 0, .0695]: part.box((.004, .008, .116), (x, -.006, .012), "frame")
        part.box((.14, .008, .005), (0, -.006, .012), "frame")
        for at in range(6):
            x0, x1 = -.078 + at * .026, -.078 + (at + 1) * .026
            matter = "cloth" if at % 2 else "white"
            part.flat([(x0, -.066, .118), (x1, -.066, .118), (x1, -.016, .15), (x0, -.016, .15)], matter)
            part.flat([(x0, -.066, .106), (x1, -.066, .106), (x1, -.066, .118), (x0, -.066, .118)], matter)
        return
    if kind == "door":
        ring(part, W, H, -.04, .04, .0, .125, -.018, 0, "wall")
        part.box((.076, .006, .12), (0, -.006, .0), "wood")
        part.flat([(-.026, -.0095, .06), (.026, -.0095, .06), (.026, -.0095, .11), (-.026, -.0095, .11)], "glass")
        part.box((.11, .05, .008), (0, -.04, .132), "trim", .002)
        part.box((.1, .05, .012), (0, -.043, 0), "base", .002)
        part.ball(.006, (.055, -.026, .11), "lamp", 1)
        return
    x, z0, z1 = (.052, .008, .138) if kind == "balcony" else (.045, .042, .14)
    ring(part, W, H, -x, x, z0, z1, -.018, 0, "wall")
    part.flat([(-x, -.003, z0), (x, -.003, z0), (x, -.003, z1), (-x, -.003, z1)], "glass")
    part.box((.0045, .007, z1 - z0), (0, -.006, z0), "frame")
    if kind == "window":
        part.box((.108, .02, .007), (0, -.022, z0 - .007), "trim")
        part.box((.104, .01, .008), (0, -.02, z1), "trim")
    else:
        part.box((.146, .062, .009), (0, -.046, -.004), "trim")
        part.box((.142, .004, .005), (0, -.074, .06), "steel")
        for side in [-1, 1]: part.box((.004, .058, .005), (side * .069, -.047, .06), "steel")
        for at in range(8): part.box((.0028, .0028, .056), (-.069 + at * .138 / 7, -.074, .005), "steel")


def corner(part): part.box((.03, .03, H), (0, 0, 0), "trim")


def block(part, matter): part.box((1, 1, 1), (0, 0, 0), matter)


def coping(part):
    """The edge around a flat roof, one side of it, one unit long."""
    part.box((1, .034, .05), (0, 0, 0), "trim")
    part.box((1, .046, .01), (0, 0, .05), "base")


def gable(part):
    """The roof of a house: one unit long and wide, half a unit high."""
    out, up, thick = .56, .5, .045
    for side in [-1, 1]:
        eave, ridge = (side * out, 0), (0, up)
        a, b = Vector((eave[0], -.54, eave[1])), Vector((ridge[0], -.54, ridge[1]))
        ends = [[Vector((point.x, y, point.z)) for y in (-.54, .54)] for point in (a, b)]
        lift = Vector((side * .03, 0, thick))
        order = [ends[0][0], ends[0][1], ends[1][1], ends[1][0]]
        top = [point + lift for point in order]
        top[2].x = top[3].x = 0
        part.flat(top if side > 0 else top[::-1], "roof")
        part.flat(order[::-1] if side > 0 else order, "wood")
        for at in range(4):
            quad = [order[at], order[(at + 1) % 4], top[(at + 1) % 4], top[at]]
            part.flat(quad if side > 0 else quad[::-1], "trim")
    for y in (-.5, .5):
        points = [(-.5, y, 0), (.5, y, 0), (0, y, .45)]
        part.flat(points if y < 0 else points[::-1], "wall")
    part.rod((0, -.55, up + thick), (0, .55, up + thick), .022, "roof", 6)


def chimney(part):
    part.box((.07, .07, .2), (0, 0, 0), "base", .004); part.box((.086, .086, .018), (0, 0, .2), "trim", .003); part.rod((0, 0, .21), (0, 0, .25), .018, "roof", 8)


def attic(part):
    """A small window in the roof."""
    part.box((.13, .16, .11), (0, 0, 0), "wall"); part.flat([(-.04, -.081, .025), (.04, -.081, .025), (.04, -.081, .095), (-.04, -.081, .095)], "glass")
    for side in [-1, 1]:
        a = [(side * .085, -.1, .1), (side * .085, .1, .1), (0, .1, .16), (0, -.1, .16)]
        part.flat(a if side > 0 else a[::-1], "roof")
    part.flat([(-.07, -.08, .11), (.07, -.08, .11), (0, -.08, .155)], "wall")


def tree(part, seed):
    dice = random.Random(seed)
    part.rod((0, 0, 0), (.006, 0, .13), .015, "bark", 7, .009)
    for at in range(3):
        turn = at * 2.1 + dice.random(); part.rod((0, 0, .08 + at * .012), (.055 * math.cos(turn), .055 * math.sin(turn), .15), .006, "bark", 5, .003)
    for at in range(7):
        turn, far = at * 2.4 + dice.random(), (0 if at == 0 else .062)
        part.ball(.07 + dice.random() * .018, (far * math.cos(turn), far * math.sin(turn), .19 + dice.random() * .06 + (.05 if at == 0 else 0)), "leaf2" if at % 3 == 0 else "leaf", 2, .38, .92, seed * 10 + at)


def pine(part):
    part.rod((0, 0, 0), (0, 0, .08), .012, "bark", 6)
    for at in range(4):
        z, r = .06 + at * .068, .095 - at * .021
        verts = part.rod((0, 0, z), (0, 0, z + .115), r, "pine", 11, .004)
        for vert in verts:
            if vert.co.z < z + .01 and vert.co.xy.length > .01: vert.co.z += .018 * noise.noise(vert.co * 60); vert.co.xy *= 1 + .16 * noise.noise(vert.co * 45 + Vector((at, 0, 0)))


def bush(part):
    for at in range(3): part.ball(.036, (.035 * math.cos(at * 2.2), .03 * math.sin(at * 2.2), .02), "leaf2" if at else "leaf", 1, .3, .8, at)


def lamp(part):
    part.rod((0, 0, 0), (0, 0, .02), .012, "steel", 8); part.rod((0, 0, 0), (0, 0, .3), .0055, "steel", 8, .004)
    part.rod((0, 0, .298), (0, -.06, .312), .0035, "steel", 6); part.box((.016, .045, .007), (0, -.068, .307), "steel", .002); part.box((.012, .036, .003), (0, -.068, .304), "lamp")


def bench(part):
    for at in range(3): part.box((.1, .009, .004), (0, -.012 + at * .012, .024), "wood")
    for at in range(2): part.box((.1, .003, .009), (0, .02, .036 + at * .013), "wood")
    for x in [-.04, .04]: part.box((.005, .036, .024), (x, 0, 0), "steel"); part.box((.005, .004, .036), (x, .023, .02), "steel")


def car(part):
    body = part.box((.078, .17, .03), (0, 0, .014), "paint", .009)
    part.box((.07, .092, .028), (0, .008, .042), "glass", .006, taper=.8); part.box((.056, .066, .003), (0, .008, .0692), "paint", .001)
    for x in (-.036, .036):
        for y in (-.052, .052): part.rod((x - .006, y, .016), (x + .006, y, .016), .016, "tyre", 10); part.rod((x - .0066, y, .016), (x + .0066, y, .016), .009, "metal", 8)
    for x in (-.026, .026): part.box((.014, .004, .008), (x, -.0845, .025), "lamp"); part.box((.014, .004, .007), (x, .0845, .026), "tail")
    part.box((.074, .168, .006), (0, 0, .011), "dark")


def lattice(part, length, wide, matter, across=.004):
    """An upright mast of steel, as a crane has it."""
    for x in (-wide, wide):
        for y in (-wide, wide): part.box((across * 1.7, across * 1.7, length), (x, y, 0), matter)
    steps = round(length / (wide * 2))
    for at in range(steps):
        z0, z1 = at * length / steps, (at + 1) * length / steps
        for turn in range(4):
            rotate = Matrix.Rotation(turn * math.pi / 2, 3, "Z")
            part.rod(rotate @ Vector((-wide, -wide, z0)), rotate @ Vector((wide, -wide, z1)), across * .6, matter, 3, smooth=False)
            part.rod(rotate @ Vector((-wide, -wide, z1)), rotate @ Vector((wide, -wide, z1)), across * .6, matter, 3, smooth=False)


def mast(part): lattice(part, .24, .02, "crane")


def jib(part):
    """The part of a crane that turns. The arm goes to -y."""
    part.rod((0, 0, 0), (0, 0, .02), .03, "steel", 12); part.box((.04, .045, .05), (.036, -.01, .02), "crane", .003); part.box((.03, .002, .026), (.036, -.0335, .036), "glass")
    for z, wide in [(.02, .016), (.02, -.016)]: part.box((.0055, .95, .0055), (wide, -.2, z), "crane")
    part.box((.0055, .76, .0055), (0, -.29, .055), "crane")
    for at in range(16):
        y0, y1 = .08 - at * .0465, .08 - (at + 1) * .0465
        for x in (-.016, .016): part.rod((x, y0, .023), (0, (y0 + y1) / 2, .058), .0021, "crane", 3, smooth=False); part.rod((x, y1, .023), (0, (y0 + y1) / 2, .058), .0021, "crane", 3, smooth=False)
        part.rod((-.016, y0, .023), (.016, y1, .023), .0019, "crane", 3, smooth=False)
    part.rod((0, 0, .02), (0, 0, .15), .007, "crane", 4); part.rod((0, 0, .148), (0, -.52, .06), .0016, "steel", 3); part.rod((0, 0, .148), (0, .26, .026), .0016, "steel", 3)
    part.box((.05, .06, .05), (0, .24, -.02), "base", .004); part.ball(.007, (0, 0, .156), "beacon", 1); part.ball(.0055, (0, -.672, .03), "beacon", 1)


def hook(part):
    """Hangs below the arm; its top is at 0."""
    part.box((.03, .022, .008), (0, 0, -.008), "steel")
    part.rod((0, 0, -.2), (0, 0, 0), .0014, "dark", 3); part.box((.012, .012, .016), (0, 0, -.216), "crane"); part.box((.075, .04, .018), (0, 0, -.262), "metal", .002)
    for x in (-.03, .03): part.rod((0, 0, -.215), (x, 0, -.244), .001, "dark", 3)


def person(part):
    for x in (-.009, .009): part.rod((x, 0, 0), (x, 0, .042), .007, "jeans", 7, .008)
    part.rod((0, 0, .04), (0, 0, .084), .015, "shirt", 9, .017); part.rod((-.019, 0, .08), (-.024, -.006, .044), .0055, "shirt", 6); part.ball(.0135, (0, 0, .103), "skin", 2); part.ball(.0142, (0, .002, .1075), "bark", 1, .1, .75)


def arm(part): part.rod((0, 0, 0), (0, 0, .034), .0055, "shirt", 6); part.ball(.0062, (0, 0, .039), "skin", 1)


def antenna(part):
    lattice(part, .26, .012, "white", .003); part.rod((0, 0, .26), (0, 0, .42), .003, "metal", 5, .0015); part.ball(.007, (0, 0, .424), "beacon", 1)
    for z, turn in [(.15, .4), (.2, 2.6), (.11, 4.4)]:
        way = Vector((math.cos(turn), math.sin(turn), .12)); part.rod(Vector((0, 0, z)) + way * .016, Vector((0, 0, z)) + way * .03, .004, "steel", 6, .024); part.rod(Vector((0, 0, z)) + way * .03, Vector((0, 0, z)) + way * .034, .024, "white", 12, .024)


def pool(part):
    part.box((.4, .28, .022), (0, 0, 0), "poolside", .003); part.flat([(-.17, -.11, .0235), (.17, -.11, .0235), (.17, .11, .0235), (-.17, .11, .0235)], "water")
    for x, y in [(-.1, .165), (0, .165), (.1, .165)]: part.box((.034, .07, .006), (x, y + .02, .012), "white", .002); part.box((.034, .026, .005), (x, y + .05, .018), "white", .001, Matrix.Rotation(.6, 3, "X"))
    part.rod((-.05, .19, 0), (-.05, .19, .1), .0025, "metal", 5); part.rod((-.05, .19, .09), (-.05, .19, .115), .055, "cloth", 10, .003, False)
    for x in (.155, .17): part.rod((x, 0, .02), (x, 0, .05), .002, "metal", 5)


def tank(part):
    for x in (-.028, .028):
        for y in (-.028, .028): part.rod((x, y, 0), (x * .8, y * .8, .06), .003, "steel", 4)
    part.rod((0, 0, .06), (0, 0, .14), .042, "wood", 14); part.rod((0, 0, .14), (0, 0, .175), .046, "steel", 14, .004)
    for z in (.075, .1, .125): part.rod((0, 0, z), (0, 0, z + .003), .0432, "steel", 14)


def cooler(part):
    part.box((.075, .055, .042), (0, 0, .005), "metal", .003); part.rod((0, 0, .046), (0, 0, .05), .021, "dark", 12)
    for at in range(3): part.box((.07, .001, .003), (0, -.028, .014 + at * .01), "dark")


def stairs(part): part.box((.13, .1, .1), (0, 0, 0), "wall", .003); part.box((.15, .12, .01), (0, 0, .1), "base", .002); part.box((.04, .003, .07), (0, -.051, 0), "steel"); part.ball(.006, (.035, -.055, .08), "lamp", 1)


def frame(part):
    """Carries the letters of a sign, one unit wide."""
    for x in (-.4, 0, .4): part.rod((x, 0, 0), (x, 0, .03), .006, "steel", 5); part.rod((x, .08, 0), (x, .008, .16), .004, "steel", 5)
    part.box((1, .016, .19), (0, 0, .03), "dark", .004)
    for z in (.029, .218): part.box((1.004, .02, .006), (0, 0, z), "neon")
    for x in (-.5, .5): part.box((.006, .02, .19), (x, 0, .03), "neon")


def pole(part): part.rod((0, 0, 0), (0, 0, .4), .005, "white", 8, .003); part.ball(.008, (0, 0, .403), "metal", 2)


def banner(part):
    """Hangs on its pole and is moved by the page."""
    for at in range(10): part.flat([(at * .024, 0, .26), ((at + 1) * .024, 0, .26), ((at + 1) * .024, 0, .395), (at * .024, 0, .395)], "banner")


def disc(part): part.rod((0, 0, 0), (0, 0, 1), 1, "flat", 40)


def hoop(part):
    """The edge around a round roof, and the band around a round house."""
    for at in range(40):
        a, b = at * math.tau / 40, (at + 1) * math.tau / 40
        for inner, outer, low, high in [(.9, 1, 0, 1)]:
            p = lambda turn, far, up: (far * math.cos(turn), far * math.sin(turn), up)
            part.flat([p(a, outer, low), p(b, outer, low), p(b, outer, high), p(a, outer, high)], "trim").smooth = False
            part.flat([p(b, inner, low), p(a, inner, low), p(a, inner, high), p(b, inner, high)], "trim"); part.flat([p(a, outer, high), p(b, outer, high), p(b, inner, high), p(a, inner, high)], "base")


def boat(part):
    verts = part.box((.1, .3, .05), (0, 0, -.012), "white", .004)
    for vert in verts:
        if vert.co.y < -.05: vert.co.x *= max(.08, 1 - (-.05 - vert.co.y) * 9.4)
        if vert.co.z < .01: vert.co.x *= .7
    part.box((.082, .2, .004), (0, .03, .036), "deck"); part.box((.06, .085, .042), (0, .03, .038), "white", .005, taper=.86); part.box((.063, .06, .017), (0, .022, .055), "glass", .002); part.rod((0, .03, .078), (0, .03, .16), .002, "metal", 5); part.ball(.005, (0, .03, .162), "lamp", 1); part.box((.03, .02, .02), (0, .155, .02), "dark", .003)


def quay(part):
    for at in range(9): part.box((.15, .03, .008), (0, -.02 - at * .034, .04), "deck")
    for y in (-.03, -.16, -.29):
        for x in (-.07, .07): part.rod((x, y, -.16), (x, y, .062), .008, "bark", 7)


def cliff(part, seed):
    """One lot long, from the edge of the island down into the water. It looks to -y."""
    dice = random.Random(seed)
    for at in range(9):
        size = .13 + dice.random() * .09
        part.ball(size, (-.44 + at * .11, .06 + dice.random() * .05, -.13 - dice.random() * .06), "rock" if at % 3 else "rock2", 2, .9, 1.05, seed * 20 + at, False)
    for at in range(5): part.ball(.04 + dice.random() * .035, (-.42 + at * .2 + dice.random() * .05, -.12 - dice.random() * .06, -.24), "rock2" if at % 2 else "rock", 1, .8, .7, seed * 31 + at, False)


def hill(part, seed):
    """Land far away, only seen through the haze."""
    size, verts = 14, {}
    for x in range(size + 1):
        for y in range(size + 1):
            u, v = x / size * 2 - 1, y / size * 2 - 1
            fall = max(0, 1 - (u * u + v * v)) ** .8
            verts[x, y] = part.mesh.verts.new((u, v, fall * (.55 + .75 * noise.noise(Vector((u * 1.6, v * 1.6, seed * 3.1)))) - .02))
    for x in range(size):
        for y in range(size):
            face = part.mesh.faces.new([verts[x, y], verts[x + 1, y], verts[x + 1, y + 1], verts[x, y + 1]]); face.material_index, face.smooth = NAMES.index("land"), True


PARTS = {
    "bay": bay, "balcony": lambda part: bay(part, "balcony"), "shop": lambda part: bay(part, "shop"), "door": lambda part: bay(part, "door"), "corner": corner, "coping": coping,
    "body": lambda part: block(part, "wall"), "slab": lambda part: block(part, "trim"), "deck": lambda part: block(part, "flat"), "plinth": lambda part: block(part, "base"), "lawn": lambda part: block(part, "grass"), "strip": lambda part: block(part, "neon"), "line": lambda part: block(part, "white"),
    "gable": gable, "chimney": chimney, "attic": attic, "tree": lambda part: tree(part, 3), "oak": lambda part: tree(part, 8), "pine": pine, "bush": bush, "lamp": lamp, "bench": bench, "car": car, "mast": mast, "jib": jib, "hook": hook,
    "person": person, "arm": arm, "antenna": antenna, "pool": pool, "tank": tank, "cooler": cooler, "stairs": stairs, "frame": frame, "pole": pole, "banner": banner, "disc": disc, "hoop": hoop, "boat": boat, "quay": quay, "cliff": lambda part: cliff(part, 1), "cliff2": lambda part: cliff(part, 2), "hill": lambda part: hill(part, 1), "hill2": lambda part: hill(part, 4),
}


def number(colour): return [int(colour[at:at + 2], 16) for at in (1, 3, 5)]


def packed(part):
    """Corners with their normals and matter, each only once. In the page y is up."""
    mesh = part.mesh
    bmesh.ops.triangulate(mesh, faces=mesh.faces[:])
    mesh.normal_update()
    known, corners, order = {}, [], []
    for face in mesh.faces:
        for loop in face.loops:
            normal = loop.vert.normal if face.smooth else face.normal
            colour, rough, metal, relief, tint, light = MATTER[NAMES[face.material_index]]
            row = (*(round(value, 5) for value in (loop.vert.co.x, loop.vert.co.z, -loop.vert.co.y)), *(round(value * 127) for value in (normal.x, normal.z, -normal.y)), face.material_index)
            if row not in known: known[row] = len(corners); corners.append((row, number(colour), rough, metal, RELIEF.index(relief), tint, light))
            order.append(known[row])
    place = numpy.array([corner[0][:3] for corner in corners], numpy.float32)
    low, size = place.min(0), numpy.maximum(place.max(0) - place.min(0), 1e-5)
    data = [numpy.round((place - low) / size * 65535).astype("<u2").tobytes(),
            numpy.array([(*corner[0][3:6], 0) for corner in corners], numpy.int8).tobytes(),
            numpy.array([(*corner[1], round(corner[5] * 255)) for corner in corners], numpy.uint8).tobytes(),
            numpy.array([(round(corner[2] * 255), round(corner[3] * 255), corner[4], corner[6]) for corner in corners], numpy.uint8).tobytes(),
            numpy.array(order, "<u2").tobytes()]
    assert len(corners) < 65536
    return {"n": len(corners), "i": len(order), "low": [round(float(value), 5) for value in low], "size": [round(float(value), 5) for value in size]}, b"".join(blob + b"\0" * (-len(blob) % 4) for blob in data)


# ---- the reliefs: each is modelled for real and baked into a normal map that repeats without a seam

def scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    cycles = bpy.context.scene
    cycles.render.engine, cycles.cycles.device, cycles.cycles.samples = "CYCLES", "CPU", 4
    return cycles


def model(name, part):
    data = bpy.data.meshes.new(name); part.mesh.to_mesh(data); part.mesh.free()
    thing = bpy.data.objects.new(name, data); bpy.context.scene.collection.objects.link(thing)
    return thing


def around(part, make, seed):
    """Puts the same thing on every side too, so that the edges fit."""
    for x in (-1, 0, 1):
        for y in (-1, 0, 1):
            if make(part, x, y, random.Random(seed)) is None: continue


def tiles(part):
    for row in range(-1, 9):
        for at in range(-1, 9):
            dice = random.Random(row % 8 * 100 + at % 8)
            x, y, tilt = (at + .5 * (row % 2)) / 8, row / 8, dice.random() * .012
            verts = part.rod((x, y - .012, .02 + tilt), (x, y + .15, -.012), .058, "roof", 20, .05)
            for vert in verts: vert.co.z *= .75


def paving(part):
    for row in range(-1, 7):
        for at in range(-1, 5):
            dice = random.Random(row % 6 * 100 + at % 4)
            part.box((.236, .152, .05), ((at + .5 * (row % 2)) / 4, (row + .5) / 6, -.04 + dice.random() * .006), "stone", .009, Matrix.Rotation((dice.random() - .5) * .02, 3, "X"))


def field(part, height, size=256):
    """A plane that repeats: height is a function of two angles."""
    verts = [[part.mesh.verts.new((x / size, y / size, height(x / size, y / size))) for x in range(size + 1)] for y in range(size + 1)]
    for y in range(size):
        for x in range(size): part.mesh.faces.new([verts[y][x], verts[y][x + 1], verts[y + 1][x + 1], verts[y + 1][x]]).smooth = True


def waves(u, v, scale, seed=0, detail=4):
    """Noise on a ring of rings, so that it comes back to where it began."""
    a, b = u * math.tau, v * math.tau
    where = Vector((math.cos(a), math.sin(a), math.cos(b))) * scale + Vector((seed, math.sin(b) * scale, seed * .7))
    other = Vector((math.sin(b), math.cos(b), math.sin(a))) * scale + Vector((math.cos(a) * scale, seed + 9, seed))
    return noise.fractal(where, 1, 2.1, detail) * .5 + noise.fractal(other, 1, 2.1, detail) * .5


def plaster(part): field(part, lambda u, v: waves(u, v, 5, 1, 4) * .0045 + min(0, abs((v * 4) % 1 - .5) - .012) * .16)
def grass(part): field(part, lambda u, v: waves(u, v, 9, 3, 6) * .03 + waves(u, v, 30, 5, 3) * .016)
def asphalt(part): field(part, lambda u, v: waves(u, v, 40, 2, 2) * .0055 + waves(u, v, 4, 8, 3) * .003)
def bark(part): field(part, lambda u, v: math.sin(math.tau * (u * 9 + waves(u, v, 1.4, 4, 3) * .8)) * .006 + waves(u, v, 9, 6, 4) * .005)


def sea():
    """Blender's own ocean, which repeats."""
    ocean_size = 28
    plane = bpy.data.objects.new("sea", bpy.data.meshes.new("sea")); bpy.context.scene.collection.objects.link(plane)
    ocean = plane.modifiers.new("sea", "OCEAN")
    ocean.geometry_mode, ocean.resolution, ocean.viewport_resolution = "GENERATE", 16, 16
    ocean.spatial_size, ocean.size, ocean.wave_scale, ocean.wind_velocity, ocean.choppiness, ocean.wave_alignment, ocean.random_seed, ocean.time = ocean_size, 1, .55, 4.2, .8, .1, 7, 3
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(plane.evaluated_get(bpy.context.evaluated_depsgraph_get())); bpy.data.objects.remove(plane)
    # The waves push the edge about, so it is laid down nine times and the middle is taken.
    wide, more = ocean_size, bmesh.new()
    for x in (0, 1, 2):
        for y in (0, 1, 2):
            old = len(more.verts); more.from_mesh(mesh); more.verts.ensure_lookup_table()
            for vert in more.verts[old:]: vert.co = Vector((vert.co.x / wide + .5 + x - 1, vert.co.y / wide + .5 + y - 1, vert.co.z / wide))
    more.to_mesh(mesh); more.free()
    for face in mesh.polygons: face.use_smooth = True
    thing = bpy.data.objects.new("sea", mesh); bpy.context.scene.collection.objects.link(thing)
    return thing


def bake(what, size):
    cycles = scene()
    if what == "sea": high = sea()
    else: part = Part(); globals()[what](part); high = model(what, part)
    ground = Part(); face = ground.flat([(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)], "flat")
    layer = ground.mesh.loops.layers.uv.new("uv")
    for loop, spot in zip(face.loops, [(0, 0), (1, 0), (1, 1), (0, 1)]): loop[layer].uv = spot
    low = model("low", ground)
    image = bpy.data.images.new("map", size, size, float_buffer=True, is_data=True); image.colorspace_settings.name = "Non-Color"
    paint = bpy.data.materials.new("low"); paint.use_nodes = True
    node = paint.node_tree.nodes.new("ShaderNodeTexImage"); node.image = image; paint.node_tree.nodes.active = node
    low.data.materials.append(paint)
    for thing in bpy.data.objects: thing.select_set(True)
    bpy.context.view_layer.objects.active = low
    cycles.render.bake.use_selected_to_active, cycles.render.bake.cage_extrusion, cycles.render.bake.max_ray_distance, cycles.render.bake.margin = True, .3, .6, 0
    bpy.ops.object.bake(type="NORMAL", normal_space="TANGENT", use_selected_to_active=True, cage_extrusion=.3, max_ray_distance=.6, margin=0)
    pixels = numpy.array(image.pixels[:], numpy.float32).reshape(size, size, 4)[::-1, :, :3]
    return Image.fromarray(numpy.clip(numpy.round(pixels * 255), 0, 255).astype(numpy.uint8))


def main():
    about, blobs, at, corners = {}, [], 0, 0
    for name, make in PARTS.items():
        part = Part(); make(part); info, blob = packed(part); part.mesh.free()
        about[name] = {**info, "at": at}; blobs.append(blob); at += len(blob); corners += info["i"] // 3
        print(f"{name:9} {info['i'] // 3:6} triangles")
    maps = {}
    for what in [*RELIEF[1:], "sea"]:
        image = bake(what, 256)
        if len(sys.argv) > 1: pathlib.Path(sys.argv[1]).mkdir(exist_ok=True, parents=True); image.save(pathlib.Path(sys.argv[1]) / f"{what}.png")
        file = io.BytesIO(); image.save(file, "WEBP", quality=88, method=6); maps[what] = "data:image/webp;base64," + base64.b64encode(file.getvalue()).decode()
        print(f"{what:9} {len(file.getvalue()):7} bytes")
    text = "// Made by city/parts.py in Blender. Do not change it here.\nwindow.cityParts = " + json.dumps({"parts": about, "reliefs": RELIEF, "maps": maps, "data": base64.b64encode(b"".join(blobs)).decode()}, separators=(",", ":")) + "\n"
    (here.parent / "windows/ui/city-parts.js").write_text(text)
    print(len(text), "bytes in all")


main()
