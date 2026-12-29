//! Small pictures of picture files, kept in a cache folder.
//!
//! The name of a cached picture has the file's id, its time of change and the
//! size in it. A changed file so gets a new picture without anybody asking.

use std::path::{Path, PathBuf};

use image::codecs::hdr::HdrEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat};

use crate::assets::Source;
use crate::formats::Format;
use crate::models::picture_in_blend;
use crate::pictures::{average, develop, open};
use crate::{Error, Result};

/// Sizes that exist, so that the cache does not fill with nearly equal ones.
pub const SIDES: [u32; 3] = [320, 1280, 2048];
/// Pictures of models come from the viewer. A higher number makes all of them new.
/// `DRAWN` in `src/lib/api.ts` has to go up with it.
const DRAWN: u32 = 2;
/// How wide the surroundings are that light a model.
const LIGHT_WIDTH: u32 = 2048;
const JPEG_QUALITY: u8 = 86;

pub struct Thumb {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

/// The cached picture of a file, made now if there is none yet.
pub fn get(cache: &Path, source: &Source, side: u32) -> Result<Thumb> {
    let side = SIDES.into_iter().find(|&known| side <= known).unwrap_or(SIDES[2]);
    let folder = folder_of(cache, source);
    if Format::from_id(&source.format).is_some_and(Format::is_solid) {
        return match std::fs::read(folder.join(drawn_name(source, DRAWN))) {
            Ok(bytes) if !bytes.is_empty() => {
                let mime = if bytes.starts_with(PNG) { "image/png" } else { "image/webp" };
                Ok(Thumb { bytes, mime })
            }
            _ => Err(Error::NotFound("There is no picture of this model yet.".into())),
        };
    }
    let base = format!("{}-{}-{side}", source.file_id, source.modified);
    const ENDINGS: [(&str, &str); 2] = [("jpg", "image/jpeg"), ("png", "image/png")];
    for (ending, mime) in ENDINGS {
        if let Ok(bytes) = std::fs::read(folder.join(format!("{base}.{ending}"))) {
            return Ok(Thumb { bytes, mime });
        }
    }
    if source.in_cloud {
        return Err(Error::File(format!("{} is not on this computer.", source.path.display())));
    }
    let picture = match source.format.as_str() {
        "blend" => picture_in_blend(&source.path)
            .map(DynamicImage::ImageRgba8)
            .map_err(|error| Error::file("find a picture in", &source.path, error))?,
        _ => open(&source.path)?,
    };
    let (bytes, (ending, mime)) = match encode(&shrink(picture, side)) {
        Ok((bytes, true)) => (bytes, ENDINGS[1]),
        Ok((bytes, false)) => (bytes, ENDINGS[0]),
        Err(error) => return Err(Error::file("make a picture of", &source.path, error)),
    };
    // Without a cache it is slower, and works all the same.
    write_whole(&folder, &format!("{base}.{ending}"), &bytes).ok();
    Ok(Thumb { bytes, mime })
}

/// Each side of a model has a picture of its own, so turning it back is quick.
fn drawn_name(source: &Source, version: u32) -> String {
    let side = if source.turned { "-turned" } else { "" };
    format!("{}-{}-drawn{version}{side}.webp", source.file_id, source.modified)
}

fn folder_of(cache: &Path, source: &Source) -> PathBuf {
    cache.join(format!("{:02x}", source.file_id & 0xff))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Drawn {
    NotYet,
    There,
    /// The viewer tried and could not. Until the file changes, so it stays.
    Failed,
}

/// Whether the viewer has made a picture of a model.
pub fn drawn(cache: &Path, source: &Source) -> Drawn {
    match std::fs::metadata(folder_of(cache, source).join(drawn_name(source, DRAWN))) {
        Ok(data) if data.len() == 0 => Drawn::Failed,
        Ok(_) => Drawn::There,
        Err(_) => Drawn::NotYet,
    }
}

/// What a PNG starts with.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Keeps a picture that the viewer made, as WebP or, where it cannot write that, as PNG. No bytes are "it did not work".
pub fn keep_drawn(cache: &Path, source: &Source, bytes: &[u8]) -> Result<()> {
    let webp = bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP");
    if !bytes.is_empty() && !webp && !bytes.starts_with(PNG) {
        return Err(Error::Invalid("This is not a picture.".into()));
    }
    let folder = folder_of(cache, source);
    write_whole(&folder, &drawn_name(source, DRAWN), bytes)
        .map_err(|error| Error::file("write to", &folder, error))?;
    // Nobody asks for those of older versions any more.
    for version in 1..DRAWN {
        let _ = std::fs::remove_file(folder.join(drawn_name(source, version)));
    }
    Ok(())
}

/// A picture as light around a model: as Radiance HDR, small enough to be quick.
pub fn light(cache: &Path, source: &Source) -> Result<Vec<u8>> {
    let folder = folder_of(cache, source);
    let name = format!("{}-{}-light.hdr", source.file_id, source.modified);
    if let Ok(bytes) = std::fs::read(folder.join(&name)) {
        return Ok(bytes);
    }
    let picture = open(&source.path)?;
    let bright = matches!(picture, DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_));
    let mut picture = picture.into_rgb32f();
    if !bright {
        // Pictures for screens are not stored in proportion to light.
        picture.pixels_mut().for_each(|pixel| pixel.0 = pixel.0.map(|value| value.powf(2.2)));
    }
    if picture.width() > LIGHT_WIDTH {
        picture = average(&picture, LIGHT_WIDTH);
    }
    let mut bytes = Vec::new();
    let (width, height) = picture.dimensions();
    let pixels: Vec<_> = picture.pixels().copied().collect();
    HdrEncoder::new(&mut bytes)
        .encode(&pixels, width as usize, height as usize)
        .map_err(|error| Error::file("make light of", &source.path, error))?;
    write_whole(&folder, &name, &bytes).ok();
    Ok(bytes)
}

/// Another thread never sees half a file.
fn write_whole(folder: &Path, name: &str, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::create_dir_all(folder)?;
    let thread = std::thread::current().id();
    let part = folder.join(format!("{name}.{thread:?}.part").replace(['(', ')'], ""));
    std::fs::write(&part, bytes)?;
    std::fs::rename(&part, folder.join(name)).inspect_err(|_| {
        std::fs::remove_file(&part).ok();
    })
}

fn shrink(picture: DynamicImage, side: u32) -> DynamicImage {
    let small = picture.width().max(picture.height()) <= side;
    match picture {
        DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_) => {
            let picture = picture.into_rgb32f();
            let picture = if small { picture } else { average(&picture, side) };
            DynamicImage::ImageRgb8(develop(&picture))
        }
        picture if small => picture,
        picture => picture.thumbnail(side, side),
    }
}

/// The bytes, and whether they are a PNG because something can be seen through.
fn encode(picture: &DynamicImage) -> image::ImageResult<(Vec<u8>, bool)> {
    let mut bytes = Vec::new();
    if picture.color().has_alpha() {
        let picture = picture.to_rgba8();
        if picture.pixels().any(|pixel| pixel.0[3] < 255) {
            picture.write_to(&mut std::io::Cursor::new(&mut bytes), ImageFormat::Png)?;
            return Ok((bytes, true));
        }
    }
    JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY).encode_image(&picture.to_rgb8())?;
    Ok((bytes, false))
}

fn cached(cache: &Path) -> impl Iterator<Item = (PathBuf, u64)> {
    let files = walkdir::WalkDir::new(cache).into_iter().flatten();
    files.filter(|entry| entry.file_type().is_file()).map(|entry| {
        let size = entry.metadata().map_or(0, |data| data.len());
        (entry.into_path(), size)
    })
}

/// How many bytes the cache takes.
pub fn cache_size(cache: &Path) -> u64 {
    cached(cache).map(|(_, size)| size).sum()
}

/// Empties the cache. Only pictures that the app made are in it.
pub fn clear_cache(cache: &Path) -> Result<()> {
    for (path, _) in cached(cache) {
        std::fs::remove_file(&path).map_err(|error| Error::file("remove", &path, error))?;
    }
    Ok(())
}
