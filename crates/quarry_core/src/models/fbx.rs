//! Binary FBX: a tree of nodes, each with its end, so that most of the file can
//! be skipped. How it is built was found out by the Blender project:
//! <https://code.blender.org/2013/08/fbx-binary-file-format-specification/>.

use std::io::{BufRead, Read, Seek, SeekFrom};

use super::{damaged, ModelFacts};

const START: &[u8] = b"Kaydara FBX Binary  \x00\x1a\x00";
/// From here on, places in the file have eight bytes.
const LARGE: u32 = 7500;
/// More text than that in one value is not a name.
const LONGEST_NAME: u32 = 1 << 16;

struct Node {
    name: String,
    end: u64,
    values: u64,
    /// Where the values stop and the nodes inside begin.
    inside: u64,
}

struct Reader<R> {
    file: R,
    large: bool,
}

impl<R: BufRead + Seek> Reader<R> {
    fn bytes<const N: usize>(&mut self) -> std::io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.file.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn u32(&mut self) -> std::io::Result<u32> {
        self.bytes().map(u32::from_le_bytes)
    }

    fn place(&mut self) -> std::io::Result<u64> {
        if self.large { self.bytes().map(u64::from_le_bytes) } else { self.u32().map(u64::from) }
    }

    /// The next node, or `None` at the end of a list.
    fn node(&mut self) -> std::io::Result<Option<Node>> {
        let (end, values, length) = (self.place()?, self.place()?, self.place()?);
        let [size] = self.bytes()?;
        let mut name = vec![0; size.into()];
        self.file.read_exact(&mut name)?;
        if end == 0 {
            return Ok(None);
        }
        let start = self.file.stream_position()?;
        let inside = start.checked_add(length).filter(|&inside| inside <= end);
        let inside = inside.ok_or_else(|| damaged("this FBX file is damaged"))?;
        Ok(Some(Node { name: String::from_utf8_lossy(&name).into_owned(), end, values, inside }))
    }

    /// Calls `on_node` for each node up to `end`, and goes on after it.
    fn each(
        &mut self,
        end: u64,
        on_node: &mut dyn FnMut(&mut Self, &Node) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        while self.file.stream_position()? < end {
            let Some(node) = self.node()? else { break };
            on_node(self, &node)?;
            self.file.seek(SeekFrom::Start(node.end))?;
        }
        Ok(())
    }

    /// The values of a node that are text, others are left out.
    fn texts(&mut self, node: &Node) -> std::io::Result<Vec<String>> {
        let mut texts = Vec::new();
        for _ in 0..node.values {
            let [kind] = self.bytes()?;
            let skip = match kind {
                b'C' | b'B' => 1,
                b'Y' => 2,
                b'I' | b'F' => 4,
                b'D' | b'L' => 8,
                b'S' => {
                    let length = self.u32()?;
                    if length > LONGEST_NAME {
                        i64::from(length)
                    } else {
                        let mut text = vec![0; length as usize];
                        self.file.read_exact(&mut text)?;
                        texts.push(String::from_utf8_lossy(&text).into_owned());
                        0
                    }
                }
                _ => break,
            };
            self.file.seek_relative(skip)?;
        }
        Ok(texts)
    }

    /// A list of numbers with four bytes each, given to `on_number` one by one.
    fn numbers(&mut self, on_number: &mut dyn FnMut([u8; 4])) -> std::io::Result<()> {
        let [_kind] = self.bytes()?;
        let (count, packed, length) = (self.u32()?, self.u32()?, self.u32()?);
        let mut source: Box<dyn Read + '_> = match packed {
            0 => Box::new(&mut self.file),
            _ => Box::new(std::io::BufReader::new(flate2::read::ZlibDecoder::new(
                (&mut self.file).take(length.into()),
            ))),
        };
        let mut number = [0; 4];
        for _ in 0..count {
            source.read_exact(&mut number)?;
            on_number(number);
        }
        Ok(())
    }
}

/// `None` for the kind of FBX that is text. It is rare, and only listed.
/// Also says what the materials are called.
pub fn read(mut file: impl BufRead + Seek) -> std::io::Result<Option<(ModelFacts, Vec<String>)>> {
    let mut start = [0; START.len()];
    if file.read_exact(&mut start).is_err() || start != START {
        return Ok(None);
    }
    let mut reader = Reader { file, large: false };
    let version = reader.u32()?;
    reader.large = version >= LARGE;
    let mut facts = ModelFacts::default();
    let mut names = Vec::new();
    let [mut triangles, mut vertices, mut meshes, mut materials, mut textures] = [0i64; 5];
    let [mut animations, mut bones, mut morphs] = [0i64; 3];
    reader.each(u64::MAX, &mut |reader, node| match node.name.as_str() {
        "Creator" => {
            facts.made_with = reader.texts(node)?.pop().filter(|name| !name.trim().is_empty());
            Ok(())
        }
        "Objects" => {
            reader.file.seek(SeekFrom::Start(node.inside))?;
            reader.each(node.end, &mut |reader, node| {
                // The last text says what sort of thing it is.
                let mut texts = reader.texts(node)?;
                let sort = texts.pop().unwrap_or_default();
                match (node.name.as_str(), sort.as_str()) {
                    ("Material", _) => {
                        materials += 1;
                        // The name, a zero, and then what sort of object it is.
                        let full = texts.first().unwrap_or(&sort);
                        names.push(full.split('\0').next().unwrap_or_default().to_string());
                    }
                    ("Texture", _) => textures += 1,
                    ("AnimationStack", _) => animations += 1,
                    ("Model", "LimbNode") => bones += 1,
                    ("Deformer", "BlendShapeChannel") => morphs += 1,
                    ("Geometry", "Mesh") => {
                        meshes += 1;
                        reader.file.seek(SeekFrom::Start(node.inside))?;
                        reader.each(node.end, &mut |reader, node| {
                            match node.name.as_str() {
                                "Vertices" => {
                                    reader.file.seek_relative(1)?;
                                    vertices += i64::from(reader.u32()? / 3);
                                }
                                // The last corner of each face is negative.
                                "PolygonVertexIndex" => reader.numbers(&mut |number| {
                                    triangles += if i32::from_le_bytes(number) < 0 { -1 } else { 1 };
                                })?,
                                _ => {}
                            }
                            Ok(())
                        })?;
                    }
                    _ => {}
                }
                Ok(())
            })
        }
        _ => Ok(()),
    })?;
    facts.triangles = Some(triangles.max(0));
    facts.vertices = Some(vertices);
    facts.meshes = Some(meshes);
    facts.materials = Some(materials);
    facts.textures = Some(textures);
    facts.animations = Some(animations);
    facts.bones = Some(bones);
    facts.morphs = Some(morphs);
    Ok(Some((facts, names)))
}
