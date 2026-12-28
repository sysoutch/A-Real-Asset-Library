//! Small pictures of picture files, kept in a cache folder.
//!
//! The name of a cached picture has the file's id, its time of change and the
//! size in it. A changed file so gets a new picture without anybody asking.

use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, Rgb32FImage};

use crate::assets::Source;
use crate::models::picture_in_blend;
use crate::{Error, Result};

/// Sizes that exist, so that the cache does not fill with nearly equal ones.
pub const SIDES: [u32; 2] = [320, 1280];
/// Opening a picture may take so much memory at most.
const MOST_MEMORY: u64 = 1 << 30;
const JPEG_QUALITY: u8 = 86;

pub struct Thumb {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
}

/// The cached picture of a file, made now if there is none yet.
pub fn get(cache: &Path, source: &Source, side: u32) -> Result<Thumb> {
    let side = SIDES.into_iter().find(|&known| side <= known).unwrap_or(SIDES[1]);
    let folder = cache.join(format!("{:02x}", source.file_id & 0xff));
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

fn open(path: &Path) -> Result<DynamicImage> {
    let problem = |error: image::ImageError| Error::file("open", path, error);
    let mut reader = ImageReader::open(path)
        .and_then(ImageReader::with_guessed_format)
        .map_err(|error| Error::file("open", path, error))?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(problem)?;
    let turned = decoder.orientation().map_err(problem)?;
    let mut picture = DynamicImage::from_decoder(decoder).map_err(problem)?;
    picture.apply_orientation(turned);
    Ok(picture)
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

/// Makes a picture of light smaller. What the `image` crate has for this takes 1.0
/// for the brightest value there is, or adds a half to each number.
fn average(picture: &Rgb32FImage, side: u32) -> Rgb32FImage {
    let (width, height) = picture.dimensions();
    let scale = f64::from(side) / f64::from(width.max(height));
    let shrunk = |length: u32| ((f64::from(length) * scale).round() as u32).max(1);
    let (across, down) = (shrunk(width), shrunk(height));
    // The pixels that one new pixel stands for.
    let span = |at: u32, new: u32, old: u32| {
        let edge = |at: u32| (u64::from(at) * u64::from(old) / u64::from(new)) as u32;
        edge(at)..edge(at + 1).max(edge(at) + 1)
    };
    Rgb32FImage::from_fn(across, down, |x, y| {
        let (mut sum, mut count) = ([0.0; 3], 0.0);
        for old_y in span(y, down, height) {
            for old_x in span(x, across, width) {
                let pixel = picture.get_pixel(old_x, old_y).0;
                // One broken pixel should not make a hole.
                if pixel.iter().all(|value| value.is_finite()) {
                    (0..3).for_each(|channel| sum[channel] += pixel[channel]);
                    count += 1.0;
                }
            }
        }
        image::Rgb(sum.map(|sum| if count > 0.0 { sum / count } else { 0.0 }))
    })
}

/// Brings the brightness of the real world onto a screen: the middle of the
/// picture becomes a middle gray, and very bright places run out softly.
fn develop(picture: &Rgb32FImage) -> image::RgbImage {
    const MIDDLE: f32 = 0.18;
    let light = |pixel: &image::Rgb<f32>| {
        let [r, g, b] = pixel.0;
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        if light.is_finite() { light.max(0.0) } else { 0.0 }
    };
    let logs: f32 = picture.pixels().map(|pixel| (light(pixel) + 1e-4).ln()).sum();
    let count = (picture.width() * picture.height()).max(1) as f32;
    // Not too far, so that a night stays a night and a black map stays black.
    let exposure = (MIDDLE / (logs / count).exp()).clamp(0.25, 4.0);
    image::RgbImage::from_fn(picture.width(), picture.height(), |x, y| {
        let pixel = picture.get_pixel(x, y).0;
        image::Rgb(pixel.map(|value| {
            let value = if value.is_nan() { 0.0 } else { value.clamp(0.0, 1e6) * exposure };
            // The curve of ACES, as fitted by Krzysztof Narkowicz.
            let curve = (value * (2.51 * value + 0.03)) / (value * (2.43 * value + 0.59) + 0.14);
            (curve.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0).round() as u8
        }))
    })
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

/// Empties the cache. Only pictures that Quarry made are in it.
pub fn clear_cache(cache: &Path) -> Result<()> {
    for (path, _) in cached(cache) {
        std::fs::remove_file(&path).map_err(|error| Error::file("remove", &path, error))?;
    }
    Ok(())
}
