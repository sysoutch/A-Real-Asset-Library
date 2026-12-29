// A Real Asset Library importer, version 1
// Makes materials of what the app wrote into *.assetlibrary.json files, with the shader of this
// project. Delete it whenever you like: materials that are there keep working.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using UnityEditor;
using UnityEngine;
using UnityEngine.Rendering;

namespace ARealAssetLibrary
{
    [Serializable]
    class Look
    {
        public string name = "";
        public string color = "";
        public string normal = "";
        // Metal in red, occlusion in green, smoothness in alpha.
        public string mask = "";
        public string emission = "";
        public string height = "";
        public float[] tint = { 1, 1, 1, 1 };
        public float[] glow = { 0, 0, 0 };
        public float metallic;
        public float smoothness = 0.2f;
        // Below 0 if there are no holes.
        public float cutoff = -1;
        public bool transparent;
        // The points of the model have colors, which count times the others.
        public bool painted;
        public float[] scale = { 1, 1 };
        public float depth;
    }

    [Serializable]
    class Description
    {
        public string model = "";
        public bool converted;
        public string sky = "";
        public Look[] materials = { };
    }

    // What was made of a description, kept in its .meta file.
    [Serializable]
    class Made
    {
        public string of = "";
        public string[] materials = { };
    }

    class Importer : AssetPostprocessor
    {
        const string Ending = ".assetlibrary.json";

        static void OnPostprocessAllAssets(string[] imported, string[] deleted, string[] moved, string[] from)
        {
            if (imported.Any(path => path.EndsWith(Ending))) EditorApplication.delayCall += All;
        }

        // The first time, the files are there before this script is.
        [InitializeOnLoadMethod]
        static void OnLoad() => EditorApplication.delayCall += All;

        public static void All()
        {
            foreach (var file in Directory.GetFiles("Assets", "*" + Ending, SearchOption.AllDirectories))
            {
                var path = file.Replace('\\', '/');
                try
                {
                    Read(path);
                }
                catch (Exception problem)
                {
                    Debug.LogError($"A Real Asset Library: {path} could not be used. {problem.Message}\n{problem.StackTrace}");
                }
            }
        }

        static void Read(string path)
        {
            var file = AssetImporter.GetAtPath(path);
            if (file == null) return;
            var text = File.ReadAllText(path);
            var print = Hash128.Compute(text).ToString();
            var made = new Made();
            try { JsonUtility.FromJsonOverwrite(file.userData, made); } catch (ArgumentException) { }
            // Whatever was done to the materials since then stays.
            if (made.of == print) return;
            var all = JsonUtility.FromJson<Description>(text);
            var materials = new List<Material>();
            for (var i = 0; i < all.materials.Length; i++)
            {
                var before = i < made.materials.Length ? AssetDatabase.GUIDToAssetPath(made.materials[i]) : "";
                materials.Add(Make(all.materials[i], path, before));
            }
            if (all.sky != "") materials.Add(Sky(all.sky, path, made.materials.Select(AssetDatabase.GUIDToAssetPath).FirstOrDefault()));
            if (all.model != "") Dress(all, materials);
            made.of = print;
            made.materials = materials.Select(one => AssetDatabase.AssetPathToGUID(AssetDatabase.GetAssetPath(one))).ToArray();
            file.userData = JsonUtility.ToJson(made);
            file.SaveAndReimport();
            AssetDatabase.SaveAssets();
        }

        static Material Keep(Shader shader, string before, string path, string name)
        {
            var known = string.IsNullOrEmpty(before) ? null : AssetDatabase.LoadAssetAtPath<Material>(before);
            if (known != null)
            {
                known.shader = shader;
                return known;
            }
            var bad = Path.GetInvalidFileNameChars();
            var tidy = new string(name.Select(letter => bad.Contains(letter) ? '-' : letter).ToArray());
            var target = Path.GetDirectoryName(path).Replace('\\', '/') + "/" + tidy + ".mat";
            var material = new Material(shader);
            AssetDatabase.CreateAsset(material, AssetDatabase.GenerateUniqueAssetPath(target));
            return material;
        }

        static Texture2D Load(string path, bool isColor, bool isNormal = false)
        {
            if (string.IsNullOrEmpty(path)) return null;
            if (AssetImporter.GetAtPath(path) is TextureImporter picture)
            {
                var type = isNormal ? TextureImporterType.NormalMap : TextureImporterType.Default;
                if (picture.textureType != type || picture.sRGBTexture != isColor)
                {
                    picture.textureType = type;
                    picture.sRGBTexture = isColor;
                    picture.SaveAndReimport();
                }
            }
            return AssetDatabase.LoadAssetAtPath<Texture2D>(path);
        }

        static void Set(Material material, string name, Texture texture, params string[] keywords)
        {
            if (texture == null || !material.HasProperty(name)) return;
            material.SetTexture(name, texture);
            foreach (var keyword in keywords) material.EnableKeyword(keyword);
        }

        static void Set(Material material, string name, float value)
        {
            if (material.HasProperty(name)) material.SetFloat(name, value);
        }

        static void Set(Material material, string name, Color value)
        {
            if (material.HasProperty(name)) material.SetColor(name, value);
        }

        static Material Make(Look look, string path, string before)
        {
            var pipeline = GraphicsSettings.defaultRenderPipeline;
            var kind = pipeline == null ? "" : pipeline.GetType().Name;
            // Of the lit shaders, only those for particles show the colors in the points. They
            // work on any model. HDRP has none.
            var shader = kind.StartsWith("HD") ? Shader.Find("HDRP/Lit")
                : kind.StartsWith("Universal") ? Shader.Find("Universal Render Pipeline/" + (look.painted ? "Particles/Lit" : "Lit"))
                : Shader.Find(look.painted ? "Particles/Standard Surface" : "Standard");
            var material = Keep(shader, before, path, look.name);
            var color = Load(look.color, true);
            var normal = Load(look.normal, false, true);
            var mask = Load(look.mask, false);
            var height = Load(look.height, false);
            var glow = Load(look.emission, true);
            var tint = new Color(look.tint[0], look.tint[1], look.tint[2], look.tint[3]);
            var light = new Color(look.glow[0], look.glow[1], look.glow[2]);

            // What the shaders call the same things. Names that one does not have are skipped.
            foreach (var name in new[] { "_MainTex", "_BaseMap", "_BaseColorMap" })
            {
                Set(material, name, color);
                if (material.HasProperty(name)) material.SetTextureScale(name, new Vector2(look.scale[0], look.scale[1]));
            }
            Set(material, "_Color", tint);
            Set(material, "_BaseColor", tint);
            Set(material, "_BumpMap", normal, "_NORMALMAP");
            Set(material, "_NormalMap", normal, "_NORMALMAP", "_NORMALMAP_TANGENT_SPACE");
            Set(material, "_MetallicGlossMap", mask, "_METALLICGLOSSMAP", "_METALLICSPECGLOSSMAP");
            Set(material, "_OcclusionMap", mask, "_OCCLUSIONMAP");
            Set(material, "_MaskMap", mask, "_MASKMAP");
            Set(material, "_Metallic", mask != null ? 1 : look.metallic);
            // With a mask, the numbers only make the smoothness of the mask weaker.
            var smoothness = mask != null ? 1 : look.smoothness;
            Set(material, "_Glossiness", smoothness);
            Set(material, "_GlossMapScale", smoothness);
            Set(material, "_Smoothness", smoothness);
            if (look.depth > 0)
            {
                // Their number is a part of the size of the texture, and not a length.
                Set(material, "_ParallaxMap", height, "_PARALLAXMAP");
                Set(material, "_Parallax", Mathf.Clamp(look.depth, 0.005f, 0.08f));
            }
            if (light.maxColorComponent > 0)
            {
                Set(material, "_EmissionMap", glow);
                Set(material, "_EmissionColor", light);
                Set(material, "_EmissiveColorMap", glow, "_EMISSIVE_COLOR_MAP");
                Set(material, "_EmissiveColor", light);
                material.EnableKeyword("_EMISSION");
                material.globalIlluminationFlags = MaterialGlobalIlluminationFlags.BakedEmissive;
            }
            if (look.cutoff >= 0) Holes(material, look.cutoff);
            else if (look.transparent) Glass(material);
            EditorUtility.SetDirty(material);
            return material;
        }

        static void Holes(Material material, float cutoff)
        {
            Set(material, "_Cutoff", cutoff);
            Set(material, "_AlphaCutoff", cutoff);
            Set(material, "_AlphaClip", 1);
            Set(material, "_AlphaCutoffEnable", 1);
            Set(material, "_Mode", 1);
            // Leaves are seen from both sides.
            Set(material, "_Cull", (float)CullMode.Off);
            Set(material, "_CullMode", (float)CullMode.Off);
            Set(material, "_CullModeForward", (float)CullMode.Off);
            Set(material, "_DoubleSidedEnable", 1);
            material.EnableKeyword("_ALPHATEST_ON");
            material.SetOverrideTag("RenderType", "TransparentCutout");
            material.renderQueue = (int)RenderQueue.AlphaTest;
        }

        static void Glass(Material material)
        {
            Set(material, "_Mode", 3);
            Set(material, "_Surface", 1);
            Set(material, "_SurfaceType", 1);
            Set(material, "_SrcBlend", (float)BlendMode.One);
            Set(material, "_DstBlend", (float)BlendMode.OneMinusSrcAlpha);
            Set(material, "_AlphaDstBlend", (float)BlendMode.OneMinusSrcAlpha);
            Set(material, "_ZWrite", 0);
            material.EnableKeyword("_ALPHAPREMULTIPLY_ON");
            material.EnableKeyword("_SURFACE_TYPE_TRANSPARENT");
            material.SetOverrideTag("RenderType", "Transparent");
            material.renderQueue = (int)RenderQueue.Transparent;
        }

        static Material Sky(string picture, string path, string before)
        {
            if (AssetImporter.GetAtPath(picture) is TextureImporter importer)
            {
                importer.maxTextureSize = 4096;
                importer.wrapModeV = TextureWrapMode.Clamp;
                // Smaller versions of it would show as a line where its sides meet.
                importer.mipmapEnabled = false;
                importer.SaveAndReimport();
            }
            var name = Path.GetFileName(path);
            var material = Keep(Shader.Find("Skybox/Panoramic"), before, path, name.Substring(0, name.Length - Ending.Length));
            material.SetTexture("_MainTex", AssetDatabase.LoadAssetAtPath<Texture2D>(picture));
            EditorUtility.SetDirty(material);
            return material;
        }

        static void Dress(Description all, List<Material> materials)
        {
            if (!(AssetImporter.GetAtPath(all.model) is ModelImporter model)) return;
            // Blender has another direction for up.
            if (all.converted) model.bakeAxisConversion = true;
            for (var i = 0; i < all.materials.Length; i++)
            {
                var own = new AssetImporter.SourceAssetIdentifier(typeof(Material), all.materials[i].name);
                model.AddRemap(own, materials[i]);
            }
            model.SaveAndReimport();
        }
    }
}
