//! What is inside of a model: how many triangles, materials, movements and so on.
//! Only what the file itself says is written down. What is not known stays empty.

mod blend;
mod fbx;
mod gltf;
mod mesh;

use std::fs::File;
use std::io::{BufReader, Error, ErrorKind};
use std::path::Path;

use serde::Serialize;

use crate::formats::Format;

pub use blend::picture as picture_in_blend;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelFacts {
    pub triangles: Option<i64>,
    pub vertices: Option<i64>,
    pub meshes: Option<i64>,
    pub materials: Option<i64>,
    pub textures: Option<i64>,
    pub animations: Option<i64>,
    pub bones: Option<i64>,
    /// Shape keys, also known as morph targets.
    pub morphs: Option<i64>,
    /// Width, height and depth.
    pub size: Option<[f64; 3]>,
    /// If not, nobody knows what one unit of `size` is.
    pub in_meters: bool,
    pub made_with: Option<String>,
    pub extensions: Vec<String>,
    /// Those of the extensions without which the file cannot be read.
    pub required: Vec<String>,
    /// There is a picture inside.
    pub picture: bool,
}

/// What reading a model brings: facts, and the names of files that it needs.
#[derive(Debug, Default)]
pub struct Read {
    pub facts: Option<ModelFacts>,
    pub needs: Vec<String>,
}

/// What the materials of a model are called, for those formats that packs dress up.
pub fn material_names(path: &Path) -> std::io::Result<Vec<String>> {
    if !path.extension().is_some_and(|ending| ending.eq_ignore_ascii_case("fbx")) {
        return Ok(Vec::new());
    }
    let read = fbx::read(BufReader::new(File::open(path)?))?;
    Ok(read.map(|(_, names)| names).unwrap_or_default())
}

fn damaged(what: &str) -> Error {
    Error::new(ErrorKind::InvalidData, what)
}

/// Reads a file of a format that has something to tell, and nothing of others.
pub fn read(path: &Path, format: &Format) -> std::io::Result<Read> {
    let facts = |facts| Read { facts: Some(facts), needs: Vec::new() };
    let open = || File::open(path).map(BufReader::new);
    Ok(match format.id {
        "gltf" => gltf::read_gltf(path)?,
        "glb" => gltf::read_glb(path)?,
        "obj" => mesh::read_obj(open()?)?,
        "stl" => facts(mesh::read_stl(open()?, std::fs::metadata(path)?.len())?),
        "ply" => facts(mesh::read_ply(open()?)?),
        "fbx" => fbx::read(open()?)?.map(|(all, _)| facts(all)).unwrap_or_default(),
        "blend" => facts(blend::read(path)?),
        _ => Read::default(),
    })
}

/// The smallest box around points.
#[derive(Clone, Copy)]
struct Bounds {
    least: [f64; 3],
    most: [f64; 3],
}

impl Bounds {
    const NONE: Self = Self { least: [f64::INFINITY; 3], most: [f64::NEG_INFINITY; 3] };

    fn add(&mut self, point: [f64; 3]) {
        if point.iter().all(|value| value.is_finite()) {
            for (axis, value) in point.into_iter().enumerate() {
                self.least[axis] = self.least[axis].min(value);
                self.most[axis] = self.most[axis].max(value);
            }
        }
    }

    fn size(&self) -> Option<[f64; 3]> {
        let size = [0, 1, 2].map(|axis| self.most[axis] - self.least[axis]);
        size.iter().all(|side| side.is_finite()).then_some(size)
    }
}
