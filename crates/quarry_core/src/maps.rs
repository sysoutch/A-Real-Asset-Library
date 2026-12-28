//! What a texture is for, going by its name: `Brick_01_Normal_4K.png` is the
//! normal map of "Brick_01_4K".

use serde::{Deserialize, Serialize};

use crate::words;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Map {
    BaseColor,
    /// Nobody knows which way green points.
    Normal,
    /// Green points up, as in OpenGL and Blender.
    NormalGl,
    /// Green points down, as in DirectX and Unreal.
    NormalDx,
    Roughness,
    Glossiness,
    Metallic,
    Specular,
    Occlusion,
    Height,
    Emission,
    Opacity,
    /// Occlusion, roughness, metallic in red, green, blue.
    Orm,
    /// Roughness, metallic, occlusion.
    Rma,
    /// Metallic, roughness, occlusion.
    Mra,
    /// Specular, roughness, metallic.
    Srm,
    /// Roughness in green and metallic in blue, as in glTF.
    MetallicRoughness,
    /// Metallic, occlusion, detail mask, smoothness, as in Unity's HDRP.
    MaskMap,
    /// Metallic, with smoothness in alpha.
    MetallicSmoothness,
    /// Specular color, with smoothness in alpha.
    SpecularSmoothness,
}

use Map::*;

/// Names with a clear meaning, without separators.
const NAMES: &[(Map, &[&str])] = &[
    (BaseColor, &[
        "basecolor", "basecolour", "basemap", "base", "albedo", "alb", "diffuse", "diff", "dif",
        "color", "colour", "col", "albedotransparency", "basecolortransparency", "albedom", "bc",
    ]),
    (NormalGl, &["normalgl", "normalogl", "normalopengl", "norgl", "nrmgl", "normalmapgl", "normalmapopengl"]),
    (NormalDx, &["normaldx", "normaldirectx", "nordx", "nrmdx", "normalmapdx", "normalmapdirectx"]),
    (Normal, &["normal", "normals", "normalmap", "nor", "nrm", "norm", "nml", "nmap"]),
    (Roughness, &["roughness", "rough", "rgh", "roughnessmap"]),
    (Glossiness, &["glossiness", "gloss", "smoothness", "smooth", "glossmap"]),
    (Metallic, &["metallic", "metalness", "metal", "met", "metallicmap", "mtl"]),
    (Specular, &["specular", "spec", "specularcolor", "specularmap", "specularlevel"]),
    (Occlusion, &["ao", "occlusion", "occ", "ambientocclusion", "mixedao", "aomap", "ambient"]),
    (Height, &["height", "heigh", "heightmap", "displacement", "disp", "displace", "bump", "bumpmap", "parallax"]),
    (Emission, &["emission", "emissive", "emit", "glow", "illumination", "selfillum", "emissioncolor", "emissivecolor", "emissionmap"]),
    (Opacity, &["opacity", "alpha", "transparency", "cutout"]),
    (Orm, &["orm", "arm", "occlusionroughnessmetallic", "aoroughmetal", "occlusionroughnessmetalness"]),
    (Rma, &["rma", "roughnessmetallicao", "roughnessmetallicocclusion"]),
    (Mra, &["mra", "mrao", "metallicroughnessao", "metallicroughnessocclusion"]),
    (Srm, &["srm"]),
    (MetallicRoughness, &["metallicroughness", "metalroughness", "metalnessroughness", "metalrough", "metallicrough"]),
    (MaskMap, &["maskmap", "mads", "mods", "maos"]),
    (MetallicSmoothness, &["metallicsmoothness", "metalsmoothness", "metallicgloss", "metallicglossmap", "metalgloss", "metallicglossiness", "ms"]),
    (SpecularSmoothness, &["specularsmoothness", "speculargloss", "specgloss", "specglossmap", "specularglossiness"]),
];

/// Single letters mean something only in the company of others, see [`Guess::vague`].
const LETTERS: &[(Map, &str)] = &[
    (BaseColor, "a"), (BaseColor, "d"), (Normal, "n"), (Roughness, "r"), (Metallic, "m"), (Specular, "s"),
    (Height, "h"), (Emission, "e"),
];

/// A sprite has a mask as well, so this one needs company too.
const MASK: &str = "mask";

/// Words after the kind of map that say something about the file and not about the map.
const REST: &[&str] = &["k", "bit", "jpg", "jpeg", "png", "tif", "tiff", "exr", "tga", "px", "map", "tex", "t"];

/// "ambient occlusion roughness metallic" is the longest name there is.
const MOST_WORDS: usize = 4;

/// One color channel of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    All,
    Red,
    Green,
    Blue,
    Alpha,
}

impl Map {
    pub const ALL: [Self; 20] = [
        BaseColor, NormalGl, NormalDx, Normal, Roughness, Glossiness, Metallic, Specular, Occlusion,
        Height, Emission, Opacity, Orm, Rma, Mra, Srm, MetallicRoughness, MaskMap, MetallicSmoothness,
        SpecularSmoothness,
    ];

    /// The name in the database.
    pub fn key(self) -> &'static str {
        match self {
            BaseColor => "baseColor",
            Normal => "normal",
            NormalGl => "normalGl",
            NormalDx => "normalDx",
            Roughness => "roughness",
            Glossiness => "glossiness",
            Metallic => "metallic",
            Specular => "specular",
            Occlusion => "occlusion",
            Height => "height",
            Emission => "emission",
            Opacity => "opacity",
            Orm => "orm",
            Rma => "rma",
            Mra => "mra",
            Srm => "srm",
            MetallicRoughness => "metallicRoughness",
            MaskMap => "maskMap",
            MetallicSmoothness => "metallicSmoothness",
            SpecularSmoothness => "specularSmoothness",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|map| map.key() == key)
    }

    /// The simple maps in a file, with the channel that each is in.
    pub fn parts(self) -> &'static [(Channel, Map)] {
        use Channel::*;
        match self {
            BaseColor => &[(All, BaseColor)],
            Normal => &[(All, Normal)],
            NormalGl => &[(All, NormalGl)],
            NormalDx => &[(All, NormalDx)],
            Roughness => &[(All, Roughness)],
            Glossiness => &[(All, Glossiness)],
            Metallic => &[(All, Metallic)],
            Specular => &[(All, Specular)],
            Occlusion => &[(All, Occlusion)],
            Height => &[(All, Height)],
            Emission => &[(All, Emission)],
            Opacity => &[(All, Opacity)],
            Orm => &[(Red, Occlusion), (Green, Roughness), (Blue, Metallic)],
            Rma => &[(Red, Roughness), (Green, Metallic), (Blue, Occlusion)],
            Mra => &[(Red, Metallic), (Green, Roughness), (Blue, Occlusion)],
            Srm => &[(Red, Specular), (Green, Roughness), (Blue, Metallic)],
            MetallicRoughness => &[(Green, Roughness), (Blue, Metallic)],
            MaskMap => &[(Red, Metallic), (Green, Occlusion), (Alpha, Glossiness)],
            MetallicSmoothness => &[(Red, Metallic), (Alpha, Glossiness)],
            SpecularSmoothness => &[(All, Specular), (Alpha, Glossiness)],
        }
    }

    pub fn is_normal(self) -> bool {
        matches!(self, Normal | NormalGl | NormalDx)
    }
}

/// What the name of a texture says.
#[derive(Debug, PartialEq, Eq)]
pub struct Guess {
    pub map: Map,
    /// The name without the part about the map. Empty for "normal.png".
    pub base: String,
    /// Only a single letter says so, or a word that can mean something else.
    pub vague: bool,
}

/// `name` is without its ending.
pub fn guess(name: &str) -> Option<Guess> {
    let all = words::places(name);
    let word = |at: usize| name[all[at].clone()].to_lowercase();
    let is_rest = |word: &str| word.chars().all(|letter| letter.is_ascii_digit()) || REST.contains(&word);
    let mut end = all.len();
    while end > 0 {
        for count in (1..=MOST_WORDS.min(end)).rev() {
            let joined: String = (end - count..end).map(word).collect();
            let clear = NAMES.iter().find(|(_, names)| names.contains(&joined.as_str()));
            let start = all[end - count].start;
            // "wall_n" is a normal map, "wallN" is not.
            let apart = start > 0 && !name[..start].ends_with(char::is_alphanumeric);
            let vague = || LETTERS.iter().find(|(_, letter)| count == 1 && apart && *letter == joined);
            let found = match clear {
                Some((map, _)) => Some((*map, false)),
                None if joined == MASK => Some((MaskMap, true)),
                None => vague().map(|(map, _)| (*map, true)),
            };
            if let Some((map, vague)) = found {
                let (before, after) = (&name[..start], &name[all[end - 1].end..]);
                const LINKS: [char; 5] = ['_', '-', ' ', '.', '('];
                let base = format!("{}{after}", before.trim_end_matches(LINKS));
                return Some(Guess { map, base: base.trim_matches(LINKS).to_string(), vague });
            }
        }
        if !is_rest(&word(end - 1)) {
            return None;
        }
        end -= 1;
    }
    None
}

/// A letter that looks like that of a map but is none, such as the "b" of "letter_b".
/// Where there is one, the others are most likely no maps either.
pub fn other_letter(name: &str) -> Option<String> {
    let (base, letter) = name.rsplit_once(['_', '-', ' '])?;
    let mut letters = letter.chars();
    let one = letters.next()?.to_ascii_lowercase();
    let is_other = letters.next().is_none()
        && one.is_ascii_alphabetic()
        && !LETTERS.iter().any(|(_, known)| known.starts_with(one));
    is_other.then(|| base.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_say_what_a_texture_is_for() {
        for (name, map, base) in [
            ("Bark_1_Normal", Normal, "Bark_1"),
            ("wood_floor_nor_gl_4k", NormalGl, "wood_floor_4k"),
            ("wood_floor_diff_4k", BaseColor, "wood_floor_4k"),
            ("Bricks076_4K-JPG_NormalDX", NormalDx, "Bricks076_4K-JPG"),
            ("Bricks076_4K-JPG_AmbientOcclusion", Occlusion, "Bricks076_4K-JPG"),
            ("TopwallsB_base_Color", BaseColor, "TopwallsB"),
            ("TopwallsB_base_Color_MaskMap", MaskMap, "TopwallsB_base_Color"),
            ("WoodBaseColor", BaseColor, "Wood"),
            ("T_House_01_MetallicSmoothness", MetallicSmoothness, "T_House_01"),
            ("T_Rock_ORM", Orm, "T_Rock"),
            ("rock-ao-2048", Occlusion, "rock-2048"),
            ("normal", Normal, ""),
            ("metal_normal", Normal, "metal"),
            ("brick_roughness_01", Roughness, "brick_01"),
        ] {
            assert_eq!(guess(name), Some(Guess { map, base: base.into(), vague: false }), "{name}");
        }
        assert_eq!(guess("T_Wall_N").map(|guess| (guess.map, guess.vague)), Some((Normal, true)));
        assert_eq!(guess("hero_mask").map(|guess| guess.vague), Some(true));
        assert_eq!(guess("hero_MaskMap").map(|guess| guess.vague), Some(false));
        for name in ["oak", "wallN", "photo_2021", "n", "IMG_4k", "12"] {
            assert_eq!(guess(name), None, "{name}");
        }
    }

    #[test]
    fn letters_of_an_alphabet_are_no_maps() {
        assert_eq!(other_letter("letter_b").as_deref(), Some("letter"));
        assert_eq!(other_letter("wall_n"), None);
        assert_eq!(other_letter("wall_ao"), None);
    }

    #[test]
    fn keys_lead_back() {
        assert!(Map::ALL.into_iter().all(|map| Map::from_key(map.key()) == Some(map)));
    }
}
