//! Plain formats that have little more than points and faces: OBJ, STL and PLY.

use std::collections::HashSet;
use std::io::{BufRead, Read as _};

use super::{damaged, Bounds, ModelFacts, Read};

/// A line of an OBJ is short. One that is longer is something else.
const LONGEST_LINE: u64 = 1 << 20;

/// Calls `on_line` for each line. Text in other encodings is taken as it is.
fn lines(mut file: impl BufRead, mut on_line: impl FnMut(&str) -> bool) -> std::io::Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if file.by_ref().take(LONGEST_LINE).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if !on_line(String::from_utf8_lossy(&line).trim()) {
            return Ok(());
        }
    }
}

fn point<'a>(numbers: impl Iterator<Item = &'a str>) -> Option<[f64; 3]> {
    let mut numbers = numbers.map(|number| number.parse().ok());
    Some([numbers.next()??, numbers.next()??, numbers.next()??])
}

pub fn read_obj(file: impl BufRead) -> std::io::Result<Read> {
    let mut needs = Vec::new();
    let mut bounds = Bounds::NONE;
    let mut materials = HashSet::new();
    let (mut triangles, mut vertices, mut meshes) = (0, 0, 0);
    lines(file, |line| {
        let (key, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match key {
            "v" => {
                vertices += 1;
                if let Some(point) = point(rest.split_whitespace()) {
                    bounds.add(point);
                }
            }
            "f" => triangles += (rest.split_whitespace().count() as i64 - 2).max(0),
            "o" => meshes += 1,
            "usemtl" => {
                materials.insert(rest.to_string());
            }
            "mtllib" if !rest.trim().is_empty() => needs.push(rest.trim().to_string()),
            _ => {}
        }
        true
    })?;
    let facts = ModelFacts {
        triangles: Some(triangles),
        vertices: Some(vertices),
        meshes: Some(meshes.max(i64::from(vertices > 0))),
        materials: Some(materials.len() as i64),
        size: bounds.size(),
        ..ModelFacts::default()
    };
    Ok(Read { facts: Some(facts), needs })
}

const STL_HEAD: u64 = 84;
/// A normal, three corners and two spare bytes.
const STL_FACE: u64 = 50;

pub fn read_stl(mut file: impl BufRead, length: u64) -> std::io::Result<ModelFacts> {
    let mut bounds = Bounds::NONE;
    let mut head = Vec::new();
    file.by_ref().take(STL_HEAD).read_to_end(&mut head)?;
    let said = head.get(80..84).map(|count| u32::from_le_bytes(count.try_into().unwrap()));
    // Files with numbers may start with "solid" as well, so only the length tells.
    let triangles = match said {
        Some(count) if STL_HEAD + u64::from(count) * STL_FACE == length => {
            let mut face = [0; STL_FACE as usize];
            for _ in 0..count {
                file.read_exact(&mut face)?;
                for corner in face[12..48].chunks_exact(12) {
                    let value = |at: usize| f32::from_le_bytes(corner[at..at + 4].try_into().unwrap());
                    bounds.add([value(0), value(4), value(8)].map(f64::from));
                }
            }
            i64::from(count)
        }
        _ if head.trim_ascii_start().starts_with(b"solid") => {
            let mut corners = 0;
            lines(std::io::Cursor::new(head).chain(file), |line| {
                if let Some(rest) = line.strip_prefix("vertex") {
                    corners += 1;
                    if let Some(point) = point(rest.split_whitespace()) {
                        bounds.add(point);
                    }
                }
                true
            })?;
            corners / 3
        }
        _ => return Err(damaged("this STL file is cut off or damaged")),
    };
    Ok(ModelFacts {
        triangles: Some(triangles),
        meshes: Some(1),
        size: bounds.size(),
        ..ModelFacts::default()
    })
}

/// Only the head. It says how many points and faces there are, not how many corners.
pub fn read_ply(file: impl BufRead) -> std::io::Result<ModelFacts> {
    let mut facts = ModelFacts { meshes: Some(1), ..ModelFacts::default() };
    let mut ended = false;
    lines(file, |line| {
        let mut words = line.split_whitespace();
        let count = match (words.next(), words.next()) {
            (Some("element"), Some(what)) => words.next().and_then(|count| count.parse().ok()).map(|count| (what, count)),
            _ => None,
        };
        match count {
            Some(("vertex", count)) => facts.vertices = Some(count),
            // Nearly all faces in PLY files are triangles, because they come from scanners.
            Some(("face", count)) => facts.triangles = Some(count),
            _ => {}
        }
        ended = line == "end_header";
        !ended
    })?;
    if ended { Ok(facts) } else { Err(damaged("this PLY file has no proper head")) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_of_an_obj_are_counted_as_triangles() {
        let text = "mtllib my box.mtl\no a\nv 0 0 0\nv 2 0 0\nv 2 1 0\nv 0 1 -3\nusemtl red\nf 1 2 3 4\nf 1/1 2/2 3/3\n";
        let read = read_obj(text.as_bytes()).unwrap();
        let facts = read.facts.unwrap();
        assert_eq!((facts.triangles, facts.vertices, facts.materials), (Some(3), Some(4), Some(1)));
        assert_eq!(facts.size, Some([2.0, 1.0, 3.0]));
        assert_eq!(read.needs, ["my box.mtl"]);
    }

    #[test]
    fn both_sorts_of_stl_are_read() {
        let mut bytes = vec![b' '; 80];
        bytes[..5].copy_from_slice(b"solid");
        bytes.extend(1u32.to_le_bytes());
        for value in [0f32, 0., 1., 0., 0., 0., 4., 0., 0., 0., 5., 0.] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend([0, 0]);
        let length = bytes.len() as u64;
        let facts = read_stl(&bytes[..], length).unwrap();
        assert_eq!((facts.triangles, facts.size), (Some(1), Some([4.0, 5.0, 0.0])));
        let cut_off = [b"xxxxx", &bytes[5..bytes.len() - 4]].concat();
        assert!(read_stl(&cut_off[..], length - 4).is_err());

        let text = "solid a\nfacet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 4 0 0\nvertex 0 5 0\nendloop\nendfacet\nendsolid";
        let facts = read_stl(text.as_bytes(), text.len() as u64).unwrap();
        assert_eq!((facts.triangles, facts.size), (Some(1), Some([4.0, 5.0, 0.0])));
    }
}
