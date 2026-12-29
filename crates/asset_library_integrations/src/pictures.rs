//! Making pictures as a program wants them: channels from several files in one, turned
//! around, smaller, or in another format.

use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, Rgb32FImage, RgbImage, RgbaImage};
use asset_library_core::maps::Channel;
use asset_library_core::pictures::{average, develop, open};
use asset_library_core::{Error, Result};

const SKY_QUALITY: u8 = 94;

/// What goes into one channel of a new picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    /// The same everywhere.
    Value(u8),
    /// One channel of a file. [`Channel::All`] is for gray pictures.
    From { file: PathBuf, channel: Channel, invert: bool },
}

impl Fill {
    pub fn from(file: &Path, channel: Channel) -> Self {
        Self::From { file: file.into(), channel, invert: false }
    }

    pub fn inverted(file: &Path, channel: Channel) -> Self {
        Self::From { file: file.into(), channel, invert: true }
    }

    fn file(&self) -> Option<&Path> {
        match self {
            Self::Value(_) => None,
            Self::From { file, .. } => Some(file),
        }
    }
}

/// How to make a PNG of other pictures.
#[derive(Debug, Clone, PartialEq)]
pub struct Recipe {
    /// Red, green, blue, and alpha if there is any.
    pub channels: [Fill; 3],
    pub alpha: Option<Fill>,
    /// Colors, not numbers. It matters for files that store light, such as EXR.
    pub is_color: bool,
    pub largest: Option<u32>,
}

impl Recipe {
    /// A picture as it is, in another format or size.
    pub fn same(file: &Path, is_color: bool, largest: Option<u32>) -> Self {
        use Channel::{Blue, Green, Red};
        Self { channels: [Red, Green, Blue].map(|channel| Fill::from(file, channel)), alpha: None, is_color, largest }
    }

    /// A gray picture.
    pub fn gray(file: &Path, largest: Option<u32>) -> Self {
        let gray = || Fill::from(file, Channel::All);
        Self { channels: [gray(), gray(), gray()], alpha: None, is_color: false, largest }
    }

    /// A normal map with green the other way round.
    pub fn flipped(file: &Path, largest: Option<u32>) -> Self {
        let mut recipe = Self::same(file, false, largest);
        recipe.channels[1] = Fill::inverted(file, Channel::Green);
        recipe
    }

    pub fn files(&self) -> Vec<&Path> {
        let mut files: Vec<_> = self.channels.iter().chain(&self.alpha).filter_map(Fill::file).collect();
        files.sort_unstable();
        files.dedup();
        files
    }

    /// The new picture as a PNG.
    pub fn make(&self) -> Result<Vec<u8>> {
        let mut pictures = Vec::new();
        for file in self.files() {
            pictures.push((file, open(file)?));
        }
        let area = |picture: &DynamicImage| u64::from(picture.width()) * u64::from(picture.height());
        // The finest one decides, nothing should get lost.
        let first = pictures.iter().max_by_key(|(_, picture)| area(picture));
        let (width, height) = first.map_or((1, 1), |(_, picture)| fit(picture, self.largest));
        let pictures: Vec<(&Path, RgbaImage)> = pictures
            .into_iter()
            .map(|(file, picture)| (file, bytes(resize(picture, width, height), self.is_color)))
            .collect();
        let sampler = |fill: &Fill| match fill {
            Fill::Value(value) => Sampler { bytes: None, flip: *value },
            Fill::From { file, channel, invert } => {
                let picture = pictures.iter().find(|(path, _)| path == file).map(|(_, picture)| picture.as_raw());
                let offset = match channel {
                    Channel::All | Channel::Red => 0,
                    Channel::Green => 1,
                    Channel::Blue => 2,
                    Channel::Alpha => 3,
                };
                Sampler { bytes: picture.map(|raw| &raw[offset..]), flip: if *invert { 255 } else { 0 } }
            }
        };
        let samplers: Vec<_> = self.channels.iter().chain(&self.alpha).map(sampler).collect();
        let count = width as usize * height as usize;
        let mut raw = Vec::with_capacity(count * samplers.len());
        for pixel in 0..count {
            raw.extend(samplers.iter().map(|sampler| sampler.at(pixel)));
        }
        let picture = match self.alpha {
            Some(_) => RgbaImage::from_raw(width, height, raw).map(DynamicImage::ImageRgba8),
            None => RgbImage::from_raw(width, height, raw).map(DynamicImage::ImageRgb8),
        };
        png(&picture.unwrap_or_default())
    }
}

/// One channel of a picture with four, or the same value everywhere.
struct Sampler<'a> {
    bytes: Option<&'a [u8]>,
    /// Turns the bits around that are set here, which makes 255 "the other way round".
    flip: u8,
}

impl Sampler<'_> {
    fn at(&self, pixel: usize) -> u8 {
        self.bytes.map_or(0, |bytes| bytes[pixel * 4]) ^ self.flip
    }
}

/// How large a picture becomes that may not be larger than this.
fn fit(picture: &DynamicImage, largest: Option<u32>) -> (u32, u32) {
    let (width, height) = (picture.width(), picture.height());
    let longest = width.max(height);
    match largest {
        Some(largest) if longest > largest => {
            let shrink = |side: u32| (u64::from(side) * u64::from(largest) / u64::from(longest)).max(1) as u32;
            (shrink(width), shrink(height))
        }
        _ => (width, height),
    }
}

fn resize(picture: DynamicImage, width: u32, height: u32) -> DynamicImage {
    if (picture.width(), picture.height()) == (width, height) {
        return picture;
    }
    picture.resize_exact(width, height, FilterType::Triangle)
}

/// A byte for each channel. Files that store light get the curve of a screen if they are colors.
fn bytes(picture: DynamicImage, is_color: bool) -> RgbaImage {
    let is_light = matches!(picture, DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_));
    if !is_light {
        return picture.into_rgba8();
    }
    let picture = picture.into_rgba32f();
    let curve = |value: f32| {
        let value = if value.is_nan() { 0.0 } else { value.clamp(0.0, 1.0) };
        let shown = match is_color {
            true if value <= 0.003_130_8 => value * 12.92,
            true => 1.055 * value.powf(1.0 / 2.4) - 0.055,
            false => value,
        };
        (shown * 255.0).round() as u8
    };
    RgbaImage::from_fn(picture.width(), picture.height(), |x, y| {
        let [r, g, b, a] = picture.get_pixel(x, y).0;
        image::Rgba([curve(r), curve(g), curve(b), (a.clamp(0.0, 1.0) * 255.0).round() as u8])
    })
}

/// A picture as a PNG.
pub fn png(picture: &DynamicImage) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let written = picture.write_to(&mut Cursor::new(&mut out), ImageFormat::Png);
    written.map_err(|error| Error::File(format!("Could not write a picture: {error}")))?;
    Ok(out)
}

/// The sky of an HDRI as a JPEG, as bright as eyes would see it.
pub fn sky(file: &Path, largest: u32) -> Result<Vec<u8>> {
    let picture = open(file)?;
    let is_light = matches!(picture, DynamicImage::ImageRgb32F(_) | DynamicImage::ImageRgba32F(_));
    let shown = match is_light {
        true => {
            let picture = picture.into_rgb32f();
            let is_large = picture.width().max(picture.height()) > largest;
            develop(&if is_large { average(&picture, largest) } else { picture })
        }
        false => {
            let (width, height) = fit(&picture, Some(largest));
            resize(picture, width, height).into_rgb8()
        }
    };
    let mut out = Vec::new();
    let written = JpegEncoder::new_with_quality(&mut out, SKY_QUALITY).encode_image(&shown);
    written.map_err(|error| Error::file("convert", file, error))?;
    Ok(out)
}

/// Which way green points in a normal map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Green {
    /// As in OpenGL, glTF and Blender.
    Up,
    /// As in DirectX and Unreal.
    Down,
}

/// Finds out which way green points, from the picture alone.
///
/// Bumps come from heights, and the slope of heights along x, followed along y, is the
/// same as the other way round. With green pointing the wrong way, it is the opposite.
/// `None` if the picture is too flat or too rough to say.
pub fn green(picture: &DynamicImage) -> Option<Green> {
    /// So many pixels in the middle are enough.
    const PART: u32 = 1024;
    /// Small bumps show in single pixels, but grain hides larger ones there.
    const BLOCKS: [u32; 2] = [1, 4];
    /// How sure the answer has to be, from 0 to 1.
    const SURE: f64 = 0.12;
    let (width, height) = (picture.width().min(PART), picture.height().min(PART));
    let part = picture.crop_imm((picture.width() - width) / 2, (picture.height() - height) / 2, width, height).into_rgb32f();
    let sure: Vec<f64> = BLOCKS.iter().map(|&block| twist(&part, block)).filter(|twist| twist.abs() >= SURE).collect();
    match (sure.iter().any(|twist| *twist < 0.0), sure.iter().any(|twist| *twist > 0.0)) {
        (true, false) => Some(Green::Up),
        (false, true) => Some(Green::Down),
        _ => None,
    }
}

/// From -1 to 1, how much the slopes agree that green points down. Of the average of
/// blocks of pixels.
fn twist(picture: &Rgb32FImage, block: u32) -> f64 {
    /// Slopes steeper than this are walls, where the numbers get wild.
    const STEEP: f32 = 0.2;
    let (width, height) = (picture.width() / block, picture.height() / block);
    let slope = |x: u32, y: u32| {
        let mut sum = [0.0; 3];
        for pixel in 0..block * block {
            let own = picture.get_pixel(x * block + pixel % block, y * block + pixel / block).0;
            (0..3).for_each(|channel| sum[channel] += own[channel] * 2.0 - 1.0);
        }
        let [r, g, b] = sum;
        (b > STEEP * (block * block) as f32).then(|| (f64::from(r / b), f64::from(g / b)))
    };
    let slopes: Vec<_> = (0..height).flat_map(|y| (0..width).map(move |x| (x, y))).map(|(x, y)| slope(x, y)).collect();
    let (mut both, mut across, mut down) = (0.0, 0.0, 0.0);
    for y in 1..height as usize {
        for x in 1..width as usize {
            let at = (y - 1) * width as usize + x - 1;
            let (Some(here), Some(right), Some(below)) = (slopes[at], slopes[at + 1], slopes[at + width as usize]) else {
                continue;
            };
            let (a, b) = (below.0 - here.0, right.1 - here.1);
            both += a * b;
            across += a * a;
            down += b * b;
        }
    }
    let spread: f64 = across * down;
    if spread > 0.0 { both / spread.sqrt() } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A normal map of round hills.
    fn hills(green: Green) -> DynamicImage {
        let height = |x: f32, y: f32| (x * 0.21).sin() * (y * 0.17 + x * 0.05).cos() * 3.0;
        RgbImage::from_fn(128, 128, |x, y| {
            let (x, y) = (x as f32, y as f32);
            let (dx, dy) = (height(x + 0.5, y) - height(x - 0.5, y), height(x, y + 0.5) - height(x, y - 0.5));
            // Down in the picture is down in the world.
            let g = if green == Green::Up { dy } else { -dy };
            let length = (dx * dx + dy * dy + 1.0).sqrt();
            image::Rgb([-dx, g, 1.0].map(|value| ((value / length * 0.5 + 0.5) * 255.0).round() as u8))
        })
        .into()
    }

    #[test]
    fn pixels_say_which_way_green_points() {
        assert_eq!(green(&hills(Green::Up)), Some(Green::Up));
        assert_eq!(green(&hills(Green::Down)), Some(Green::Down));
        assert_eq!(green(&RgbImage::from_pixel(64, 64, image::Rgb([128, 128, 255])).into()), None);
    }

    #[test]
    fn channels_come_from_several_files() {
        let folder = tempfile::tempdir().unwrap();
        let save = |name: &str, side: u32, color: [u8; 3]| {
            let path = folder.path().join(name);
            RgbImage::from_pixel(side, side, image::Rgb(color)).save(&path).unwrap();
            path
        };
        let gloss = save("gloss.png", 8, [200, 200, 200]);
        let packed = save("packed.png", 4, [10, 20, 30]);
        let recipe = Recipe {
            channels: [Fill::Value(255), Fill::inverted(&gloss, Channel::All), Fill::from(&packed, Channel::Blue)],
            alpha: None,
            is_color: false,
            largest: None,
        };
        let made = image::load_from_memory(&recipe.make().unwrap()).unwrap().into_rgb8();
        assert_eq!(made.dimensions(), (8, 8));
        assert_eq!(made.get_pixel(3, 3).0, [255, 55, 30]);
        let small = Recipe { largest: Some(2), ..recipe };
        assert_eq!(image::load_from_memory(&small.make().unwrap()).unwrap().width(), 2);
    }
}
