use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Cursor, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

use image::{
    ImageDecoder, ImageEncoder, ImageFormat, ImageReader,
    codecs::{jpeg::JpegEncoder, png::PngEncoder},
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub const UPLOAD_LIMIT: usize = 5 * 1024 * 1024;
const MAX_SIDE: u32 = 6_000;
const MAX_PIXELS: u64 = 12_000_000;
const PREVIEW_SIDE: u32 = 640;

#[derive(Debug)]
pub enum ImageError {
    Invalid,
    TooLarge,
    Storage,
}

pub struct SanitizedImage {
    pub png: Vec<u8>,
    pub preview: Vec<u8>,
}

pub fn sanitize(input: &[u8], format: ImageFormat) -> Result<SanitizedImage, ImageError> {
    if input.len() > UPLOAD_LIMIT {
        return Err(ImageError::TooLarge);
    }
    if !matches!(format, ImageFormat::Jpeg | ImageFormat::Png)
        || image::guess_format(input).ok() != Some(format)
    {
        return Err(ImageError::Invalid);
    }
    let mut reader = ImageReader::with_format(Cursor::new(input), format);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err(ImageError::TooLarge);
    }
    let orientation = decoder.orientation().map_err(decode_error)?;
    let mut pixels = image::DynamicImage::from_decoder(decoder).map_err(decode_error)?;
    pixels.apply_orientation(orientation);
    // Use opaque pixels for both outputs so transparent areas cannot carry hidden RGB values.
    let rgba = pixels.into_rgba8();
    let rgb = image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let alpha = u16::from(a);
        image::Rgb(
            [r, g, b]
                .map(|channel| ((u16::from(channel) * alpha + 255 * (255 - alpha)) / 255) as u8),
        )
    });
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(
            rgb.as_raw(),
            rgb.width(),
            rgb.height(),
            image::ExtendedColorType::Rgb8,
        )
        .map_err(|_| ImageError::Storage)?;
    let preview_pixels = image::DynamicImage::from(rgb).thumbnail(PREVIEW_SIDE, PREVIEW_SIDE);
    let mut preview = Vec::new();
    JpegEncoder::new_with_quality(&mut preview, 85)
        .encode_image(&preview_pixels)
        .map_err(|_| ImageError::Storage)?;
    Ok(SanitizedImage { png, preview })
}

fn decode_error(error: image::ImageError) -> ImageError {
    match error {
        image::ImageError::Limits(_) => ImageError::TooLarge,
        _ => ImageError::Invalid,
    }
}

pub fn configured_dir() -> PathBuf {
    std::env::var_os("EVIDENCE_DIR")
        .filter(|value| !value.is_empty())
        .map_or_else(|| PathBuf::from("data/evidence"), PathBuf::from)
}

pub fn store(dir: &Path, image: SanitizedImage) -> io::Result<[u8; 32]> {
    let checksum: [u8; 32] = Sha256::digest(&image.png).into();
    let stem = hex::encode(checksum);
    DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    install(&path(dir, &stem, false), &image.png)?;
    install(&path(dir, &stem, true), &image.preview)?;
    File::open(dir)?.sync_all()?;
    Ok(checksum)
}

pub fn path(dir: &Path, checksum: &str, preview: bool) -> PathBuf {
    let extension = if preview { "jpg" } else { "png" };
    dir.join(format!("{checksum}.{extension}"))
}

fn install(path: &Path, data: &[u8]) -> io::Result<()> {
    let staging = path.with_file_name(format!(".{}.tmp", Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staging)?;
    let result = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        // A reader can only see a complete object, including when uploads race.
        match fs::hard_link(&staging, path) {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Ok(()),
            result => result,
        }
    })();
    let cleanup = fs::remove_file(staging);
    result.and(cleanup)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jpeg_exif_gps_is_removed_from_both_outputs() {
        let mut jpeg = Vec::new();
        JpegEncoder::new(&mut jpeg)
            .encode_image(&image::RgbImage::from_pixel(2, 2, image::Rgb([20, 40, 80])))
            .unwrap();
        // Little-endian TIFF with a GPS IFD pointer and latitude reference.
        let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x25\x88\x04\0\x01\0\0\0\x1a\0\0\0\0\0\0\0\x01\0\x01\0\x02\0\x02\0\0\0N\0\0\0\0\0\0\0";
        let mut source = jpeg[..2].to_vec();
        source.extend([0xff, 0xe1]);
        source.extend(((exif.len() + 2) as u16).to_be_bytes());
        source.extend(exif);
        source.extend(&jpeg[2..]);
        let metadata = ImageReader::with_format(Cursor::new(&source), ImageFormat::Jpeg)
            .into_decoder()
            .unwrap()
            .exif_metadata()
            .unwrap()
            .unwrap();
        assert!(metadata.windows(2).any(|tag| tag == [0x25, 0x88]));
        let image = sanitize(&source, ImageFormat::Jpeg).unwrap();
        for (bytes, format) in [
            (&image.png, ImageFormat::Png),
            (&image.preview, ImageFormat::Jpeg),
        ] {
            assert!(
                ImageReader::with_format(Cursor::new(bytes), format)
                    .into_decoder()
                    .unwrap()
                    .exif_metadata()
                    .unwrap()
                    .is_none()
            );
        }
        let plain = sanitize(&jpeg, ImageFormat::Jpeg).unwrap();
        assert_eq!(image.png, plain.png);
    }

    #[test]
    fn rejects_mismatched_type_and_oversized_dimensions() {
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(
                &vec![0; (MAX_SIDE as usize + 1) * 3],
                MAX_SIDE + 1,
                1,
                image::ExtendedColorType::Rgb8,
            )
            .unwrap();
        assert!(matches!(
            sanitize(&png, ImageFormat::Jpeg),
            Err(ImageError::Invalid)
        ));
        assert!(matches!(
            sanitize(&png, ImageFormat::Png),
            Err(ImageError::TooLarge)
        ));
    }
}
