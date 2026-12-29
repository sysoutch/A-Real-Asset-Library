//! What a pack made for Unity says about its models. An FBX from there often names no
//! texture: the `.meta` file next to it names a material, and that one the textures.
//! Both are text. The app only reads them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;

use crate::maps::{guess, Map};

/// Where the files are that others name by their id.
#[derive(Debug, Default)]
pub struct Index {
    by_id: HashMap<String, PathBuf>,
    materials: HashMap<String, Vec<PathBuf>>,
}

/// The material for one of the materials of a model.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dress {
    /// What the material is called in the model.
    pub name: String,
    pub textures: Vec<Texture>,
    pub color: Option<[f64; 4]>,
    pub metallic: Option<f64>,
    pub smoothness: Option<f64>,
    /// Pixels that are less solid than this are holes.
    pub cutoff: Option<f64>,
    pub transparent: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Texture {
    pub map: Map,
    /// Below the root, with '/'.
    pub path: String,
    /// How often it repeats.
    pub scale: [f64; 2],
}

const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "tga", "tif", "tiff", "psd", "exr"];
/// An id is in the first lines of a `.meta` file.
const START: usize = 512;

impl Index {
    /// Looks at all `.meta` files of materials and pictures.
    pub fn of(root: &Path) -> Self {
        let owns = walkdir::WalkDir::new(root).into_iter().flatten().filter_map(|entry| {
            let path = entry.path();
            path.extension().is_some_and(|ending| ending == "meta").then(|| path.with_extension(""))
        });
        let ending = |path: &Path| path.extension().map(|ending| ending.to_string_lossy().to_lowercase());
        let wanted: Vec<PathBuf> = owns
            .filter(|own| ending(own).is_some_and(|it| it == "mat" || PICTURES.contains(&it.as_str())))
            .collect();
        // Opening thousands of small files one after the other takes long.
        let ids: Vec<Option<String>> = wanted
            .par_iter()
            .map(|own| {
                let mut meta = own.as_os_str().to_owned();
                meta.push(".meta");
                id_in(&read_start(Path::new(&meta))?)
            })
            .collect();
        let mut index = Self::default();
        for (own, id) in wanted.into_iter().zip(ids) {
            if ending(&own).is_some_and(|ending| ending == "mat") {
                let name = own.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
                index.materials.entry(name).or_default().push(own.clone());
            }
            if let Some(id) = id {
                index.by_id.insert(id, own);
            }
        }
        index
    }

    pub fn is_empty(&self) -> bool {
        self.by_id.is_empty()
    }

    /// The materials for a model, by what they are called in it. `names` are those that
    /// the model has.
    pub fn dress(&self, root: &Path, model: &Path, names: &[String]) -> Vec<Dress> {
        let mut meta = model.as_os_str().to_owned();
        meta.push(".meta");
        let links = std::fs::read_to_string(meta).map(|text| links(&text)).unwrap_or_default();
        let known = |name: &String| {
            let linked = links.iter().find(|(own, _)| own == name).and_then(|(_, id)| self.by_id.get(id));
            // Without a link, Unity looks for a material of that name.
            linked.or_else(|| self.nearest(model, name)).cloned()
        };
        let all: Vec<String> = match names.is_empty() {
            true => links.iter().map(|(name, _)| name.clone()).collect(),
            false => names.to_vec(),
        };
        all.iter()
            .filter_map(|name| {
                let text = std::fs::read_to_string(known(name)?).ok()?;
                let mut dress = self.read_material(root, &text)?;
                dress.name = name.clone();
                Some(dress)
            })
            .collect()
    }

    fn nearest(&self, model: &Path, name: &str) -> Option<&PathBuf> {
        let shared = |path: &Path| path.components().zip(model.components()).take_while(|(a, b)| a == b).count();
        self.materials.get(&name.to_lowercase())?.iter().max_by_key(|path| shared(path))
    }

    fn read_material(&self, root: &Path, text: &str) -> Option<Dress> {
        let mut dress = Dress::default();
        let mut found: Vec<(String, Texture)> = Vec::new();
        let mut entry = String::new();
        let mut floats: HashMap<String, f64> = HashMap::new();
        let mut dark = false;
        for line in text.lines().map(str::trim) {
            if let Some((name, value)) = line.strip_prefix("- ").and_then(|line| line.split_once(':')) {
                entry = name.trim_matches('"').to_string();
                let value = value.trim();
                if value.starts_with("{r:") {
                    if matches!(entry.as_str(), "_EmissionColor" | "_EmissiveColor") {
                        dark = ["r", "g", "b"].iter().all(|part| number(value, part) == Some(0.0));
                    }
                    let color = ["r", "g", "b", "a"].map(|part| number(value, part).unwrap_or(1.0));
                    if matches!(entry.as_str(), "_BaseColor" | "_Color") && dress.color.is_none_or(|_| entry == "_BaseColor") {
                        dress.color = Some(color);
                    }
                } else if let Ok(value) = value.parse() {
                    floats.insert(entry.clone(), value);
                }
            } else if let Some(value) = line.strip_prefix("m_Texture:") {
                let path = field(value, "guid").and_then(|id| self.by_id.get(id));
                let path = path.and_then(|path| path.strip_prefix(root).ok());
                if let Some(path) = path {
                    let path = path.to_string_lossy().replace('\\', "/");
                    let map = map_of(&entry).unwrap_or(Map::BaseColor);
                    let sure = map_of(&entry).is_some();
                    let name = if sure { entry.clone() } else { String::new() };
                    found.push((name, Texture { map, path, scale: [1.0, 1.0] }));
                }
            } else if let Some(value) = line.strip_prefix("m_Scale:") {
                if let (Some((_, last)), Some(x), Some(y)) = (found.last_mut(), number(value, "x"), number(value, "y")) {
                    last.scale = [x, y];
                }
            }
        }
        // Texture slots of unusual shaders only count while no usual one has the color.
        let has_color = found.iter().any(|(name, texture)| !name.is_empty() && texture.map == Map::BaseColor);
        for (name, texture) in found {
            // Black light is how Unity turns a texture that glows off.
            if dark && texture.map == Map::Emission {
                continue;
            }
            let twice = dress.textures.iter().any(|other| other.map == texture.map);
            if !twice && !(name.is_empty() && has_color) {
                dress.textures.push(texture);
            }
        }
        let float = |names: &[&str]| names.iter().find_map(|name| floats.get(*name)).copied();
        dress.metallic = float(&["_Metallic"]);
        dress.smoothness = float(&["_Smoothness", "_Glossiness"]);
        // `_Mode` is of the built-in shaders: 1 cutout, 2 fade, 3 transparent.
        let mode = float(&["_Mode"]).unwrap_or(0.0);
        let cutout = text.contains("RenderType: TransparentCutout") || text.contains("m_CustomRenderQueue: 2450");
        let cut = cutout || mode == 1.0 || float(&["_AlphaClip", "_AlphaCutoffEnable"]) == Some(1.0);
        dress.cutoff = cut.then(|| float(&["_Cutoff", "_AlphaCutoff"]).unwrap_or(0.5));
        dress.transparent = mode >= 2.0 || float(&["_Surface", "_SurfaceType"]) == Some(1.0);
        (!dress.textures.is_empty() || dress.color.is_some()).then_some(dress)
    }
}

fn read_start(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut start = Vec::with_capacity(START);
    std::fs::File::open(path).ok()?.take(START as u64).read_to_end(&mut start).ok()?;
    Some(String::from_utf8_lossy(&start).into_owned())
}

fn id_in(text: &str) -> Option<String> {
    text.lines().find_map(|line| line.strip_prefix("guid:")).map(|id| id.trim().to_string())
}

/// `part` of `{fileID: 0, guid: abc, type: 3}`.
fn field<'a>(text: &'a str, part: &str) -> Option<&'a str> {
    text.trim().trim_matches(['{', '}']).split(',').find_map(|pair| {
        let (name, value) = pair.split_once(':')?;
        (name.trim() == part).then_some(value.trim())
    })
}

fn number(text: &str, part: &str) -> Option<f64> {
    field(text, part)?.parse().ok()
}

/// Which material (by id) stands for which one in the model.
fn links(meta: &str) -> Vec<(String, String)> {
    let mut all = Vec::new();
    let mut open: Option<String> = None;
    let mut material = false;
    for line in meta.lines().map(str::trim) {
        if line == "materials:" {
            break;
        }
        if let Some(kind) = line.strip_prefix("type: ") {
            material = kind == "UnityEngine:Material";
        } else if let Some(name) = line.strip_prefix("name: ") {
            open = material.then(|| name.trim_matches(['\'', '"']).to_string());
        } else if let Some(target) = line.strip_prefix("second: ") {
            if let (Some(name), Some(id)) = (open.take(), field(target, "guid")) {
                all.push((name, id.to_string()));
            }
        }
    }
    all
}

/// What a texture slot of a shader is for.
fn map_of(slot: &str) -> Option<Map> {
    Some(match slot {
        "_BaseMap" | "_BaseColorMap" | "_MainTex" => Map::BaseColor,
        "_BumpMap" | "_NormalMap" => Map::NormalGl,
        "_MetallicGlossMap" => Map::MetallicSmoothness,
        "_SpecGlossMap" => Map::SpecularSmoothness,
        "_MaskMap" => Map::MaskMap,
        "_OcclusionMap" => Map::Occlusion,
        "_EmissionMap" | "_EmissiveColorMap" => Map::Emission,
        "_ParallaxMap" | "_HeightMap" => Map::Height,
        // Those lie over the others, and nothing but Unity knows how.
        _ if slot.contains("Detail") || slot.starts_with("unity_") => return None,
        _ => match guess(slot.trim_start_matches('_'))?.map {
            // Unity's normal maps are all alike.
            map if map.is_normal() => Map::NormalGl,
            map => map,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const META: &str = "guid: aaa\nModelImporter:\n  externalObjects:\n  - first:\n      type: UnityEngine:Material\n      name: Skin\n    second: {fileID: 2100000, guid: bbb, type: 2}\n  materials:\n    name: no\n";
    const MATERIAL: &str = "Material:\n  m_SavedProperties:\n    m_TexEnvs:\n    - _BumpMap:\n        m_Texture: {fileID: 2800000, guid: nnn, type: 3}\n        m_Scale: {x: 2, y: 3}\n    - _MainTex:\n        m_Texture: {fileID: 2800000, guid: ccc, type: 3}\n        m_Scale: {x: 1, y: 1}\n    - _Odd:\n        m_Texture: {fileID: 2800000, guid: nnn, type: 3}\n    - _EmissionMap:\n        m_Texture: {fileID: 0}\n    m_Floats:\n    - _Cutoff: 0.4\n    - _Mode: 1\n    m_Colors:\n    - _Color: {r: 1, g: 0.5, b: 0, a: 1}\n";

    #[test]
    fn a_model_gets_the_material_that_unity_gives_it() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        write("fox.fbx", "");
        write("fox.fbx.meta", META);
        write("Fur.mat", MATERIAL);
        write("Fur.mat.meta", "fileFormatVersion: 2\nguid: bbb\n");
        write("fur.png.meta", "fileFormatVersion: 2\nguid: ccc\n");
        write("bumps.png.meta", "fileFormatVersion: 2\nguid: nnn\n");
        let index = Index::of(root);
        let all = index.dress(root, &root.join("fox.fbx"), &[]);
        assert_eq!(all.len(), 1);
        let dress = &all[0];
        assert_eq!((dress.name.as_str(), dress.color, dress.cutoff), ("Skin", Some([1.0, 0.5, 0.0, 1.0]), Some(0.4)));
        assert_eq!(dress.textures, [
            Texture { map: Map::NormalGl, path: "bumps.png".into(), scale: [2.0, 3.0] },
            Texture { map: Map::BaseColor, path: "fur.png".into(), scale: [1.0, 1.0] },
        ]);
        // A material that is called the same, without a link.
        assert_eq!(index.dress(root, &root.join("fox.fbx"), &["fur".into()]).len(), 1);
    }
}
