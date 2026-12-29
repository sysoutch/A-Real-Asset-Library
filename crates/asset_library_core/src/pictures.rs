//! Opening pictures of all kinds, and bringing pictures of light onto a screen.

use std::path::Path;

use image::{DynamicImage, ImageDecoder, ImageReader, Limits, Rgb32FImage};

use crate::formats::Format;
use crate::{psd, Error, Result};

/// Opening a picture may take so much memory at most.
const MOST_MEMORY: u64 = 1 << 30;

/// The whole picture, the right way up.
pub fn open(path: &Path) -> Result<DynamicImage> {
    if Format::of(&path.to_string_lossy()).is_some_and(|format| format.id == "psd") {
        let file = std::fs::File::open(path).map_err(|error| Error::file("open", path, error))?;
        return psd::read(std::io::BufReader::new(file)).map_err(|error| Error::file("open", path, error));
    }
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

/// Makes a picture of light smaller. What the `image` crate has for this takes 1.0
/// for the brightest value there is, or adds a half to each number.
pub fn average(picture: &Rgb32FImage, side: u32) -> Rgb32FImage {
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
pub fn develop(picture: &Rgb32FImage) -> image::RgbImage {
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

/// A picture that is inside of another file.
pub fn decode(bytes: &[u8]) -> image::ImageResult<DynamicImage> {
    let mut reader = ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MOST_MEMORY);
    reader.limits(limits);
    reader.decode()
}
