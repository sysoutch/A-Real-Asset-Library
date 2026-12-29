"""Runs inside of Unreal, in an empty project that is thrown away afterwards. Makes assets
at the same places that they will have in the project of the user.

Reads a list of jobs from a JSON file and says after each one how it went.
"""

import json
import os
import re
import shutil
import tempfile

import unreal

LIST = os.path.join(unreal.Paths.project_dir(), "jobs.json")
EDIT = unreal.MaterialEditingLibrary
ASSETS = unreal.EditorAssetLibrary
NAMES = unreal.MaterialProperty


def say(**what):
    # Only warnings and errors get out of a commandlet.
    unreal.log_warning("asset-library:" + json.dumps(what))


def tidy(name):
    return re.sub(r"[^A-Za-z0-9_-]+", "_", name)


def pipeline(with_materials):
    """How to import, without asking."""
    pipe = unreal.InterchangeGenericAssetsPipeline()
    pipe.material_pipeline.import_materials = with_materials
    pipe.material_pipeline.texture_pipeline.import_textures = with_materials
    pipe.common_meshes_properties.vertex_color_import_option = unreal.InterchangeVertexColorImportOption.IVCIO_REPLACE
    # Otherwise a thing of four materials becomes four things.
    pipe.mesh_pipeline.combine_static_meshes = True
    # Otherwise animations that end between two frames are refused.
    pipe.animation_pipeline.snap_to_closest_frame_boundary = True
    return pipe


def bring(file, folder, name="", with_materials=True):
    """Imports a file, and says what is in the folder since then."""
    before = set(ASSETS.list_assets(folder))
    how = unreal.ImportAssetParameters()
    how.is_automated = True
    how.replace_existing = True
    how.destination_name = name
    pipe = pipeline(with_materials)
    how.override_pipelines = [unreal.SoftObjectPath(pipe.get_path_name())]
    manager = unreal.InterchangeManager.get_interchange_manager_scripted()
    source = unreal.InterchangeManager.create_source_data(file)
    if not (manager.can_translate_source_data(source) and manager.import_asset(folder, source, how)):
        # The older way knows some formats that the newer one does not.
        data = unreal.AutomatedAssetImportData()
        data.destination_path = folder
        data.filenames = [file]
        data.replace_existing = True
        unreal.AssetToolsHelpers.get_asset_tools().import_assets_automated(data)
    new = [ASSETS.load_asset(path) for path in ASSETS.list_assets(folder) if path not in before]
    if not new:
        raise RuntimeError("Unreal found nothing in the file.")
    return new


def texture(file, folder, name, is_color, compression=None):
    # Unreal names textures after their files, whatever it is told.
    with tempfile.TemporaryDirectory() as place:
        named = os.path.join(place, name + os.path.splitext(file)[1])
        shutil.copyfile(file, named)
        found = [one for one in bring(named, folder) if isinstance(one, unreal.Texture)]
    if not found:
        raise RuntimeError(f"Unreal cannot read {os.path.basename(file)}.")
    found[0].srgb = is_color
    if compression is not None:
        found[0].compression_settings = compression
    return found[0]


class Material:
    """Builds a material out of its maps, with a name for each value to change later."""

    def __init__(self, look, folder, textures, ready):
        self.look = look
        self.folder = folder
        self.name = tidy(look["name"])
        # Textures that other materials of the model have already.
        self.ready = ready
        self.files = {name: textures[index] for name, index in look["maps"].items()}
        tools = unreal.AssetToolsHelpers.get_asset_tools()
        self.material = tools.create_asset("M_" + self.name, folder, unreal.Material, unreal.MaterialFactoryNew())
        self.row = 0
        self.place = None
        self.build()
        EDIT.layout_material_expressions(self.material)
        EDIT.recompile_material(self.material)

    def add(self, kind):
        self.row += 1
        return EDIT.create_material_expression(self.material, kind, -400, self.row * 200)

    def out(self, node, pin, target):
        EDIT.connect_material_property(node, pin, target)

    def number(self, name, value, target):
        node = self.add(unreal.MaterialExpressionScalarParameter)
        node.set_editor_property("parameter_name", name)
        node.set_editor_property("default_value", value)
        self.out(node, "", target)

    def color(self, name, value):
        node = self.add(unreal.MaterialExpressionVectorParameter)
        node.set_editor_property("parameter_name", name)
        node.set_editor_property("default_value", unreal.LinearColor(*value))
        return node

    def times(self, one, pin, other):
        node = self.add(unreal.MaterialExpressionMultiply)
        EDIT.connect_material_expressions(one, pin, node, "A")
        EDIT.connect_material_expressions(other, "", node, "B")
        return node

    def map(self, name, label, is_color, compression, sampler):
        node = self.add(unreal.MaterialExpressionTextureSampleParameter2D)
        file = self.files[name]
        picture = self.ready.get((file, label))
        if not picture:
            picture = texture(file, self.folder, f"T_{self.name}_{label}", is_color, compression)
            self.ready[(file, label)] = picture
        node.set_editor_property("parameter_name", label)
        node.set_editor_property("texture", picture)
        node.set_editor_property("sampler_type", sampler)
        if self.place:
            EDIT.connect_material_expressions(self.place, "", node, "UVs")
        return node

    def build(self):
        look = self.look
        sampler = unreal.MaterialSamplerType
        kinds = unreal.TextureCompressionSettings
        if look.get("scale"):
            self.place = self.add(unreal.MaterialExpressionTextureCoordinate)
            self.place.set_editor_property("u_tiling", look["scale"][0])
            self.place.set_editor_property("v_tiling", look["scale"][1])
        tint = look.get("color") or [1, 1, 1, 1]
        color = self.color("Tint", tint)
        alpha, base = None, color
        if look.get("painted"):
            # The points of the model have colors, which count times the others.
            base = self.times(self.add(unreal.MaterialExpressionVertexColor), "", base)
        if "color" in self.files:
            alpha = self.map("color", "Color", True, None, sampler.SAMPLERTYPE_COLOR)
            base = self.times(alpha, "RGB", base)
        self.out(base, "", NAMES.MP_BASE_COLOR)
        self.see_through(alpha, color)
        if "normal" in self.files:
            node = self.map("normal", "Normal", False, kinds.TC_NORMALMAP, sampler.SAMPLERTYPE_NORMAL)
            self.out(node, "RGB", NAMES.MP_NORMAL)
        packed = None
        if "surface" in self.files:
            packed = self.map("surface", "ORM", False, kinds.TC_MASKS, sampler.SAMPLERTYPE_MASKS)
        for name, has, pin, target in [
            ("Occlusion", look["hasOcclusion"], "R", NAMES.MP_AMBIENT_OCCLUSION),
            ("Roughness", look["hasRoughness"], "G", NAMES.MP_ROUGHNESS),
            ("Metallic", look["hasMetallic"], "B", NAMES.MP_METALLIC),
        ]:
            if packed and has:
                self.out(packed, pin, target)
            elif name != "Occlusion":
                self.number(name, look[name.lower()], target)
        glow = look.get("glow") or [0, 0, 0]
        if max(glow) > 0:
            light = self.color("Glow", [*glow, 1])
            if "emission" in self.files:
                node = self.map("emission", "Emission", True, None, sampler.SAMPLERTYPE_COLOR)
                light = self.times(node, "RGB", light)
            self.out(light, "", NAMES.MP_EMISSIVE_COLOR)

    def see_through(self, alpha, color):
        if self.look.get("cutoff") is not None and alpha:
            self.material.set_editor_property("blend_mode", unreal.BlendMode.BLEND_MASKED)
            self.material.set_editor_property("opacity_mask_clip_value", self.look["cutoff"])
            # Leaves are seen from both sides.
            self.material.set_editor_property("two_sided", True)
            self.out(alpha, "A", NAMES.MP_OPACITY_MASK)
        elif self.look.get("transparent"):
            self.material.set_editor_property("blend_mode", unreal.BlendMode.BLEND_TRANSLUCENT)
            mode = unreal.TranslucencyLightingMode.TLM_SURFACE_PER_PIXEL_LIGHTING
            self.material.set_editor_property("translucency_lighting_mode", mode)
            self.out(alpha or color, "A", NAMES.MP_OPACITY)


def dress(mesh, materials):
    """Puts our materials into the slots with their names."""
    skinned = isinstance(mesh, unreal.SkeletalMesh)
    slots = mesh.materials if skinned else mesh.static_materials
    for index, slot in enumerate(slots):
        names = [str(slot.material_slot_name), str(slot.get_editor_property("imported_material_slot_name"))]
        ours = next((materials[tidy(name).lower()] for name in names if tidy(name).lower() in materials), None)
        if not ours:
            continue
        if skinned:
            slot.material_interface = ours
            slots[index] = slot
        else:
            mesh.set_material(index, ours)
    if skinned:
        mesh.set_editor_property("materials", slots)


def model(job):
    looks = job["looks"]
    made = bring(job["from"], job["folder"], with_materials=not looks)
    if not looks:
        return
    materials, ready = {}, {}
    for look in looks:
        materials[tidy(look["name"]).lower()] = Material(look, job["folder"], job["textures"], ready).material
    for one in made:
        if isinstance(one, (unreal.StaticMesh, unreal.SkeletalMesh)):
            dress(one, materials)


def run(job):
    kind = job["kind"]
    if kind == "material":
        Material(job["looks"][0], job["folder"], job["textures"], {})
    elif kind == "picture":
        texture(job["from"], job["folder"], "T_" + tidy(job["name"]), job["isColor"])
    elif kind == "file":
        bring(job["from"], job["folder"], tidy(job["name"]))
    else:
        model(job)
    for path in ASSETS.list_assets(job["folder"]):
        ASSETS.save_asset(path, only_if_is_dirty=False)


def main():
    with open(LIST, encoding="utf-8") as file:
        jobs = json.load(file)
    for index, job in enumerate(jobs):
        say(start=index)
        try:
            run(job)
            say(done=index)
        except Exception as error:  # Whatever is wrong with one asset, the next one gets its turn.
            say(failed=index, why=str(error).strip())


main()
