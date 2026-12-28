//! What a single file is: its real format, its size in pixels, what other files
//! it needs, and which category that makes.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::formats::{Family, Format, Kind, HEAD};
use crate::words;

/// Larger descriptions of a glTF are not read. They have their data inside, and
/// so name no other files.
const LARGEST_JSON: u64 = 256 << 20;
/// An OBJ names its materials at the start, before the points.
const OBJ_START: u64 = 256 << 10;
const LARGEST_MTL: u64 = 16 << 20;

/// How the content of a file fits its ending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Ok,
    /// The format has no sign to go by.
    Unchecked,
    /// Something else, with the wrong ending.
    Mismatch,
    Empty,
    Unreadable,
    /// Only in the cloud. Reading it would download it.
    Cloud,
}

impl Content {
    pub fn key(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Unchecked => "unchecked",
            Self::Mismatch => "mismatch",
            Self::Empty => "empty",
            Self::Unreadable => "unreadable",
            Self::Cloud => "cloud",
        }
    }
}

#[derive(Debug)]
pub struct Facts {
    pub content: Content,
    pub pixels: Option<(u32, u32)>,
    /// Files that this one names, relative to the root and with `/`.
    pub needs: BTreeSet<String>,
    /// Why something could not be read, for the list of problems.
    pub problem: Option<String>,
}

impl Facts {
    pub fn unread(content: Content) -> Self {
        Self { content, pixels: None, needs: BTreeSet::new(), problem: None }
    }
}

/// Opens a file and looks at it. `path` is relative to `root`, with `/`.
pub fn look(root: &Path, path: &str, format: &'static Format) -> Facts {
    let full = root.join(path);
    let mut facts = Facts::unread(Content::Unchecked);
    let head = match File::open(&full).and_then(|mut file| read_head(&mut file)) {
        Ok(head) => head,
        Err(error) => {
            facts.content = Content::Unreadable;
            facts.problem = Some(error.to_string());
            return facts;
        }
    };
    if head.is_empty() {
        facts.content = Content::Empty;
        return facts;
    }
    match format.fits(&head) {
        Some(true) => facts.content = Content::Ok,
        Some(false) => {
            facts.content = Content::Mismatch;
            facts.problem = Some(match Format::detect(&head) {
                Some(real) => format!("is named {} but is {}", format.label, real.label),
                None => format!("does not look like {}", format.label),
            });
        }
        None => {}
    }
    if format.family == Family::Picture {
        // It goes by the content, so a wrong ending does no harm here.
        facts.pixels = imagesize::size(&full)
            .ok()
            .and_then(|size| Some((size.width.try_into().ok()?, size.height.try_into().ok()?)));
    }
    if facts.content != Content::Mismatch {
        let named = match format.id {
            "gltf" => named_by_gltf(&full),
            "glb" => named_by_glb(&full),
            "obj" => read_start(&full, OBJ_START).map(|text| named_by_obj(&text)),
            "mtl" => read_start(&full, LARGEST_MTL).map(|text| named_by_mtl(&text)),
            _ => Ok(Vec::new()),
        };
        match named {
            Ok(named) => {
                let places = named.iter().filter_map(|name| place(root, path, name));
                facts.needs = places.collect();
            }
            Err(error) => facts.problem = Some(error.to_string()),
        }
    }
    facts
}

fn read_head(file: &mut File) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::with_capacity(HEAD);
    file.take(HEAD as u64).read_to_end(&mut head)?;
    Ok(head)
}

fn read_start(path: &Path, most: u64) -> std::io::Result<String> {
    let mut bytes = Vec::new();
    File::open(path)?.take(most).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn named_by_gltf(path: &Path) -> std::io::Result<Vec<String>> {
    if std::fs::metadata(path)?.len() > LARGEST_JSON {
        return Ok(Vec::new());
    }
    let bytes = std::fs::read(path)?;
    named_in_json(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes))
}

/// A GLB has a header of 12 bytes, then the length and the kind of its first
/// part, which is the description.
fn named_by_glb(path: &Path) -> std::io::Result<Vec<String>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(12))?;
    let mut head = [0; 8];
    file.read_exact(&mut head)?;
    let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as u64;
    if &head[4..] != b"JSON" || length > LARGEST_JSON {
        return Ok(Vec::new());
    }
    let mut json = Vec::new();
    file.take(length).read_to_end(&mut json)?;
    named_in_json(&json)
}

fn named_in_json(json: &[u8]) -> std::io::Result<Vec<String>> {
    #[derive(serde::Deserialize)]
    struct Named {
        uri: Option<String>,
    }
    #[derive(serde::Deserialize)]
    struct Description {
        #[serde(default)]
        buffers: Vec<Named>,
        #[serde(default)]
        images: Vec<Named>,
    }
    let all: Description = serde_json::from_slice(json)?;
    let named = all.buffers.into_iter().chain(all.images);
    Ok(named
        .filter_map(|named| named.uri)
        .filter(|uri| !uri.starts_with("data:"))
        .map(|uri| decode_percent(&uri))
        .collect())
}

/// `red%20brick.png` is "red brick.png".
fn decode_percent(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let code = bytes.get(at + 1..at + 3);
        let code = code.and_then(|code| std::str::from_utf8(code).ok());
        let code = code.and_then(|code| u8::from_str_radix(code, 16).ok());
        match (bytes[at], code) {
            (b'%', Some(code)) => {
                out.push(code);
                at += 3;
            }
            (byte, _) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| uri.into())
}

fn named_by_obj(text: &str) -> Vec<String> {
    let named = text.lines().filter_map(|line| line.trim().strip_prefix("mtllib"));
    named
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect()
}

fn named_by_mtl(text: &str) -> Vec<String> {
    const PICTURES: [&str; 6] = ["bump", "disp", "decal", "refl", "norm", "map_"];
    let mut named = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let Some((key, rest)) = line.split_once(char::is_whitespace) else {
            continue;
        };
        let key = key.to_ascii_lowercase();
        if PICTURES.iter().any(|picture| key.starts_with(picture)) {
            let name = after_options(rest);
            if !name.is_empty() {
                named.push(name.to_string());
            }
        }
    }
    named
}

/// Leaves out what stands before the file name, such as `-bm 0.5 -s 1 1 1`.
/// The name itself may have spaces.
fn after_options(mut rest: &str) -> &str {
    loop {
        rest = rest.trim_start();
        if !rest.starts_with('-') {
            return rest.trim_end();
        }
        let (option, mut after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        // Up to three numbers, or one word.
        let most = match option {
            "-o" | "-s" | "-t" => 3,
            "-mm" => 2,
            _ => 1,
        };
        for count in 0..most {
            let (value, further) = after.trim_start().split_once(char::is_whitespace).unwrap_or(("", ""));
            if value.is_empty() || (count > 0 && value.parse::<f32>().is_err()) {
                break;
            }
            after = further;
        }
        rest = after;
    }
}

/// Where a file is that `from` names, relative to the root. `None` if it exists
/// outside of the root, where it cannot be part of the library.
fn place(root: &Path, from: &str, name: &str) -> Option<String> {
    let name = name.replace('\\', "/");
    let folder = from.rsplit_once('/').map_or("", |(folder, _)| folder);
    // Whole paths are from the computer where the file was made.
    let whole = name.starts_with('/') || name.contains(':');
    let name = if whole { name.rsplit('/').next()? } else { &name };
    let mut parts: Vec<&str> = folder.split('/').filter(|part| !part.is_empty()).collect();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.pop().is_none() {
                    let full = root.join(folder).join(name);
                    return (!full.exists()).then(|| name.to_string());
                }
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// An environment is a whole sphere on one picture.
fn is_panorama((width, height): (u32, u32)) -> bool {
    width == height.saturating_mul(2) && width >= 512
}

/// The category of an asset, going by format, place, name and size. `None` for
/// files that are no asset of their own.
pub fn kind_of(format: &Format, path: &str, pixels: Option<(u32, u32)>) -> Option<Kind> {
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
    let name = file.rsplit_once('.').map_or(file, |(name, _)| name);
    let in_name = words::split(name);
    let in_folder = words::split(folder);
    let named = |all: &[&str]| in_name.iter().any(|word| all.contains(&word.as_str()));
    let inside = |all: &[&str]| in_folder.iter().any(|word| all.contains(&word.as_str()));

    const DECAL: [&str; 2] = ["decal", "decals"];
    const SKY: [&str; 6] = ["hdri", "hdris", "hdr", "panorama", "skybox", "environment"];
    const REFERENCE: [&str; 5] = ["reference", "references", "ref", "refs", "moodboard"];
    const MOVES: [&str; 6] = ["animation", "animations", "anim", "anims", "mocap", "motion"];
    const SCENES: [&str; 2] = ["scene", "scenes"];
    // Maps of a material can be twice as wide as high too.
    const MAPS: [&str; 14] = [
        "normal", "nor", "nrm", "roughness", "rough", "metallic", "metalness", "displacement",
        "disp", "height", "ao", "albedo", "diffuse", "opacity",
    ];

    Some(match format.family {
        Family::Support => return None,
        Family::Scene => Kind::Scene,
        Family::Material => Kind::Material,
        Family::Animation => Kind::Animation,
        Family::Audio => Kind::Audio,
        // "hero@run.fbx" is how Unity names a movement of "hero.fbx".
        Family::Model if inside(&MOVES) || (format.id == "fbx" && name.contains('@')) => {
            Kind::Animation
        }
        Family::Model if inside(&SCENES) => Kind::Scene,
        Family::Model => Kind::Model,
        Family::Picture => {
            let panorama = pixels.is_some_and(is_panorama);
            let sky = named(&SKY) || inside(&SKY);
            if named(&DECAL) || inside(&DECAL) {
                Kind::Decal
            } else if named(&REFERENCE) || inside(&REFERENCE) {
                Kind::Reference
            } else if format.id == "hdr" || (panorama && !named(&MAPS) && (format.id == "exr" || sky)) {
                Kind::Hdri
            } else {
                Kind::Texture
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(path: &str, pixels: Option<(u32, u32)>) -> Option<Kind> {
        kind_of(Format::of(path).unwrap(), path, pixels)
    }

    #[test]
    fn categories_come_from_name_place_and_size() {
        let wide = Some((4096, 2048));
        assert_eq!(kind("props/chair.glb", None), Some(Kind::Model));
        assert_eq!(kind("hero@run.fbx", None), Some(Kind::Animation));
        assert_eq!(kind("Animations/run.fbx", None), Some(Kind::Animation));
        assert_eq!(kind("sky/dawn.exr", wide), Some(Kind::Hdri));
        assert_eq!(kind("wood/wood_disp_4k.exr", wide), Some(Kind::Texture));
        assert_eq!(kind("wood/wood_nor.exr", Some((2048, 2048))), Some(Kind::Texture));
        assert_eq!(kind("hdri/dawn.jpg", wide), Some(Kind::Hdri));
        assert_eq!(kind("photo.jpg", wide), Some(Kind::Texture));
        assert_eq!(kind("LeakDecal_03.png", None), Some(Kind::Decal));
        assert_eq!(kind("castle/refs/tower.jpg", None), Some(Kind::Reference));
        assert_eq!(kind("chair.bin", None), None);
        assert_eq!(kind("chair.blend", None), Some(Kind::Scene));
    }

    #[test]
    fn mtl_names_pictures_after_options() {
        let text = "newmtl a\nmap_Kd -s 1 1 1 wood grain.png\nbump -bm 0.5 n.png\nKd 1 0 0\nmap_d -o 1 leaf.png";
        assert_eq!(named_by_mtl(text), ["wood grain.png", "n.png", "leaf.png"]);
    }

    #[test]
    fn places_stay_inside_the_root() {
        let root = Path::new("does-not-exist");
        let at = |from, name| place(root, from, name);
        assert_eq!(at("a/b/c.gltf", "../t/x.png").as_deref(), Some("a/t/x.png"));
        assert_eq!(at("c.gltf", "./x.bin").as_deref(), Some("x.bin"));
        assert_eq!(at("a/c.mtl", "C:\\Users\\me\\x.png").as_deref(), Some("a/x.png"));
        assert_eq!(at("c.gltf", "../x.png").as_deref(), Some("../x.png"));
    }

    #[test]
    fn percent_signs_are_decoded() {
        assert_eq!(decode_percent("red%20brick.png"), "red brick.png");
        assert_eq!(decode_percent("100%.png"), "100%.png");
        assert_eq!(decode_percent("t%C3%BCr.png"), "tür.png");
    }
}
