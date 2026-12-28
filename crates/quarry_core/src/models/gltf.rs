//! glTF 2.0, as text with files next to it or as one GLB. Only the description
//! is read, never the points, so it is quick for large files too.

use std::fs::File;
use std::io::{Read as _, Seek, SeekFrom};
use std::path::Path;

use serde::Deserialize;

use super::{Bounds, ModelFacts, Read};

/// Larger descriptions are not read. They have their data inside as text.
const LARGEST_JSON: u64 = 256 << 20;
/// A tree of parts that is deeper than this goes in a circle.
const DEEPEST: usize = 256;

#[derive(Deserialize)]
struct Named {
    uri: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Accessor {
    count: i64,
    #[serde(default)]
    min: Vec<f64>,
    #[serde(default)]
    max: Vec<f64>,
}

#[derive(Deserialize)]
struct Attributes {
    #[serde(rename = "POSITION")]
    position: Option<usize>,
}

#[derive(Deserialize)]
struct Primitive {
    attributes: Attributes,
    indices: Option<usize>,
    mode: Option<u32>,
    #[serde(default)]
    targets: Vec<serde::de::IgnoredAny>,
}

#[derive(Deserialize)]
struct Mesh {
    primitives: Vec<Primitive>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    children: Vec<usize>,
    mesh: Option<usize>,
    matrix: Option<[f64; 16]>,
    translation: Option<[f64; 3]>,
    rotation: Option<[f64; 4]>,
    scale: Option<[f64; 3]>,
}

#[derive(Deserialize)]
struct Scene {
    #[serde(default)]
    nodes: Vec<usize>,
}

#[derive(Deserialize)]
struct Skin {
    #[serde(default)]
    joints: Vec<usize>,
}

#[derive(Deserialize, Default)]
struct About {
    generator: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
#[derive(Default)]
struct Description {
    asset: About,
    buffers: Vec<Named>,
    images: Vec<Named>,
    accessors: Vec<Accessor>,
    meshes: Vec<Mesh>,
    materials: Vec<serde::de::IgnoredAny>,
    animations: Vec<serde::de::IgnoredAny>,
    skins: Vec<Skin>,
    nodes: Vec<Node>,
    scenes: Vec<Scene>,
    scene: Option<usize>,
    extensions_used: Vec<String>,
    extensions_required: Vec<String>,
}

pub fn read_gltf(path: &Path) -> std::io::Result<Read> {
    if std::fs::metadata(path)?.len() > LARGEST_JSON {
        return Ok(Read::default());
    }
    let bytes = std::fs::read(path)?;
    describe(bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes))
}

/// A GLB has a header of 12 bytes, then the length and the kind of its first
/// part, which is the description.
pub fn read_glb(path: &Path) -> std::io::Result<Read> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(12))?;
    let mut head = [0; 8];
    file.read_exact(&mut head)?;
    let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as u64;
    if &head[4..] != b"JSON" || length > LARGEST_JSON {
        return Ok(Read::default());
    }
    let mut json = Vec::new();
    file.take(length).read_to_end(&mut json)?;
    describe(&json)
}

fn describe(json: &[u8]) -> std::io::Result<Read> {
    let all: Description = serde_json::from_slice(json)?;
    let named = all.buffers.iter().chain(&all.images);
    let needs = named
        .filter_map(|named| named.uri.as_deref())
        .filter(|uri| !uri.starts_with("data:"))
        .map(decode_percent)
        .collect();
    let primitives = || all.meshes.iter().flat_map(|mesh| &mesh.primitives);
    let points = |primitive: &Primitive| {
        let at = primitive.attributes.position?;
        all.accessors.get(at).map(|accessor| accessor.count)
    };
    let triangles = primitives().map(|primitive| {
        let count = match primitive.indices {
            Some(at) => all.accessors.get(at).map(|accessor| accessor.count),
            None => points(primitive),
        };
        match (primitive.mode.unwrap_or(4), count.unwrap_or(0)) {
            (4, count) => count / 3,
            // Strips and fans.
            (5 | 6, count) => (count - 2).max(0),
            _ => 0,
        }
    });
    let mut bones: Vec<usize> = all.skins.iter().flat_map(|skin| skin.joints.clone()).collect();
    bones.sort_unstable();
    bones.dedup();
    let morphs = primitives().map(|primitive| primitive.targets.len()).max();
    let facts = ModelFacts {
        triangles: Some(triangles.sum()),
        vertices: Some(primitives().filter_map(points).sum()),
        meshes: Some(all.meshes.len() as i64),
        materials: Some(all.materials.len() as i64),
        textures: Some(all.images.len() as i64),
        animations: Some(all.animations.len() as i64),
        bones: Some(bones.len() as i64),
        morphs: Some(morphs.unwrap_or(0) as i64),
        size: size(&all),
        in_meters: true,
        made_with: all.asset.generator.clone().filter(|name| !name.trim().is_empty()),
        extensions: all.extensions_used,
        required: all.extensions_required,
        picture: false,
    };
    Ok(Read { facts: Some(facts), needs })
}

type Matrix = [f64; 16];
const SAME: Matrix = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1.];

/// Both by columns, as in the file.
fn multiply(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|at| (0..4).map(|k| a[k * 4 + at % 4] * b[at / 4 * 4 + k]).sum())
}

impl Node {
    fn place(&self) -> Matrix {
        if let Some(matrix) = self.matrix {
            return matrix;
        }
        let [x, y, z, w] = self.rotation.unwrap_or([0., 0., 0., 1.]);
        let [a, b, c] = self.scale.unwrap_or([1.; 3]);
        let [tx, ty, tz] = self.translation.unwrap_or([0.; 3]);
        [
            (1. - 2. * (y * y + z * z)) * a, 2. * (x * y + z * w) * a, 2. * (x * z - y * w) * a, 0.,
            2. * (x * y - z * w) * b, (1. - 2. * (x * x + z * z)) * b, 2. * (y * z + x * w) * b, 0.,
            2. * (x * z + y * w) * c, 2. * (y * z - x * w) * c, (1. - 2. * (x * x + y * y)) * c, 0.,
            tx, ty, tz, 1.,
        ]
    }
}

/// The boxes around the parts are in the description, so no point is read.
fn size(all: &Description) -> Option<[f64; 3]> {
    let scene = all.scenes.get(all.scene.unwrap_or(0))?;
    let mut open: Vec<(usize, Matrix, usize)> =
        scene.nodes.iter().map(|&node| (node, SAME, 0)).collect();
    let mut bounds = Bounds::NONE;
    let mut visited = 0;
    while let Some((at, above, depth)) = open.pop() {
        visited += 1;
        // Each part has one place in a proper tree.
        if depth > DEEPEST || visited > all.nodes.len() {
            return None;
        }
        let Some(node) = all.nodes.get(at) else { continue };
        let place = multiply(&above, &node.place());
        open.extend(node.children.iter().map(|&child| (child, place, depth + 1)));
        let mesh = node.mesh.and_then(|mesh| all.meshes.get(mesh));
        for primitive in mesh.into_iter().flat_map(|mesh| &mesh.primitives) {
            let accessor = primitive.attributes.position.and_then(|at| all.accessors.get(at));
            let Some(accessor) = accessor else { continue };
            let (Ok(least), Ok(most)) =
                (<[f64; 3]>::try_from(&accessor.min[..]), <[f64; 3]>::try_from(&accessor.max[..]))
            else {
                continue;
            };
            for corner in 0..8 {
                let point: [f64; 3] =
                    std::array::from_fn(|axis| if corner >> axis & 1 == 0 { least[axis] } else { most[axis] });
                bounds.add(std::array::from_fn(|row| {
                    (0..3).map(|column| place[column * 4 + row] * point[column]).sum::<f64>() + place[12 + row]
                }));
            }
        }
    }
    bounds.size()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_signs_are_decoded() {
        assert_eq!(decode_percent("red%20brick.png"), "red brick.png");
        assert_eq!(decode_percent("100%.png"), "100%.png");
        assert_eq!(decode_percent("t%C3%BCr.png"), "tür.png");
    }

    #[test]
    fn parts_are_measured_where_they_stand() {
        let json = br#"{"asset":{"generator":"by hand"},
            "accessors":[{"count":36},{"count":24,"min":[-1,-1,-1],"max":[1,1,1]}],
            "meshes":[{"primitives":[{"attributes":{"POSITION":1},"indices":0}]}],
            "nodes":[{"children":[1],"scale":[2,1,1]},{"mesh":0,"translation":[1,0,0]},
                     {"mesh":0,"rotation":[0,0,0.70710678,0.70710678],"scale":[3,1,1]}],
            "scenes":[{"nodes":[0,2]}],"materials":[{}],"skins":[{"joints":[0,1]},{"joints":[1]}]}"#;
        let facts = describe(json).unwrap().facts.unwrap();
        assert_eq!((facts.triangles, facts.vertices, facts.bones), (Some(12), Some(24), Some(2)));
        // The first box reaches from 0 to 4, the turned one is six high.
        let size = facts.size.unwrap().map(|side| (side * 1000.0).round() / 1000.0);
        assert_eq!(size, [5.0, 6.0, 2.0]);
        assert_eq!(facts.made_with.as_deref(), Some("by hand"));
    }

    #[test]
    fn a_tree_that_goes_in_a_circle_ends() {
        let json = br#"{"nodes":[{"children":[1]},{"children":[0]}],"scenes":[{"nodes":[0]}]}"#;
        assert_eq!(describe(json).unwrap().facts.unwrap().size, None);
    }
}
