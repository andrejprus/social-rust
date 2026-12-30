//! Uploaded pictures. Every one is decoded and written again, so that nothing but its pixels
//! is stored: no location, camera or other metadata, and no file that only poses as a picture.
//! They lie on a private disk; whoever owns what they are attached to decides who sees them.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, imageops::FilterType};
use laravel::model::{create, update};
use laravel::storage::{self, FileResponse};
use laravel::time::Timestamp;

use crate::models::{MEDIA_DISK, MediaAsset, MediaStatus};
use sha2::{Digest, Sha256};

/// The longest side that is kept.
const MAX_SIDE: u32 = 2560;
/// A side longer than this is refused before anything is decoded.
const MAX_INPUT_SIDE: u32 = 8000;
/// The memory decoding one picture may take.
const MAX_ALLOCATION: u64 = 256 * 1024 * 1024;
const QUALITY: u8 = 85;

/// A picture ready to be stored.
struct Encoded {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    mime: &'static str,
    extension: &'static str,
}

/// Decodes a JPEG, PNG or WebP file, turns it upright as its camera noted and writes it anew.
/// `None` for anything else, for a broken file and for one that is too large.
fn reencode(bytes: &[u8]) -> Option<Encoded> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format()?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_INPUT_SIDE);
    limits.max_image_height = Some(MAX_INPUT_SIDE);
    limits.max_alloc = Some(MAX_ALLOCATION);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    picture.apply_orientation(orientation);
    if picture.width().max(picture.height()) > MAX_SIDE {
        picture = picture.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle);
    }

    let mut written = Vec::new();
    let (mime, extension) = match format {
        ImageFormat::Jpeg => {
            JpegEncoder::new_with_quality(&mut written, QUALITY)
                .encode_image(&picture.to_rgb8())
                .ok()?;
            ("image/jpeg", "jpg")
        }
        ImageFormat::Png => {
            picture
                .write_to(&mut Cursor::new(&mut written), ImageFormat::Png)
                .ok()?;
            ("image/png", "png")
        }
        ImageFormat::WebP => {
            picture
                .write_to(&mut Cursor::new(&mut written), ImageFormat::WebP)
                .ok()?;
            ("image/webp", "webp")
        }
        _ => return None,
    };

    Some(Encoded {
        bytes: written,
        width: picture.width(),
        height: picture.height(),
        mime,
        extension,
    })
}

pub fn content_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A picture written to the private disk.
pub struct Stored {
    pub path: String,
    pub width: i64,
    pub height: i64,
    pub mime: &'static str,
    pub size: i64,
    pub hash: String,
}

/// [`keep_on`] the disk of attached pictures.
pub async fn keep(stem: &str, bytes: Vec<u8>) -> laravel::Result<Option<Stored>> {
    keep_on(MEDIA_DISK, stem, bytes).await
}

/// Writes an upload anew and stores it on `disk` as `stem` with the extension of its format;
/// `None` if it is not a picture that can be kept. The one way an uploaded or fetched picture
/// reaches a disk. Call outside a transaction: it works on files.
pub async fn keep_on(disk: &str, stem: &str, bytes: Vec<u8>) -> laravel::Result<Option<Stored>> {
    let encoded = tokio::task::spawn_blocking(move || reencode(&bytes))
        .await
        .map_err(std::io::Error::other)?;
    let Some(encoded) = encoded else {
        return Ok(None);
    };
    let stored = Stored {
        path: format!("{stem}.{}", encoded.extension),
        width: i64::from(encoded.width),
        height: i64::from(encoded.height),
        mime: encoded.mime,
        size: i64::try_from(encoded.bytes.len()).unwrap_or(i64::MAX),
        hash: content_hash(&encoded.bytes),
    };
    storage::disk(disk)?.put(&stored.path, encoded.bytes).await?;

    Ok(Some(stored))
}

/// Stores an upload as a new picture of `owner`; `None` as in [`keep`].
pub async fn store(owner: u64, bytes: Vec<u8>) -> laravel::Result<Option<MediaAsset>> {
    let public_id = laravel::str::random(24);
    let Some(picture) = keep(&public_id, bytes).await? else {
        return Ok(None);
    };

    let stored = create!(MediaAsset {
        public_id: public_id,
        owner_id: owner,
        path: picture.path.clone(),
        mime: picture.mime,
        width: picture.width,
        height: picture.height,
        bytes: picture.size,
        status: MediaStatus::Ready,
        content_hash: Some(picture.hash),
    })
    .await;
    // A row that could not be written must not leave a file behind.
    if stored.is_err() {
        delete_files([picture.path]).await?;
    }

    Ok(Some(stored?))
}

/// Notes since when nothing has named these pictures, or with `None` that something does.
pub async fn mark_loose(assets: &[u64], since: Option<Timestamp>) -> laravel::Result<()> {
    for id in assets {
        if let Some(mut asset) = MediaAsset::find(*id).await? {
            update!(asset { loose_since: since }).await?;
        }
    }

    Ok(())
}

/// Removes stored files. Call after the transaction that removed their rows has committed.
pub async fn delete_files(paths: impl IntoIterator<Item = String>) -> laravel::Result<()> {
    let disk = storage::disk(MEDIA_DISK)?;
    for path in paths {
        disk.delete(&path).await?;
    }

    Ok(())
}

/// The paths of every picture of one account, to remove once the account is gone.
pub async fn files_of(owner: u64) -> laravel::Result<Vec<String>> {
    Ok(MediaAsset::query()
        .filter(MediaAsset::owner_id.eq(owner))
        .get()
        .await?
        .iter()
        .map(|asset| asset.path.clone())
        .collect())
}

/// A stored file that is not a picture of a post, for a handler that has let the reader in.
pub fn path(path: &str) -> laravel::Result<FileResponse> {
    storage::disk(MEDIA_DISK)?.response(path)
}

/// The file itself, for a handler that has already decided the reader may see it.
pub fn file(asset: &MediaAsset) -> laravel::Result<FileResponse> {
    storage::disk(MEDIA_DISK)?.response(&asset.path)
}
