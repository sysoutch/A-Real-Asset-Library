//! BLEND files. Their data can only be read by Blender, but they say which
//! version wrote them, and most have a small picture inside.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use image::{imageops, RgbaImage};

use super::{damaged, ModelFacts};

/// The picture is one of the first parts. Looking further would mean reading it all.
const MOST_BLOCKS: usize = 64;
/// Blender itself never makes them larger than 256.
const LARGEST_SIDE: u32 = 1024;
/// Parts before the picture are small.
const LARGEST_SKIP: u64 = 64 << 20;

/// The bytes of a file, unpacked if it was saved with compression.
fn open(path: &Path) -> std::io::Result<Box<dyn Read>> {
    let mut start = [0; 4];
    File::open(path)?.read_exact(&mut start)?;
    let file = BufReader::new(File::open(path)?);
    Ok(match start {
        [0x1F, 0x8B, ..] => Box::new(flate2::read::MultiGzDecoder::new(file)),
        [0x28, 0xB5, 0x2F, 0xFD] => Box::new(Frames { file: Some(file), now: None }),
        _ => Box::new(file),
    })
}

/// Blender packs with zstd in many frames, one after the other.
struct Frames {
    file: Option<BufReader<File>>,
    now: Option<ruzstd::decoding::StreamingDecoder<BufReader<File>, ruzstd::decoding::FrameDecoder>>,
}

impl Read for Frames {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if let Some(frame) = &mut self.now {
                let count = frame.read(into)?;
                if count > 0 || into.is_empty() {
                    return Ok(count);
                }
                self.file = self.now.take().map(|frame| frame.into_inner());
            }
            let Some(file) = self.file.take() else { return Ok(0) };
            match ruzstd::decoding::StreamingDecoder::new(file) {
                Ok(frame) => self.now = Some(frame),
                // After the last frame comes a table that is none.
                Err(_) => return Ok(0),
            }
        }
    }
}

struct Head {
    version: String,
    layout: Layout,
    big_endian: bool,
}

enum Layout {
    Narrow,
    Wide,
    /// Since Blender 5.0, for parts of more than 2 GB.
    Large,
}

/// "BLENDER-v405", or since 5.0 "BLENDER17-01v0500".
fn read_head(file: &mut dyn Read) -> std::io::Result<Head> {
    let mut head = [0; 12];
    file.read_exact(&mut head)?;
    if &head[..7] != b"BLENDER" {
        return Err(damaged("this is no BLEND file, or it is damaged"));
    }
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    let version = |digits: String| match digits.trim_start_matches('0') {
        short if short.len() >= 3 => {
            let (major, minor) = short.split_at(short.len() - 2);
            format!("{major}.{}", minor.trim_start_matches('0').parse::<u32>().unwrap_or(0))
        }
        other => other.to_string(),
    };
    Ok(match head[7] {
        wide @ (b'-' | b'_') => Head {
            version: version(text(&head[9..12])),
            layout: if wide == b'-' { Layout::Wide } else { Layout::Narrow },
            big_endian: head[8] == b'V',
        },
        _ => {
            let mut rest = [0; 5];
            file.read_exact(&mut rest)?;
            Head { version: version(text(&rest[1..5])), layout: Layout::Large, big_endian: false }
        }
    })
}

/// The picture as it is in the file, if there is one.
fn find_picture(file: &mut dyn Read, head: &Head) -> std::io::Result<Option<RgbaImage>> {
    let number = |bytes: &[u8]| -> u64 {
        let mut all = [0; 8];
        all[..bytes.len()].copy_from_slice(bytes);
        if head.big_endian {
            all[..bytes.len()].reverse();
        }
        u64::from_le_bytes(all)
    };
    for _ in 0..MOST_BLOCKS {
        let mut block = [0; 32];
        let (size, length) = match head.layout {
            Layout::Narrow => (20, 4..8),
            Layout::Wide => (24, 4..8),
            Layout::Large => (32, 16..24),
        };
        file.read_exact(&mut block[..size])?;
        let length = number(&block[length]);
        match &block[..4] {
            b"TEST" => {
                let mut sides = [0; 8];
                file.read_exact(&mut sides)?;
                let (width, height) = (number(&sides[..4]) as u32, number(&sides[4..]) as u32);
                let bytes = u64::from(width) * u64::from(height) * 4;
                if width == 0 || height == 0 || width.max(height) > LARGEST_SIDE || bytes + 8 > length {
                    return Ok(None);
                }
                let mut pixels = vec![0; bytes as usize];
                file.read_exact(&mut pixels)?;
                return Ok(RgbaImage::from_raw(width, height, pixels));
            }
            b"ENDB" => return Ok(None),
            _ if length > LARGEST_SKIP => return Ok(None),
            _ => {
                std::io::copy(&mut file.take(length), &mut std::io::sink())?;
            }
        }
    }
    Ok(None)
}

pub fn read(path: &Path) -> std::io::Result<ModelFacts> {
    let mut file = open(path)?;
    let head = read_head(&mut *file)?;
    // A file without a picture is a good file all the same.
    let picture = find_picture(&mut *file, &head).ok().flatten().is_some();
    Ok(ModelFacts {
        made_with: Some(format!("Blender {}", head.version)),
        picture,
        ..ModelFacts::default()
    })
}

/// The picture that Blender put into the file when it was saved.
pub fn picture(path: &Path) -> std::io::Result<RgbaImage> {
    let mut file = open(path)?;
    let head = read_head(&mut *file)?;
    let mut picture = find_picture(&mut *file, &head)?
        .ok_or_else(|| damaged("there is no picture in this file"))?;
    // It starts with the lowest row.
    imageops::flip_vertical_in_place(&mut picture);
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn file(large: bool) -> Vec<u8> {
        let mut bytes = if large { b"BLENDER17-01v0501".to_vec() } else { b"BLENDER-v405".to_vec() };
        let mut block = |code: &[u8], data: &[u8]| {
            bytes.extend(code);
            if large {
                bytes.extend([0; 12]);
                bytes.extend((data.len() as u64).to_le_bytes());
                bytes.extend([0; 8]);
            } else {
                bytes.extend((data.len() as u32).to_le_bytes());
                bytes.extend([0; 16]);
            }
            bytes.extend(data);
        };
        block(b"REND", &[0; 72]);
        // One pixel wide and two high, the lowest one red.
        let picture = [&1u32.to_le_bytes()[..], &2u32.to_le_bytes(), &[255, 0, 0, 255], &[0, 255, 0, 255]];
        block(b"TEST", &picture.concat());
        block(b"ENDB", &[]);
        bytes
    }

    #[test]
    fn pictures_are_found_in_all_sorts_of_blend_files() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("a.blend");
        let mut packed = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        packed.write_all(&file(false)).unwrap();
        for (bytes, version) in
            [(file(false), "4.5"), (file(true), "5.1"), (packed.finish().unwrap(), "4.5")]
        {
            std::fs::write(&path, bytes).unwrap();
            let facts = read(&path).unwrap();
            assert_eq!(facts.made_with.unwrap(), format!("Blender {version}"));
            assert!(facts.picture);
            let picture = picture(&path).unwrap();
            assert_eq!(picture.get_pixel(0, 0).0, [0, 255, 0, 255]);
            assert_eq!(picture.get_pixel(0, 1).0, [255, 0, 0, 255]);
        }
        std::fs::write(&path, b"BLENDER-v279nothing").unwrap();
        assert!(!read(&path).unwrap().picture);
    }
}
