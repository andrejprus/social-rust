//! What a badge must be to join a set. The file is a still PNG with little empty space around
//! the sign, told apart from the others also when small. It is decoded and written anew, so
//! that nothing but its pixels is kept.

use std::io::Cursor;

use image::imageops::{self, FilterType};
use image::{ImageFormat, ImageReader, Limits, RgbaImage};

use crate::domain::media;

pub const MAX_BYTES: usize = 256 * 1024;
const MIN_SIDE: u32 = 32;
const MAX_SIDE: u32 = 1024;
/// The longest side that is kept.
const KEPT_SIDE: u32 = 128;
/// The size at which two badges must still differ.
const SMALL: u32 = 20;
/// Mean difference of a channel, out of 255, below which two small badges look the same.
const ALIKE: u64 = 10;
/// A pixel fainter than this is not part of the sign.
const FAINT: u8 = 16;
/// The part of the sign that must stand out against a surface.
const CLEAR_SHARE: f64 = 0.25;
/// The card surfaces of the light and the dark theme, as `app.scss` sets them.
const SURFACES: [(&str, [u8; 3]); 2] = [("contrast_light", [255, 255, 255]), ("contrast_dark", [27, 29, 33])];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotPng,
    Animated,
    TooLarge,
    Dimensions,
    Empty,
    Margins,
}

pub struct Badge {
    pub bytes: Vec<u8>,
    /// The same for two files with the same graphics, however they were saved or padded.
    pub hash: String,
    /// The badge as it looks small, for telling it from others.
    pub small: Vec<u8>,
    /// Worth telling the designer; none of these refuses the file.
    pub warnings: Vec<&'static str>,
}

/// Whether the file holds more than one frame: the animation chunk of APNG stands before
/// the pictures.
fn animated(bytes: &[u8]) -> bool {
    let mut at = 8;
    while let Some(head) = bytes.get(at..at + 8) {
        let length = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as usize;
        match &head[4..] {
            b"acTL" => return true,
            b"IDAT" | b"IEND" => return false,
            _ => at = at.saturating_add(length).saturating_add(12),
        }
    }

    false
}

fn decode(bytes: &[u8]) -> Option<RgbaImage> {
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    reader.limits(limits);
    let mut picture = reader.decode().ok()?.to_rgba8();
    // What cannot be seen must not tell two files apart.
    for pixel in picture.pixels_mut() {
        if pixel[3] == 0 {
            pixel.0 = [0; 4];
        }
    }

    Some(picture)
}

/// `picture` on a clear square, so that shapes are compared as they would be shown.
fn square(picture: &RgbaImage) -> RgbaImage {
    let side = picture.width().max(picture.height());
    let mut canvas = RgbaImage::new(side, side);
    imageops::overlay(
        &mut canvas,
        picture,
        i64::from((side - picture.width()) / 2),
        i64::from((side - picture.height()) / 2),
    );

    canvas
}

fn shrunk(picture: &RgbaImage) -> Vec<u8> {
    let mut premultiplied = square(picture);
    for pixel in premultiplied.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in 0..3 {
            pixel[channel] = (u16::from(pixel[channel]) * alpha / 255) as u8;
        }
    }

    imageops::resize(&premultiplied, SMALL, SMALL, FilterType::Triangle).into_raw()
}

/// Whether two badges look the same at a small size.
pub fn alike(one: &[u8], other: &[u8]) -> bool {
    let differences: u64 = one.iter().zip(other).map(|(a, b)| u64::from(a.abs_diff(*b))).sum();

    one.len() == other.len() && differences < ALIKE * one.len() as u64
}

/// A stored badge as it looks small.
pub fn small_of(bytes: &[u8]) -> Option<Vec<u8>> {
    decode(bytes).map(|picture| shrunk(&picture))
}

fn luminance(colour: [f64; 3]) -> f64 {
    let linear = colour.map(|channel| {
        let channel = channel / 255.0;
        if channel <= 0.040_45 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    });

    0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
}

/// The share of the sign that reaches 3:1 against `surface`.
fn standing_out(picture: &RgbaImage, surface: [u8; 3]) -> f64 {
    let behind = surface.map(f64::from);
    let ground = luminance(behind);
    let (mut seen, mut clear) = (0_u32, 0_u32);
    for pixel in picture.pixels().filter(|pixel| pixel[3] >= FAINT) {
        let alpha = f64::from(pixel[3]) / 255.0;
        let mixed = [0, 1, 2].map(|at| f64::from(pixel[at]) * alpha + behind[at] * (1.0 - alpha));
        let own = luminance(mixed);
        let ratio = (own.max(ground) + 0.05) / (own.min(ground) + 0.05);
        seen += 1;
        clear += u32::from(ratio >= 3.0);
    }

    if seen == 0 {
        0.0
    } else {
        f64::from(clear) / f64::from(seen)
    }
}

/// Decodes and judges an upload. Works on pixels, so it is for a blocking thread.
pub fn check(bytes: &[u8]) -> Result<Badge, Refusal> {
    if bytes.len() > MAX_BYTES {
        return Err(Refusal::TooLarge);
    }
    if !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(Refusal::NotPng);
    }
    if animated(bytes) {
        return Err(Refusal::Animated);
    }
    let Some(picture) = decode(bytes) else {
        return Err(Refusal::Dimensions);
    };
    let (width, height) = picture.dimensions();
    if width.min(height) < MIN_SIDE {
        return Err(Refusal::Dimensions);
    }
    let mut bounds: Option<(u32, u32, u32, u32)> = None;
    for (x, y, pixel) in picture.enumerate_pixels() {
        if pixel[3] >= FAINT {
            let (left, top, right, bottom) = bounds.unwrap_or((x, y, x, y));
            bounds = Some((left.min(x), top.min(y), right.max(x), bottom.max(y)));
        }
    }
    let Some((left, top, right, bottom)) = bounds else {
        return Err(Refusal::Empty);
    };
    let (across, down) = (right - left + 1, bottom - top + 1);
    if across.max(down) * 2 < width.max(height) {
        return Err(Refusal::Margins);
    }
    let mut warnings = Vec::new();
    if picture.pixels().all(|pixel| pixel[3] >= FAINT) {
        warnings.push("no_transparency");
    }
    for (name, surface) in SURFACES {
        if standing_out(&picture, surface) < CLEAR_SHARE {
            warnings.push(name);
        }
    }

    let sign = imageops::crop_imm(&picture, left, top, across, down).to_image();
    let hash = media::content_hash(imageops::resize(&square(&sign), 64, 64, FilterType::Triangle).as_raw());
    let small = shrunk(&picture);
    let longest = width.max(height);
    let kept = if longest > KEPT_SIDE {
        let scale = |side: u32| (side * KEPT_SIDE / longest).max(1);
        imageops::resize(&picture, scale(width), scale(height), FilterType::Triangle)
    } else {
        picture
    };
    let mut written = Vec::new();
    kept.write_to(&mut Cursor::new(&mut written), ImageFormat::Png)
        .map_err(|_| Refusal::Dimensions)?;

    Ok(Badge {
        bytes: written,
        hash,
        small,
        warnings,
    })
}
