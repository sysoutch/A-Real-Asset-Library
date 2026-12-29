"""Runs inside of Blender. Opens assets, puts their materials right, and writes them as
GLB, FBX or as a Blender file with the asset marked for the asset browser.

Reads a list of jobs from a JSON file and says after each one how it went.
"""

import json
import os
import re
import sys

import bpy

LESS_DETAIL = re.compile(r"[_\-. ]lod_?[1-9]\d*$", re.I)
FULL_DETAIL = re.compile(r"[_\-. ]lod_?0$", re.I)
COLLISION = re.compile(r"^(ucx|ubx|usp|ucp)_", re.I)
# What Blender adds to names that are taken.
NUMBER = re.compile(r"\.\d{3}$")
PREVIEW = 256


def say(**what):
    print("asset-library:" + json.dumps(what), flush=True)


# ---------------------------------------------------------------- opening


def call(operator, **options):
    """Calls an operator with those of the options that this version of it has."""
    known = operator.get_rna_type().properties.keys()
    return operator(**{name: value for name, value in options.items() if name in known})


def has(path):
    """Whether this version of Blender has an operator."""
    group, name = path.split(".")
    return name in dir(getattr(bpy.ops, group))


def first_that_works(ways, file):
    trouble = None
    for path in ways:
        if not has(path):
            continue
        group, name = path.split(".")
        try:
            # Without it, a ball that stands for bones comes along with glTF models.
            call(getattr(getattr(bpy.ops, group), name), filepath=file, disable_bone_shape=True)
            if bpy.data.objects:
                return
        except RuntimeError as error:
            trouble = str(error).strip()
    raise RuntimeError(trouble or "Blender found nothing in the file.")


def open_model(file):
    ending = os.path.splitext(file)[1].lower()
    if ending == ".blend":
        bpy.ops.wm.open_mainfile(filepath=file, load_ui=False)
        return
    ways = {
        ".fbx": ["wm.fbx_import", "import_scene.fbx"],
        ".obj": ["wm.obj_import"],
        ".stl": ["wm.stl_import", "import_mesh.stl"],
        ".ply": ["wm.ply_import", "import_mesh.ply"],
        ".dae": ["wm.collada_import"],
        ".abc": ["wm.alembic_import"],
        ".glb": ["import_scene.gltf"],
        ".gltf": ["import_scene.gltf"],
    }.get(ending, ["wm.usd_import"])
    if not any(has(way) for way in ways):
        raise RuntimeError(f"Blender {bpy.app.version_string} cannot open {ending[1:].upper()} files any more.")
    first_that_works(ways, file)


def find_pictures(pictures):
    """Points pictures that are not where the model says to where the library has them."""
    lost = []
    for image in bpy.data.images:
        if image.source not in {"FILE", "TILED"} or image.packed_file:
            continue
        if os.path.isfile(bpy.path.abspath(image.filepath)):
            continue
        name = re.split(r"[\\/]", image.filepath or image.name)[-1].lower()
        if name in pictures:
            image.filepath = pictures[name]
            image.reload()
        elif name:
            lost.append(name)
    return lost


def tidy():
    """Leaves out simple shapes for physics, and models for far away."""
    names = [thing.name for thing in bpy.data.objects]
    levels = any(FULL_DETAIL.search(name) for name in names)
    for thing in list(bpy.data.objects):
        if COLLISION.match(thing.name) or (levels and LESS_DETAIL.search(NUMBER.sub("", thing.name))):
            for child in thing.children:
                child.parent = thing.parent
            bpy.data.objects.remove(thing, do_unlink=True)


# ---------------------------------------------------------------- materials


class Nodes:
    """Builds a material out of its maps."""

    def __init__(self, material):
        # Older versions make no nodes without being asked. The newest have nothing else.
        if bpy.app.version < (5, 0, 0):
            material.use_nodes = True
        self.tree = material.node_tree
        self.tree.nodes.clear()
        self.row = 0
        self.output = self.add("ShaderNodeOutputMaterial", 400, 0)
        self.shader = self.add("ShaderNodeBsdfPrincipled", 0, 0)
        self.link(self.shader.outputs["BSDF"], self.output.inputs["Surface"])
        self.place = None

    def add(self, kind, x, y):
        node = self.tree.nodes.new(kind)
        node.location = (x, y)
        return node

    def link(self, one, other):
        self.tree.links.new(one, other)

    def repeat(self, scale):
        coordinates = self.add("ShaderNodeTexCoord", -1100, 0)
        self.place = self.add("ShaderNodeMapping", -900, 0)
        self.place.inputs["Scale"].default_value = (scale[0], scale[1], 1)
        self.link(coordinates.outputs["UV"], self.place.inputs["Vector"])

    def picture(self, file, is_color):
        node = self.add("ShaderNodeTexImage", -650, 300 - 300 * self.row)
        self.row += 1
        node.image = bpy.data.images.load(file, check_existing=True)
        node.image.colorspace_settings.name = "sRGB" if is_color else "Non-Color"
        if self.place:
            self.link(self.place.outputs["Vector"], node.inputs["Vector"])
        return node

    def tinted(self, socket, color):
        """The color of the texture, times a color."""
        if min(color[:3]) >= 0.999:
            return socket
        mix = self.add("ShaderNodeMix", -300, 300)
        mix.data_type = "RGBA"
        mix.blend_type = "MULTIPLY"
        mix.inputs["Factor"].default_value = 1
        # A mix node has these names once for each type of data.
        one, other = [own for own in mix.inputs if own.type == "RGBA"]
        self.link(socket, one)
        other.default_value = (*color[:3], 1)
        return [own for own in mix.outputs if own.type == "RGBA"][0]


def occlusion_group():
    """The exporter for glTF looks for occlusion in a group with this name."""
    name = "glTF Material Output"
    group = bpy.data.node_groups.get(name)
    if not group:
        group = bpy.data.node_groups.new(name, "ShaderNodeTree")
        group.interface.new_socket("Occlusion", in_out="INPUT", socket_type="NodeSocketFloat")
        group.nodes.new("NodeGroupInput")
    return group


def build(material, look, textures):
    nodes = Nodes(material)
    shader = nodes.shader
    color = look.get("color") or [1, 1, 1, 1]
    maps = {name: textures[index] for name, index in look["maps"].items()}
    if look.get("scale"):
        nodes.repeat(look["scale"])
    shader.inputs["Base Color"].default_value = (*color[:3], 1)
    shader.inputs["Metallic"].default_value = look["metallic"]
    shader.inputs["Roughness"].default_value = look["roughness"]
    sees_through = look.get("cutoff") is not None or look.get("transparent")

    if "color" in maps:
        node = nodes.picture(maps["color"], True)
        nodes.link(nodes.tinted(node.outputs["Color"], color), shader.inputs["Base Color"])
        if sees_through:
            alpha = node.outputs["Alpha"]
            if look.get("cutoff") is not None:
                # The exporter reads this as a mask.
                step = nodes.add("ShaderNodeMath", -300, 0)
                step.operation = "GREATER_THAN"
                step.inputs[1].default_value = look["cutoff"]
                nodes.link(alpha, step.inputs[0])
                alpha = step.outputs[0]
            nodes.link(alpha, shader.inputs["Alpha"])
    elif look.get("transparent"):
        shader.inputs["Alpha"].default_value = color[3]
    if "surface" in maps:
        node = nodes.picture(maps["surface"], False)
        split = nodes.add("ShaderNodeSeparateColor", -300, -300)
        nodes.link(node.outputs["Color"], split.inputs["Color"])
        if look["hasRoughness"]:
            nodes.link(split.outputs["Green"], shader.inputs["Roughness"])
        if look["hasMetallic"]:
            nodes.link(split.outputs["Blue"], shader.inputs["Metallic"])
        if look["hasOcclusion"]:
            group = nodes.add("ShaderNodeGroup", 0, 300)
            group.node_tree = occlusion_group()
            nodes.link(split.outputs["Red"], group.inputs["Occlusion"])
    if "normal" in maps:
        node = nodes.picture(maps["normal"], False)
        bump = nodes.add("ShaderNodeNormalMap", -300, -600)
        nodes.link(node.outputs["Color"], bump.inputs["Color"])
        nodes.link(bump.outputs["Normal"], shader.inputs["Normal"])
    if "emission" in maps:
        node = nodes.picture(maps["emission"], True)
        nodes.link(node.outputs["Color"], shader.inputs["Emission Color"])
        shader.inputs["Emission Strength"].default_value = 1
    if "height" in maps:
        node = nodes.picture(maps["height"], False)
        push = nodes.add("ShaderNodeDisplacement", 0, -600)
        push.inputs["Midlevel"].default_value = 0.5
        push.inputs["Scale"].default_value = look["depth"]
        nodes.link(node.outputs["Color"], push.inputs["Height"])
        nodes.link(push.outputs["Displacement"], nodes.output.inputs["Displacement"])
    material.use_backface_culling = False


def dress(looks, textures):
    """Gives the materials of a model what a pack says about them."""
    known = {look["name"].lower(): look for look in looks}
    for material in bpy.data.materials:
        look = known.get(material.name.lower()) or known.get(NUMBER.sub("", material.name).lower())
        if look:
            build(material, look, textures)


# ---------------------------------------------------------------- writing


def mark(thing, job):
    """Makes it an asset, with the picture that the app shows."""
    thing.asset_mark()
    for tag in job.get("tags", []):
        thing.asset_data.tags.new(tag, skip_if_exists=True)
    if job.get("note"):
        thing.asset_data.description = job["note"]
    if not job.get("picture"):
        return
    image = bpy.data.images.load(job["picture"])
    image.scale(PREVIEW, PREVIEW)
    preview = thing.preview_ensure()
    preview.image_size = (PREVIEW, PREVIEW)
    preview.image_pixels_float = image.pixels[:]
    bpy.data.images.remove(image)


def write_blend(job):
    kind = job["kind"]
    scene = bpy.context.scene
    if kind == "model":
        collection = bpy.data.collections.new(job["name"])
        for thing in list(scene.objects):
            for home in list(thing.users_collection):
                home.objects.unlink(thing)
            collection.objects.link(thing)
        for empty in list(scene.collection.children_recursive):
            bpy.data.collections.remove(empty)
        scene.collection.children.link(collection)
        mark(collection, job)
    # The file should work wherever it goes.
    bpy.ops.file.pack_all()
    call(bpy.ops.wm.save_as_mainfile, filepath=job["to"], compress=True, copy=True, check_existing=False)


def lift(things):
    """Takes objects out of the ones above them, without moving them."""
    places = [thing.matrix_world.copy() for thing in things]
    for thing, place in zip(things, places):
        thing.parent = None
        thing.matrix_world = place


def stand_up():
    """Makes the model stand in programs with another up, and says how to export it.

    The exporter turns whatever is at the top. If that is a single thing, it lies down as
    soon as somebody sets its turn to zero. So a single shape is turned itself, and several
    shapes come without the empty around them, because then programs add one of their own.
    """
    things = bpy.context.scene.objects
    if any(thing.animation_data or thing.type not in {"MESH", "EMPTY"} for thing in things):
        return False
    while True:
        tops = [thing for thing in things if not thing.parent]
        if len(tops) != 1 or tops[0].type != "EMPTY" or not tops[0].children:
            break
        lift(list(tops[0].children))
        bpy.data.objects.remove(tops[0])
    if len(things) != 1 or things[0].data.shape_keys:
        return False
    bpy.ops.object.select_all(action="DESELECT")
    things[0].select_set(True)
    bpy.context.view_layer.objects.active = things[0]
    bpy.ops.object.transform_apply(location=False, rotation=True, scale=True)
    return True


def write(job):
    ending = os.path.splitext(job["to"])[1]
    if ending == ".blend":
        write_blend(job)
    elif ending == ".glb":
        call(
            bpy.ops.export_scene.gltf,
            filepath=job["to"],
            export_format="GLB",
            export_apply=True,
            export_yup=True,
            export_cameras=False,
            export_lights=False,
            export_animations=True,
        )
    else:
        call(
            bpy.ops.export_scene.fbx,
            filepath=job["to"],
            check_existing=False,
            object_types={"ARMATURE", "EMPTY", "MESH", "OTHER"},
            # One unit is one meter in the programs that read it.
            apply_scale_options="FBX_SCALE_ALL",
            bake_space_transform=stand_up(),
            add_leaf_bones=False,
            colors_type="LINEAR" if job.get("linear") else "SRGB",
            prioritize_active_color=True,
            path_mode="COPY" if job["embed"] else "STRIP",
            embed_textures=job["embed"],
        )


def make_material(job):
    """A ball with the material, so that the file shows something when it is opened."""
    material = bpy.data.materials.new(job["name"])
    build(material, job["looks"][0], job["textures"])
    bpy.ops.mesh.primitive_uv_sphere_add(segments=64, ring_count=32)
    ball = bpy.context.object
    ball.name = job["name"]
    ball.data.materials.append(material)
    ball.data.polygons.foreach_set("use_smooth", [True] * len(ball.data.polygons))
    mark(material, job)


def make_sky(job):
    world = bpy.data.worlds.new(job["name"])
    if bpy.app.version < (5, 0, 0):
        world.use_nodes = True
    nodes = world.node_tree.nodes
    nodes.clear()
    picture = nodes.new("ShaderNodeTexEnvironment")
    picture.image = bpy.data.images.load(job["from"])
    light = nodes.new("ShaderNodeBackground")
    light.location = (300, 0)
    output = nodes.new("ShaderNodeOutputWorld")
    output.location = (500, 0)
    world.node_tree.links.new(picture.outputs["Color"], light.inputs["Color"])
    world.node_tree.links.new(light.outputs["Background"], output.inputs["Surface"])
    bpy.context.scene.world = world
    mark(world, job)


def run(job):
    # Nothing of the last asset, and none of the settings of the user, should get into this one.
    bpy.ops.wm.read_factory_settings(use_empty=True)
    lost = []
    if job["kind"] == "material":
        make_material(job)
    elif job["kind"] == "sky":
        make_sky(job)
    else:
        open_model(job["from"])
        lost = find_pictures(job["pictures"])
        dress(job["looks"], job["textures"])
        if job["tidy"]:
            tidy()
        if not any(thing.type in {"MESH", "CURVE", "SURFACE", "META", "FONT", "ARMATURE"} for thing in bpy.data.objects):
            raise RuntimeError("There is no shape in the file.")
    write(job)
    return lost


def show(job):
    """Puts a model into the scene that Blender starts with, for the user to work on."""
    for thing in list(bpy.data.objects):
        bpy.data.objects.remove(thing, do_unlink=True)
    open_model(job["from"])
    find_pictures(job["pictures"])
    dress(job["looks"], job["textures"])
    for area in bpy.context.window.screen.areas:
        if area.type == "VIEW_3D":
            region = next(part for part in area.regions if part.type == "WINDOW")
            area.spaces[0].shading.type = "MATERIAL"
            with bpy.context.temp_override(area=area, region=region):
                bpy.ops.view3d.view_all()


def main():
    arguments = sys.argv[sys.argv.index("--") + 1 :]
    with open(arguments[0], encoding="utf-8") as file:
        jobs = json.load(file)
    if "--open" in arguments:
        # The window is not ready before the first moment is over.
        bpy.app.timers.register(lambda: show(jobs[0]), first_interval=0.2)
        return
    for index, job in enumerate(jobs):
        say(start=index)
        try:
            say(done=index, lost=run(job))
        except Exception as error:  # Whatever is wrong with one asset, the next one gets its turn.
            say(failed=index, why=str(error).strip())


main()
