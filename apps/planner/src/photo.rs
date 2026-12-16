//! Store a cropped profile thumbnail so the original file can be moved or removed.

use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    sync::Arc,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use gpui_fluent_ui::Image;
use image::{
    DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader, Limits,
    codecs::png::PngDecoder, imageops,
};

const SIDE: u32 = 128;
const MAX_ENCODED: usize = 96 * 1024;
const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_DECODED: u64 = 128 * 1024 * 1024;
const UNREADABLE: &str = "Could not read this photo. Choose another file.";
const INVALID: &str = "Choose a valid JPEG, PNG or WebP photo.";
const TOO_LARGE: &str = "Choose a smaller photo, up to 16 MB and 8192 pixels per side.";

fn limits(side: u32, bytes: u64) -> Limits {
    let mut limits = Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    limits.max_alloc = Some(bytes);
    limits
}

/// Run on the background executor. Only the oriented pixels go into the workspace.
pub(crate) fn import(path: &Path) -> Result<String, &'static str> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(MAX_FILE + 1).read_to_end(&mut bytes))
        .map_err(|_| UNREADABLE)?;
    if bytes.len() as u64 > MAX_FILE {
        return Err(TOO_LARGE);
    }

    let mut reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| INVALID)?;
    if !matches!(
        reader.format(),
        Some(ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::WebP)
    ) {
        return Err(INVALID);
    }
    reader.limits(limits(8192, MAX_DECODED));
    let mut decoder = reader.into_decoder().map_err(|error| match error {
        image::ImageError::Limits(_) => TOO_LARGE,
        _ => INVALID,
    })?;
    if decoder.total_bytes() > MAX_DECODED {
        return Err(TOO_LARGE);
    }
    let orientation = decoder.orientation().map_err(|_| INVALID)?;
    let photo = DynamicImage::from_decoder(decoder).map_err(|_| INVALID)?;
    // Centre the square before rotating so a phone photo never needs a second
    // full-size pixel buffer.
    let (width, height) = photo.dimensions();
    let side = width.min(height);
    let square = photo.view((width - side) / 2, (height - side) / 2, side, side);
    let mut avatar = DynamicImage::ImageRgba8(imageops::thumbnail(&*square, SIDE, SIDE));
    avatar.apply_orientation(orientation);
    let mut png = Cursor::new(Vec::new());
    avatar
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|_| INVALID)?;
    Ok(STANDARD.encode(png.into_inner()))
}

/// Fall back to initials when the saved thumbnail is missing or corrupt.
pub(crate) fn image(encoded: &str) -> Option<Arc<Image>> {
    if encoded.len() > MAX_ENCODED {
        return None;
    }
    let bytes = STANDARD.decode(encoded).ok()?;
    let decoder = PngDecoder::with_limits(Cursor::new(&bytes), limits(SIDE, 1024 * 1024)).ok()?;
    if decoder.dimensions() != (SIDE, SIDE) || decoder.is_apng().ok()? {
        return None;
    }
    DynamicImage::from_decoder(decoder).ok()?;
    Some(Arc::new(Image::from_bytes(
        gpui_fluent_ui::ImageFormat::Png,
        bytes,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GrayImage, ImageEncoder, Luma, codecs::jpeg::JpegEncoder};

    #[test]
    fn thumbnail_crops_the_centre_and_survives_removing_the_source() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("photo.png");
        GrayImage::from_fn(512, 256, |x, _| {
            Luma([if (128..384).contains(&x) { 255 } else { 0 }])
        })
        .save(&path)
        .unwrap();
        let encoded = import(&path).unwrap();
        folder.close().unwrap();
        assert!(image(&encoded).is_some());
        let photo = image::load_from_memory(&STANDARD.decode(encoded).unwrap()).unwrap();
        assert_eq!(photo.dimensions(), (SIDE, SIDE));
        assert!(photo.to_luma8().pixels().all(|pixel| pixel[0] == 255));
    }

    #[test]
    fn jpeg_orientation_is_applied_to_pixels() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("portrait.jpg");
        let mut encoder = JpegEncoder::new(File::create(&path).unwrap());
        // Little-endian TIFF with one EXIF field, orientation 6 (90° clockwise).
        encoder
            .set_exif_metadata(vec![
                73, 73, 42, 0, 8, 0, 0, 0, 1, 0, 18, 1, 3, 0, 1, 0, 0, 0, 6, 0, 0, 0, 0, 0, 0, 0,
            ])
            .unwrap();
        let source = GrayImage::from_fn(SIDE, SIDE, |x, _| {
            Luma([if x < SIDE / 2 { 0 } else { 255 }])
        });
        encoder.encode_image(&source).unwrap();
        drop(encoder);
        let png = STANDARD.decode(import(&path).unwrap()).unwrap();
        let photo = image::load_from_memory(&png).unwrap().to_luma8();
        assert!(photo.get_pixel(5, 5)[0] < 10);
        assert!(photo.get_pixel(5, SIDE - 5)[0] > 245);
    }

    #[test]
    fn rejects_invalid_or_oversized_inputs() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("photo.png");
        assert_eq!(import(&path), Err(UNREADABLE));
        std::fs::write(&path, b"invalid").unwrap();
        assert_eq!(import(&path), Err(INVALID));
        GrayImage::new(8193, 1).save(&path).unwrap();
        assert_eq!(import(&path), Err(TOO_LARGE));
        assert!(image(&STANDARD.encode(std::fs::read(&path).unwrap())).is_none());
        assert!(image("!").is_none());
        assert!(image(&"A".repeat(MAX_ENCODED + 1)).is_none());
    }
}
