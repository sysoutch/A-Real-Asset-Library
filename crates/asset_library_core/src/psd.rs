//! The picture that Photoshop puts at the end of its files for programs that know
//! nothing about layers. The layers are skipped.
//! <https://www.adobe.com/devnet-apps/photoshop/fileformatashtml/>

use std::io::{BufRead, Error, ErrorKind, Result, Seek};

use image::{DynamicImage, GrayImage, RgbImage, RgbaImage};

const GRAY: u16 = 1;
const INDEXED: u16 = 2;
const RGB: u16 = 3;
const CMYK: u16 = 4;
/// Larger ones have another kind of file.
const LONGEST_SIDE: u32 = 30_000;
/// So many pixels fit into the memory that one picture may take.
const MOST_PIXELS: u64 = 1 << 28;

fn wrong(why: &str) -> Error {
    Error::new(ErrorKind::InvalidData, why)
}

struct Reader<R>(R);

impl<R: BufRead + Seek> Reader<R> {
    fn u16(&mut self) -> Result<u16> {
        let mut bytes = [0; 2];
        self.0.read_exact(&mut bytes)?;
        Ok(u16::from_be_bytes(bytes))
    }

    fn u32(&mut self) -> Result<u32> {
        let mut bytes = [0; 4];
        self.0.read_exact(&mut bytes)?;
        Ok(u32::from_be_bytes(bytes))
    }

    /// A part that starts with its length.
    fn skip(&mut self) -> Result<()> {
        let length = self.u32()?;
        self.0.seek_relative(length.into())
    }
}

pub fn read(file: impl BufRead + Seek) -> Result<DynamicImage> {
    let mut file = Reader(file);
    let mut start = [0; 12];
    file.0.read_exact(&mut start)?;
    if &start[..6] != b"8BPS\0\x01" {
        return Err(wrong("it is not a Photoshop file, or a very large one"));
    }
    let (channels, height, width) = (file.u16()?, file.u32()?, file.u32()?);
    let (depth, mode) = (file.u16()?, file.u16()?);
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 || width.max(height) > LONGEST_SIDE || pixels > MOST_PIXELS {
        return Err(wrong("its size makes no sense"));
    }
    if !matches!(depth, 8 | 16) {
        return Err(wrong("only files with 8 or 16 bits can be shown"));
    }
    let used: u16 = match mode {
        GRAY | INDEXED => 1,
        RGB => channels.min(4),
        CMYK => 4,
        _ => return Err(wrong("its colors are stored in a way that the app cannot read")),
    };
    if channels < used || (mode == RGB && used < 3) {
        return Err(wrong("some of its channels are missing"));
    }
    let mut table = vec![0; file.u32()?.min(768) as usize];
    file.0.read_exact(&mut table)?;
    file.skip()?;
    file.skip()?;

    let bytes = usize::from(depth / 8);
    let row = width as usize * bytes;
    let packed = match file.u16()? {
        0 => false,
        1 => true,
        _ => return Err(wrong("it is packed in a way that the app cannot read")),
    };
    let lengths = match packed {
        true => (0..usize::from(channels) * height as usize).map(|_| file.u16()).collect::<Result<Vec<_>>>()?,
        false => Vec::new(),
    };
    let mut planes = Vec::with_capacity(used.into());
    let mut line = vec![0; row];
    for channel in 0..usize::from(used) {
        let mut plane = Vec::with_capacity(pixels as usize);
        for y in 0..height as usize {
            if packed {
                let mut data = vec![0; lengths[channel * height as usize + y].into()];
                file.0.read_exact(&mut data)?;
                unpack(&data, &mut line);
            } else {
                file.0.read_exact(&mut line)?;
            }
            // The first of two bytes is the one that counts.
            plane.extend(line.iter().step_by(bytes));
        }
        planes.push(plane);
    }
    let at = |x: u32, y: u32| y as usize * width as usize + x as usize;
    Ok(match (mode, used) {
        (GRAY, _) => GrayImage::from_raw(width, height, planes.swap_remove(0)).expect("one byte for each pixel").into(),
        (INDEXED, _) => {
            table.resize(768, 0);
            RgbImage::from_fn(width, height, |x, y| {
                let color = usize::from(planes[0][at(x, y)]);
                image::Rgb([table[color], table[color + 256], table[color + 512]])
            })
            .into()
        }
        (CMYK, _) => RgbImage::from_fn(width, height, |x, y| {
            // Stored the other way round: 255 is no ink.
            let ink = |plane: usize| u16::from(planes[plane][at(x, y)]);
            image::Rgb([0, 1, 2].map(|plane| (ink(plane) * ink(3) / 255) as u8))
        })
        .into(),
        (_, 4) => RgbaImage::from_fn(width, height, |x, y| image::Rgba([0, 1, 2, 3].map(|plane: usize| planes[plane][at(x, y)]))).into(),
        _ => RgbImage::from_fn(width, height, |x, y| image::Rgb([0, 1, 2].map(|plane: usize| planes[plane][at(x, y)]))).into(),
    })
}

/// "PackBits": a number says whether single bytes follow, or one byte many times.
fn unpack(mut data: &[u8], line: &mut [u8]) {
    let mut at = 0;
    while let (Some((&count, rest)), true) = (data.split_first(), at < line.len()) {
        data = rest;
        match count {
            0..=127 => {
                let length = (usize::from(count) + 1).min(data.len()).min(line.len() - at);
                line[at..at + length].copy_from_slice(&data[..length]);
                at += length;
                data = &data[length..];
            }
            128 => {}
            129.. => {
                let Some((&value, rest)) = data.split_first() else { return };
                data = rest;
                let end = (at + 257 - usize::from(count)).min(line.len());
                line[at..end].fill(value);
                at = end;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(channels: u16, mode: u16, picture: &[u8]) -> Vec<u8> {
        let mut bytes = b"8BPS\0\x01\0\0\0\0\0\0".to_vec();
        bytes.extend(channels.to_be_bytes());
        bytes.extend([1u32, 3].map(u32::to_be_bytes).concat());
        bytes.extend([8, mode].map(u16::to_be_bytes).concat());
        // No table, two bytes of something, no layers.
        bytes.extend([0, 0, 0, 0, 0, 0, 0, 2, 9, 9, 0, 0, 0, 0]);
        bytes.extend(picture);
        bytes
    }

    fn pixels(bytes: Vec<u8>) -> Vec<[u8; 4]> {
        read(std::io::Cursor::new(bytes)).unwrap().to_rgba8().pixels().map(|pixel| pixel.0).collect()
    }

    #[test]
    fn plain_and_packed_pictures_are_read() {
        let plain = pixels(file(3, RGB, &[0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9]));
        assert_eq!(plain, [[1, 4, 7, 255], [2, 5, 8, 255], [3, 6, 9, 255]]);
        // Red three times 5, green three single ones, blue three times 7, half seen through.
        let packed = [0, 1, 0, 2, 0, 4, 0, 2, 0, 2, 254, 5, 2, 1, 2, 3, 254, 7, 254, 128];
        assert_eq!(pixels(file(4, RGB, &packed)), [[5, 1, 7, 128], [5, 2, 7, 128], [5, 3, 7, 128]]);
    }

    #[test]
    fn a_file_that_is_cut_off_is_an_error() {
        let mut bytes = file(3, RGB, &[0, 0, 1, 2, 3, 4, 5]);
        assert!(read(std::io::Cursor::new(bytes.clone())).is_err());
        bytes[0] = 0;
        assert!(read(std::io::Cursor::new(bytes)).is_err());
    }
}
