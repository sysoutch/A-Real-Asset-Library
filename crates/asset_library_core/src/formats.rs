//! The formats that the app knows. A new one needs a line in [`FORMATS`], and if
//! its files start in a known way, an arm in [`Format::fits`].

use serde::{Deserialize, Serialize};

/// The category of an asset, as the user sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Model,
    Material,
    Texture,
    Hdri,
    Decal,
    Scene,
    Animation,
    Audio,
    Reference,
}

impl Kind {
    pub const ALL: [Self; 9] = [
        Self::Model,
        Self::Material,
        Self::Texture,
        Self::Hdri,
        Self::Decal,
        Self::Scene,
        Self::Animation,
        Self::Audio,
        Self::Reference,
    ];

    /// The name in the database.
    pub fn key(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Material => "material",
            Self::Texture => "texture",
            Self::Hdri => "hdri",
            Self::Decal => "decal",
            Self::Scene => "scene",
            Self::Animation => "animation",
            Self::Audio => "audio",
            Self::Reference => "reference",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.key() == key)
    }
}

/// What files of a format are good for. The category also depends on where a
/// file is and what it is called, see [`crate::identify::kind_of`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Model,
    Scene,
    Picture,
    Material,
    Animation,
    Audio,
    /// Only means something together with the file that names it.
    Support,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Format {
    /// Its name in the database, which is also its usual ending.
    pub id: &'static str,
    pub label: &'static str,
    pub endings: &'static [&'static str],
    pub family: Family,
}

const fn format(
    id: &'static str,
    label: &'static str,
    endings: &'static [&'static str],
    family: Family,
) -> Format {
    Format { id, label, endings, family }
}

pub const FORMATS: &[Format] = &[
    format("glb", "GLB", &["glb"], Family::Model),
    format("gltf", "glTF", &["gltf"], Family::Model),
    format("fbx", "FBX", &["fbx"], Family::Model),
    format("obj", "OBJ", &["obj"], Family::Model),
    format("stl", "STL", &["stl"], Family::Model),
    format("usd", "USD", &["usd", "usda", "usdc"], Family::Model),
    format("usdz", "USDZ", &["usdz"], Family::Model),
    format("ply", "PLY", &["ply"], Family::Model),
    format("dae", "Collada", &["dae"], Family::Model),
    format("abc", "Alembic", &["abc"], Family::Model),
    format("blend", "Blender", &["blend"], Family::Scene),
    format("max", "3ds Max", &["max"], Family::Scene),
    format("c4d", "Cinema 4D", &["c4d"], Family::Scene),
    format("skp", "SketchUp", &["skp"], Family::Scene),
    format("png", "PNG", &["png"], Family::Picture),
    format("jpg", "JPEG", &["jpg", "jpeg"], Family::Picture),
    format("tiff", "TIFF", &["tif", "tiff"], Family::Picture),
    format("exr", "OpenEXR", &["exr"], Family::Picture),
    format("hdr", "Radiance HDR", &["hdr"], Family::Picture),
    format("tga", "TGA", &["tga"], Family::Picture),
    format("bmp", "BMP", &["bmp"], Family::Picture),
    format("webp", "WebP", &["webp"], Family::Picture),
    format("dds", "DDS", &["dds"], Family::Picture),
    format("ktx2", "KTX2", &["ktx2"], Family::Picture),
    format("psd", "Photoshop", &["psd"], Family::Picture),
    format("gif", "GIF", &["gif"], Family::Picture),
    format("mtlx", "MaterialX", &["mtlx"], Family::Material),
    format("sbsar", "Substance", &["sbsar"], Family::Material),
    format("sbs", "Substance graph", &["sbs"], Family::Material),
    format("bvh", "BVH", &["bvh"], Family::Animation),
    format("wav", "WAV", &["wav"], Family::Audio),
    format("ogg", "Ogg", &["ogg", "opus"], Family::Audio),
    format("mp3", "MP3", &["mp3"], Family::Audio),
    format("flac", "FLAC", &["flac"], Family::Audio),
    format("aiff", "AIFF", &["aif", "aiff"], Family::Audio),
    format("m4a", "M4A", &["m4a"], Family::Audio),
    format("bin", "Buffer", &["bin"], Family::Support),
    format("mtl", "OBJ material", &["mtl"], Family::Support),
];

/// How many bytes at the start of a file [`Format::fits`] wants to see.
pub const HEAD: usize = 64;

impl Format {
    pub fn from_id(id: &str) -> Option<&'static Self> {
        FORMATS.iter().find(|format| format.id == id)
    }

    /// Whether [`crate::thumbs`] can make a picture of such files.
    pub fn is_drawn(&self) -> bool {
        self.family == Family::Picture && self.id != "ktx2"
    }

    /// Whether the viewer can open such files.
    pub fn is_solid(&self) -> bool {
        matches!(self.id, "glb" | "gltf" | "fbx" | "obj" | "stl" | "usd" | "usdz" | "ply" | "dae")
    }

    /// The format that the ending of a file name stands for.
    pub fn of(name: &str) -> Option<&'static Self> {
        let (base, ending) = name.rsplit_once('.')?;
        // Files such as ".png" have no name, only an ending.
        if base.is_empty() || base.ends_with('/') {
            return None;
        }
        let ending = ending.to_ascii_lowercase();
        FORMATS
            .iter()
            .find(|format| format.endings.contains(&ending.as_str()))
    }

    /// Whether the first bytes are those of this format. `None` for formats
    /// that start with anything.
    pub fn fits(&self, head: &[u8]) -> Option<bool> {
        let starts = |all: &[&[u8]]| Some(all.iter().any(|one| head.starts_with(one)));
        let riff = |kind: &[u8]| head.starts_with(b"RIFF") && head.get(8..12) == Some(kind);
        // Text may begin with a byte order mark and empty space.
        let text = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
        let text = text.trim_ascii_start();
        match self.id {
            "glb" => starts(&[b"glTF"]),
            "gltf" => Some(text.starts_with(b"{")),
            "fbx" => Some(head.starts_with(b"Kaydara FBX Binary") || text.starts_with(b";")),
            "usd" => starts(&[b"PXR-USDC", b"#usda"]),
            "usdz" => starts(&[b"PK\x03\x04"]),
            "ply" => starts(&[b"ply"]),
            // Also packed with gzip or zstd.
            "blend" => starts(&[b"BLENDER", b"\x1F\x8B", b"\x28\xB5\x2F\xFD"]),
            "png" => starts(&[b"\x89PNG"]),
            "jpg" => starts(&[b"\xFF\xD8\xFF"]),
            "tiff" => starts(&[b"II*\0", b"MM\0*", b"II+\0", b"MM\0+"]),
            "exr" => starts(&[b"\x76\x2F\x31\x01"]),
            "hdr" => starts(&[b"#?"]),
            "bmp" => starts(&[b"BM"]),
            "webp" => Some(riff(b"WEBP")),
            "dds" => starts(&[b"DDS "]),
            "ktx2" => starts(&[b"\xABKTX 20\xBB"]),
            "psd" => starts(&[b"8BPS"]),
            "gif" => starts(&[b"GIF8"]),
            "mtlx" | "sbs" | "dae" => Some(text.starts_with(b"<")),
            "bvh" => Some(text.to_ascii_uppercase().starts_with(b"HIERARCHY")),
            "wav" => Some(riff(b"WAVE") || head.starts_with(b"RF64")),
            "ogg" => starts(&[b"OggS"]),
            "flac" => starts(&[b"fLaC", b"ID3"]),
            "aiff" => starts(&[b"FORM"]),
            _ => None,
        }
    }

    /// What a file really is, going by its first bytes.
    pub fn detect(head: &[u8]) -> Option<&'static Self> {
        // Formats that only say "some text" would claim too much.
        const VAGUE: [&str; 6] = ["gltf", "fbx", "blend", "mtlx", "sbs", "dae"];
        FORMATS
            .iter()
            .filter(|format| !VAGUE.contains(&format.id))
            .find(|format| format.fits(head) == Some(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endings_lead_to_formats() {
        let id = |name| Format::of(name).map(|format| format.id);
        assert_eq!(id("Wall.JPEG"), Some("jpg"));
        assert_eq!(id("a.b.usda"), Some("usd"));
        assert_eq!(id("textures/.png"), None);
        assert_eq!(id("readme"), None);
        assert_eq!(id("notes.txt"), None);
    }

    #[test]
    fn no_ending_and_no_id_is_there_twice() {
        let mut all: Vec<_> = FORMATS.iter().flat_map(|format| format.endings).collect();
        let count = all.len();
        all.sort();
        all.dedup();
        assert_eq!(all.len(), count);
    }

    #[test]
    fn first_bytes_tell_the_truth() {
        let png = Format::from_id("png").unwrap();
        assert_eq!(png.fits(b"\x89PNG\r\n"), Some(true));
        assert_eq!(png.fits(b"\xFF\xD8\xFF\xE0"), Some(false));
        assert_eq!(Format::detect(b"\xFF\xD8\xFF\xE0").unwrap().id, "jpg");
        assert_eq!(Format::from_id("stl").unwrap().fits(b"solid"), None);
    }
}
