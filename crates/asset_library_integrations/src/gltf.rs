//! Reading what a glTF file asks for, and putting all of its files into one GLB.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base64::Engine;
use image::DynamicImage;
use asset_library_core::maps::Map;
use asset_library_core::pictures::open;
use asset_library_core::{Error, Result};
use serde_json::{json, Value};

use crate::pictures::png;
use crate::textures::Look;
use crate::Item;

const JSON: u32 = 0x4E4F_534A;
const BIN: u32 = 0x004E_4942;
const WEBP: &str = "EXT_texture_webp";

/// A glTF file, opened but not yet read further.
pub struct Document {
    pub json: Value,
    /// The data inside of a GLB.
    bin: Vec<u8>,
    folder: PathBuf,
}

fn damaged(path: &Path) -> Error {
    Error::File(format!("{} is damaged.", path.display()))
}

fn list<'a>(json: &'a Value, name: &str) -> &'a [Value] {
    json[name].as_array().map_or(&[], Vec::as_slice)
}

fn words<'a>(json: &'a Value, name: &str) -> Vec<&'a str> {
    list(json, name).iter().filter_map(Value::as_str).collect()
}

/// The entry of a list, made if there is no list yet.
fn entry(json: &mut Value, name: &str) -> Vec<Value> {
    match json[name].take() {
        Value::Array(list) => list,
        _ => Vec::new(),
    }
}

impl Document {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(|error| Error::file("open", path, error))?;
        let number = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
        let (mut text, mut bin) = (None, Vec::new());
        if bytes.starts_with(b"glTF") {
            let mut at = 12;
            while let (Some(length), Some(kind)) = (number(at), number(at + 4)) {
                let part = bytes.get(at + 8..at + 8 + length as usize).ok_or_else(|| damaged(path))?;
                match kind {
                    JSON if text.is_none() => text = Some(part),
                    BIN if bin.is_empty() => bin = part.to_vec(),
                    _ => {}
                }
                at += 8 + length as usize;
            }
        } else {
            text = Some(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes));
        }
        let json = text.and_then(|text| serde_json::from_slice(text).ok()).ok_or_else(|| damaged(path))?;
        Ok(Self { json, bin, folder: path.parent().unwrap_or(Path::new("")).into() })
    }

    pub fn version(&self) -> &str {
        self.json["asset"]["version"].as_str().unwrap_or("1.0")
    }

    pub fn required(&self) -> Vec<&str> {
        words(&self.json, "extensionsRequired")
    }

    pub fn used(&self) -> Vec<&str> {
        words(&self.json, "extensionsUsed")
    }

    pub fn has(&self, list_name: &str) -> bool {
        !list(&self.json, list_name).is_empty()
    }

    pub fn has_shape_keys(&self) -> bool {
        let meshes = list(&self.json, "meshes").iter();
        meshes.flat_map(|mesh| list(mesh, "primitives")).any(|part| !list(part, "targets").is_empty())
    }

    /// Whether a map of a material lies on other texture coordinates than its main texture.
    pub fn mixes_coordinates(&self) -> bool {
        list(&self.json, "materials").iter().any(|material| {
            let pbr = &material["pbrMetallicRoughness"];
            let maps = [
                &pbr["baseColorTexture"],
                &pbr["metallicRoughnessTexture"],
                &material["normalTexture"],
                &material["occlusionTexture"],
                &material["emissiveTexture"],
            ];
            let sets: Vec<u64> = maps
                .into_iter()
                .filter(|map| map.is_object())
                .map(|map| map["texCoord"].as_u64().unwrap_or(0))
                .collect();
            sets.iter().any(|set| *set != sets[0])
        })
    }

    /// Whether there are files besides this one, or pictures that few programs can read.
    pub fn needs_packing(&self) -> bool {
        let outside = |entry: &Value| entry["uri"].is_string();
        let odd = |image: &Value| {
            let kind = image["mimeType"].as_str();
            kind.is_some_and(|kind| kind != "image/png" && kind != "image/jpeg")
        };
        list(&self.json, "buffers").iter().any(outside) || list(&self.json, "images").iter().any(|image| outside(image) || odd(image))
    }

    /// The files that it names, as they are written there.
    fn named(&self, name: &str) -> impl Iterator<Item = String> + '_ {
        let uris = list(&self.json, name).iter().filter_map(|entry| entry["uri"].as_str());
        uris.filter(|uri| !uri.starts_with("data:")).map(decode)
    }

    /// Named files that cannot be found: data, without which there is no model, and pictures.
    pub fn missing(&self, links: &HashMap<String, PathBuf>) -> (Vec<String>, Vec<String>) {
        let gone = |name: &str| -> Vec<String> {
            self.named(name).filter(|uri| find(&self.folder, uri, links).is_none()).collect()
        };
        (gone("buffers"), gone("images"))
    }
}

/// The name that Blender gives to a material without one.
fn name_of(material: &Value, index: usize) -> String {
    material["name"].as_str().filter(|name| !name.is_empty()).map_or_else(|| format!("Material_{index}"), str::to_string)
}

impl Document {
    /// The materials of a model. Pictures inside of the file go into `folder`.
    pub fn looks(item: &Item, folder: &Path) -> Result<Vec<Look>> {
        let from = PathBuf::from(&item.details.full_path);
        let document = Self::read(&from)?;
        let folder = folder.join(item.details.asset.id.to_string());
        let pack = Pack { from, links: item.links.clone() };
        let pictures = list(&document.json, "images").iter().enumerate();
        let pictures: Vec<Option<PathBuf>> = pictures
            .map(|(index, image)| document.picture_file(&pack, image, &folder.join(format!("{index}"))).ok())
            .collect();
        let picture = |map: &Value| {
            let texture = &document.json["textures"][map["index"].as_u64()? as usize];
            let source = texture["source"].as_u64().or(texture["extensions"][WEBP]["source"].as_u64())?;
            pictures.get(source as usize)?.clone()
        };
        let materials = list(&document.json, "materials").iter().enumerate();
        let painted = document.painted();
        let looks = materials.map(|(index, material)| Look {
            painted: painted.contains(&(index as u64)),
            ..look(material, name_of(material, index), &picture)
        });
        Ok(looks.collect())
    }

    /// The materials of shapes whose points have colors.
    fn painted(&self) -> Vec<u64> {
        let shapes = list(&self.json, "meshes").iter().flat_map(|mesh| list(mesh, "primitives"));
        let painted = shapes.filter(|shape| !shape["attributes"]["COLOR_0"].is_null());
        painted.filter_map(|shape| shape["material"].as_u64()).collect()
    }

    /// Where a picture is as a file. One that is inside of the model is written to `to`.
    fn picture_file(&self, pack: &Pack, image: &Value, to: &Path) -> Result<PathBuf> {
        let lost = || damaged(&pack.from);
        let bytes = match (image["uri"].as_str(), image["bufferView"].as_u64()) {
            (Some(uri), _) if !uri.starts_with("data:") => {
                return find(&self.folder, &decode(uri), &pack.links).ok_or_else(lost);
            }
            (Some(uri), _) => pack.load(&self.folder, uri)?,
            (None, Some(view)) => {
                let view = &self.json["bufferViews"][view as usize];
                let number = |name: &str| view[name].as_u64().unwrap_or(0) as usize;
                let start = number("byteOffset");
                let buffer = &self.json["buffers"][number("buffer")];
                let data = match buffer["uri"].as_str() {
                    Some(uri) => pack.load(&self.folder, uri)?,
                    None => self.bin.clone(),
                };
                data.get(start..start + number("byteLength")).ok_or_else(lost)?.to_vec()
            }
            (None, None) => return Err(lost()),
        };
        let (bytes, ending) = match &bytes {
            bytes if bytes.starts_with(b"\x89PNG") => (bytes.clone(), "png"),
            bytes if bytes.starts_with(b"\xFF\xD8\xFF") => (bytes.clone(), "jpg"),
            other => (convert(other, &pack.from)?, "png"),
        };
        let to = to.with_extension(ending);
        let write = || {
            std::fs::create_dir_all(to.parent().unwrap_or(&to))?;
            std::fs::write(&to, &bytes)
        };
        write().map_err(|error| Error::file("write", &to, error))?;
        Ok(to)
    }
}

/// A material of glTF in the words that all programs share.
fn look(material: &Value, name: String, picture: &dyn Fn(&Value) -> Option<PathBuf>) -> Look {
    let pbr = &material["pbrMetallicRoughness"];
    let numbers = |value: &Value| value.as_array().map(|all| all.iter().filter_map(Value::as_f64).collect::<Vec<_>>());
    let surface = picture(&pbr["metallicRoughnessTexture"]);
    let occlusion = picture(&material["occlusionTexture"]);
    let maps = match (surface, occlusion) {
        (Some(surface), Some(occlusion)) if surface == occlusion => vec![(Map::Orm, Some(surface))],
        // Occlusion is in the red of its picture, whatever else is in there.
        (surface, occlusion) => vec![(Map::MetallicRoughness, surface), (Map::Occlusion, occlusion)],
    };
    let single = [
        (Map::BaseColor, picture(&pbr["baseColorTexture"])),
        (Map::NormalGl, picture(&material["normalTexture"])),
        (Map::Emission, picture(&material["emissiveTexture"])),
    ];
    let textures = single.into_iter().chain(maps).filter_map(|(map, file)| Some((map, file?, None))).collect();
    let mode = material["alphaMode"].as_str().unwrap_or("OPAQUE");
    let strength = material["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"].as_f64().unwrap_or(1.0);
    let repeat = numbers(&pbr["baseColorTexture"]["extensions"]["KHR_texture_transform"]["scale"]);
    Look {
        name,
        painted: false,
        textures,
        color: numbers(&pbr["baseColorFactor"]).and_then(|color| color.try_into().ok()),
        metallic: Some(pbr["metallicFactor"].as_f64().unwrap_or(1.0)),
        roughness: Some(pbr["roughnessFactor"].as_f64().unwrap_or(1.0)),
        cutoff: (mode == "MASK").then(|| material["alphaCutoff"].as_f64().unwrap_or(0.5)),
        transparent: mode == "BLEND",
        scale: repeat.and_then(|scale| scale.try_into().ok()),
        emission: numbers(&material["emissiveFactor"])
            .and_then(|light| <[f64; 3]>::try_from(light).ok())
            .map(|light| light.map(|part| part * strength)),
    }
}

/// `red%20brick.png` is "red brick.png".
fn decode(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = uri.get(at + 1..at + 3).and_then(|code| u8::from_str_radix(code, 16).ok());
        match code.filter(|_| bytes[at] == b'%') {
            Some(byte) => {
                out.push(byte);
                at += 3;
            }
            None => {
                out.push(bytes[at]);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Where a named file is: at its place, or where the library knows one of that name.
fn find(folder: &Path, uri: &str, links: &HashMap<String, PathBuf>) -> Option<PathBuf> {
    let name = uri.rsplit(['/', '\\']).next().unwrap_or(uri);
    // A model from the internet must not pull in private files.
    let is_inside = !uri.contains(':') && !uri.starts_with(['/', '\\']);
    let there = folder.join(uri);
    if is_inside && there.is_file() {
        return Some(there);
    }
    links.get(&name.to_lowercase()).filter(|path| path.is_file()).cloned()
}

/// What to put into one GLB.
#[derive(Debug, Clone)]
pub struct Pack {
    pub from: PathBuf,
    pub links: HashMap<String, PathBuf>,
}

/// Bytes that views of the model point into.
struct Data {
    bytes: Vec<u8>,
    views: Vec<Value>,
}

impl Data {
    fn align(&mut self) {
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
    }

    fn add(&mut self, bytes: &[u8]) -> usize {
        self.align();
        self.views.push(json!({ "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len() }));
        self.bytes.extend_from_slice(bytes);
        self.views.len() - 1
    }
}

impl Pack {
    fn load(&self, folder: &Path, uri: &str) -> Result<Vec<u8>> {
        if let Some(data) = uri.strip_prefix("data:") {
            let text = data.split_once(";base64,").map(|(_, text)| text);
            let bytes = text.and_then(|text| base64::engine::general_purpose::STANDARD.decode(text.trim()).ok());
            return bytes.ok_or_else(|| damaged(&self.from));
        }
        let uri = decode(uri);
        let path = find(folder, &uri, &self.links);
        let path = path.ok_or_else(|| Error::NotFound(format!("The model needs {uri}, which is missing.")))?;
        std::fs::read(&path).map_err(|error| Error::file("open", &path, error))
    }

    /// The bytes of a picture that every program can read. A lost one is white.
    fn picture(&self, folder: &Path, uri: &str) -> Result<Vec<u8>> {
        let bytes = match self.load(folder, uri) {
            Ok(bytes) => bytes,
            Err(Error::NotFound(_)) => return png(&white()),
            Err(error) => return Err(error),
        };
        if is_common(&bytes) {
            return Ok(bytes);
        }
        // Formats such as TGA are only known by the name of their file.
        match find(folder, &decode(uri), &self.links) {
            Some(path) if !uri.starts_with("data:") => png(&open(&path)?),
            _ => convert(&bytes, &self.from),
        }
    }

    pub fn make(&self) -> Result<Vec<u8>> {
        let Document { mut json, bin, folder } = Document::read(&self.from)?;
        let mut data = Data { bytes: Vec::new(), views: entry(&mut json, "bufferViews") };
        let mut starts = Vec::new();
        for (index, buffer) in entry(&mut json, "buffers").iter().enumerate() {
            data.align();
            starts.push(data.bytes.len());
            match buffer["uri"].as_str() {
                Some(uri) => data.bytes.extend(self.load(&folder, uri)?),
                None if index == 0 => data.bytes.extend_from_slice(&bin),
                None => return Err(damaged(&self.from)),
            }
        }
        for view in &mut data.views {
            let start = view["buffer"].as_u64().and_then(|at| starts.get(at as usize));
            let start = *start.ok_or_else(|| damaged(&self.from))? as u64;
            view["byteOffset"] = json!(view["byteOffset"].as_u64().unwrap_or(0) + start);
            view["buffer"] = json!(0);
        }
        let mut images = entry(&mut json, "images");
        for image in &mut images {
            let bytes = match (image["uri"].as_str(), image["bufferView"].as_u64()) {
                (Some(uri), _) => self.picture(&folder, uri)?,
                (None, Some(view)) => {
                    let view = data.views.get(view as usize).ok_or_else(|| damaged(&self.from))?;
                    let number = |name: &str| view[name].as_u64().unwrap_or(0) as usize;
                    let (start, length) = (number("byteOffset"), number("byteLength"));
                    let bytes = data.bytes.get(start..start + length).ok_or_else(|| damaged(&self.from))?;
                    if is_common(bytes) {
                        continue;
                    }
                    convert(bytes, &self.from)?
                }
                (None, None) => continue,
            };
            let kind = if bytes.starts_with(b"\x89PNG") { "image/png" } else { "image/jpeg" };
            let view = data.add(&bytes);
            let Some(image) = image.as_object_mut() else { return Err(damaged(&self.from)) };
            image.remove("uri");
            image.insert("bufferView".into(), json!(view));
            image.insert("mimeType".into(), json!(kind));
        }
        put(&mut json, "images", images);
        forget_webp(&mut json);
        data.align();
        if !data.bytes.is_empty() {
            json["buffers"] = json!([{ "byteLength": data.bytes.len() }]);
        }
        put(&mut json, "bufferViews", data.views);
        glb(&json, &data.bytes).ok_or_else(|| Error::Invalid("The model is larger than 4 GB, which a GLB cannot be.".into()))
    }
}

/// Empty lists are against the rules of glTF.
fn put(json: &mut Value, name: &str, list: Vec<Value>) {
    let Some(json) = json.as_object_mut() else { return };
    match list.is_empty() {
        true => json.remove(name),
        false => json.insert(name.into(), Value::Array(list)),
    };
}

/// After its pictures became PNG files, the extension for WebP has no use any more.
fn forget_webp(json: &mut Value) {
    let mut textures = entry(json, "textures");
    for texture in &mut textures {
        let source = texture["extensions"][WEBP]["source"].clone();
        let Some(texture) = texture.as_object_mut() else { continue };
        if source.is_number() {
            texture.insert("source".into(), source);
        }
        let mut others = texture.get("extensions").and_then(Value::as_object).cloned().unwrap_or_default();
        others.remove(WEBP);
        match others.is_empty() {
            true => texture.remove("extensions"),
            false => texture.insert("extensions".into(), Value::Object(others)),
        };
    }
    put(json, "textures", textures);
    for name in ["extensionsUsed", "extensionsRequired"] {
        let left = entry(json, name).into_iter().filter(|extension| extension != WEBP).collect();
        put(json, name, left);
    }
}

fn is_common(bytes: &[u8]) -> bool {
    bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xFF\xD8\xFF")
}

fn convert(bytes: &[u8], from: &Path) -> Result<Vec<u8>> {
    png(&asset_library_core::pictures::decode(bytes).map_err(|error| Error::file("read a picture inside of", from, error))?)
}

fn white() -> DynamicImage {
    image::RgbImage::from_pixel(4, 4, image::Rgb([255; 3])).into()
}

fn glb(json: &Value, data: &[u8]) -> Option<Vec<u8>> {
    let mut text = json.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let rest = if data.is_empty() { 0 } else { 8 + data.len() };
    let length = u32::try_from(12 + 8 + text.len() + rest).ok()?;
    let mut out = Vec::with_capacity(length as usize);
    let number = |out: &mut Vec<u8>, value: u32| out.extend(value.to_le_bytes());
    out.extend(b"glTF");
    number(&mut out, 2);
    number(&mut out, length);
    number(&mut out, text.len() as u32);
    number(&mut out, JSON);
    out.extend(&text);
    if !data.is_empty() {
        number(&mut out, data.len() as u32);
        number(&mut out, BIN);
        out.extend(data);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_files_of_a_model_go_into_one() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);
        std::fs::write(at("data one.bin"), [1, 2, 3, 4, 5, 6]).unwrap();
        image::RgbImage::from_pixel(2, 2, image::Rgb([9, 8, 7])).save(at("skin.png")).unwrap();
        let text = json!({
            "asset": { "version": "2.0" },
            "extensionsUsed": [WEBP, "KHR_materials_unlit"],
            "extensionsRequired": [WEBP],
            "buffers": [
                { "uri": "data%20one.bin", "byteLength": 6 },
                { "uri": "data:application/octet-stream;base64,BwgJ", "byteLength": 3 },
            ],
            "bufferViews": [{ "buffer": 0, "byteLength": 6 }, { "buffer": 1, "byteOffset": 1, "byteLength": 2 }],
            "images": [{ "uri": "skin.png" }, { "uri": "gone.tga" }],
            "textures": [{ "extensions": { WEBP: { "source": 0 } } }],
        });
        std::fs::write(at("a.gltf"), text.to_string()).unwrap();
        let from = at("a.gltf");
        let document = Document::read(&from).unwrap();
        assert!(document.needs_packing());
        assert_eq!(document.missing(&HashMap::new()), (vec![], vec!["gone.tga".to_string()]));
        std::fs::write(at("a.glb"), Pack { from, links: HashMap::new() }.make().unwrap()).unwrap();

        let packed = Document::read(&at("a.glb")).unwrap();
        assert!(!packed.needs_packing());
        assert!(packed.required().is_empty());
        assert_eq!(packed.used(), ["KHR_materials_unlit"]);
        assert_eq!(packed.json["textures"][0], json!({ "source": 0 }));
        let bytes = |view: usize| {
            let view = &packed.json["bufferViews"][view];
            let start = view["byteOffset"].as_u64().unwrap() as usize;
            &packed.bin[start..start + view["byteLength"].as_u64().unwrap() as usize]
        };
        assert_eq!(bytes(0), [1, 2, 3, 4, 5, 6]);
        assert_eq!(bytes(1), [8, 9]);
        assert_eq!(image::load_from_memory(bytes(2)).unwrap().to_rgb8().get_pixel(0, 0).0, [9, 8, 7]);
        assert_eq!(image::load_from_memory(bytes(3)).unwrap().to_rgb8().get_pixel(0, 0).0, [255; 3]);
    }
}
