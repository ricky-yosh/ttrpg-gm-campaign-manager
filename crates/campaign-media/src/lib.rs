//! UI-independent image preparation; no filesystem or campaign mutations.
mod redact;
mod thumbnail;
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{
    codecs::{jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
    DynamicImage, ImageDecoder, ImageFormat, Limits,
};
pub use redact::{
    decode_player_map_raster_base64, redact_map_image_base64, validate_player_map_raster_base64,
};
use std::{borrow::Cow, io::Cursor, sync::Mutex};
pub use thumbnail::{
    decode_gm_map_thumbnail, gm_map_thumbnail_size, prepare_gm_map_thumbnail,
    GM_MAP_THUMBNAIL_MAX_BYTES, GM_MAP_THUMBNAIL_MAX_HEIGHT, GM_MAP_THUMBNAIL_MAX_WIDTH,
};

static CONVERSION_LOCK: Mutex<()> = Mutex::new(());

const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_PIXELS: u64 = 40_000_000;
// libwebp's lossy encoder supports at most 16383 pixels on either axis.
const MAX_DIMENSION: u32 = 16_383;
const MAX_DECODE_ALLOC: u64 = 256 * 1024 * 1024;

fn decode_error(error: image::ImageError) -> String {
    match error {
        image::ImageError::Limits(_) => {
            "Image exceeds the decoding memory or dimension limit.".into()
        }
        _ => "This image is invalid or could not be decoded. Try another file.".into(),
    }
}

/// Validate the actual still-WebP container and coded-frame dimensions
/// before constructing a decoder or reading metadata. RIFF chunk lengths must
/// fit the supplied bounded file, and an extended canvas must agree with its
/// image frame. This avoids relying on decoder allocation hints for metadata.
struct WebpLayout {
    lossless_alpha_offset: Option<usize>,
    extended_flags_offset: Option<usize>,
    ancillary_or_unknown_chunks: bool,
}

impl WebpLayout {
    fn is_clean_lossless(&self) -> bool {
        self.lossless_alpha_offset.is_some() && !self.ancillary_or_unknown_chunks
    }

    /// VP8L's alpha-used bit is only a hint. For player raster compositing,
    /// decode a private copy as RGBA even when the source hints are false,
    /// rather than accidentally discarding transparency before redaction.
    fn rgba_input<'a>(&self, bytes: &'a [u8]) -> Cow<'a, [u8]> {
        let Some(lossless) = self.lossless_alpha_offset else {
            return Cow::Borrowed(bytes);
        };
        let extended = self.extended_flags_offset;
        if bytes[lossless] & 0x10 != 0 && extended.is_none_or(|offset| bytes[offset] & 0x10 != 0) {
            return Cow::Borrowed(bytes);
        }
        let mut copy = bytes.to_vec();
        copy[lossless] |= 0x10;
        if let Some(offset) = extended {
            copy[offset] |= 0x10;
        }
        Cow::Owned(copy)
    }
}

fn validate_webp_container(bytes: &[u8]) -> Result<WebpLayout, String> {
    let invalid = || "Invalid or incomplete WebP image container.".to_string();
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return Err(invalid());
    }
    let declared = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| invalid())?);
    let end = usize::try_from(declared)
        .ok()
        .and_then(|size| size.checked_add(8))
        .filter(|size| *size == bytes.len())
        .ok_or_else(invalid)?;
    let checked_dimensions = |width: u32, height: u32| {
        if width == 0
            || height == 0
            || width > MAX_DIMENSION
            || height > MAX_DIMENSION
            || u64::from(width) * u64::from(height) > MAX_PIXELS
        {
            Err("Image exceeds the decoding dimension or pixel limit.".to_string())
        } else {
            Ok((width, height))
        }
    };
    let mut offset = 12usize;
    let mut canvas = None;
    let mut frame = None;
    let mut extended_flags = 0u8;
    let mut metadata_flags = 0u8;
    let mut alpha_chunk = false;
    let mut layout = WebpLayout {
        lossless_alpha_offset: None,
        extended_flags_offset: None,
        ancillary_or_unknown_chunks: false,
    };
    while offset < end {
        let header_end = offset
            .checked_add(8)
            .filter(|size| *size <= end)
            .ok_or_else(invalid)?;
        let kind = &bytes[offset..offset + 4];
        let length = u32::from_le_bytes(
            bytes[offset + 4..header_end]
                .try_into()
                .map_err(|_| invalid())?,
        );
        let length = usize::try_from(length).map_err(|_| invalid())?;
        let chunk_end = header_end
            .checked_add(length)
            .filter(|size| *size <= end)
            .ok_or_else(invalid)?;
        let chunk = &bytes[header_end..chunk_end];
        offset = chunk_end
            .checked_add(length & 1)
            .filter(|size| *size <= end)
            .ok_or_else(invalid)?;
        match kind {
            b"VP8X" => {
                // Extended format must begin with VP8X, with no reserved bits.
                if header_end != 20
                    || chunk.len() != 10
                    || canvas.is_some()
                    || chunk[0] & 0xc1 != 0
                    || chunk[1..4] != [0, 0, 0]
                {
                    return Err(invalid());
                }
                extended_flags = chunk[0];
                layout.extended_flags_offset = Some(header_end);
                if chunk[0] & 0x02 != 0 {
                    return Err("Animated images are not supported. Choose a still image.".into());
                }
                let dimension = |values: &[u8]| {
                    u32::from(values[0])
                        | (u32::from(values[1]) << 8)
                        | (u32::from(values[2]) << 16)
                };
                canvas = Some(checked_dimensions(
                    dimension(&chunk[4..7]) + 1,
                    dimension(&chunk[7..10]) + 1,
                )?);
            }
            b"VP8 " => {
                if frame.is_some()
                    || chunk.len() < 10
                    || chunk[0] & 1 != 0
                    || chunk[3..6] != [0x9d, 0x01, 0x2a]
                {
                    return Err(invalid());
                }
                let width = u32::from(u16::from_le_bytes([chunk[6], chunk[7]]) & 0x3fff);
                let height = u32::from(u16::from_le_bytes([chunk[8], chunk[9]]) & 0x3fff);
                frame = Some(checked_dimensions(width, height)?);
            }
            b"VP8L" => {
                if frame.is_some() || chunk.len() < 5 || chunk[0] != 0x2f {
                    return Err(invalid());
                }
                let bits = u32::from_le_bytes(chunk[1..5].try_into().map_err(|_| invalid())?);
                if bits >> 29 != 0 {
                    return Err(invalid());
                }
                frame = Some(checked_dimensions(
                    (bits & 0x3fff) + 1,
                    ((bits >> 14) & 0x3fff) + 1,
                )?);
                layout.lossless_alpha_offset = Some(header_end + 4);
                if alpha_chunk
                    || (canvas.is_some() && (extended_flags & 0x10 != 0) != (bits & (1 << 28) != 0))
                {
                    return Err("WebP transparency metadata does not agree.".into());
                }
            }
            b"ALPH" => {
                if alpha_chunk || canvas.is_none() || frame.is_some() || extended_flags & 0x10 == 0
                {
                    return Err("Invalid WebP transparency metadata.".into());
                }
                alpha_chunk = true;
            }
            b"ICCP" | b"EXIF" | b"XMP " => {
                let flag = match kind {
                    b"ICCP" => 0x20,
                    b"EXIF" => 0x08,
                    _ => 0x04,
                };
                if canvas.is_none() || metadata_flags & flag != 0 || extended_flags & flag == 0 {
                    return Err("Ambiguous WebP metadata.".into());
                }
                metadata_flags |= flag;
                layout.ancillary_or_unknown_chunks = true;
            }
            b"ANIM" | b"ANMF" => {
                return Err("Animated images are not supported. Choose a still image.".into());
            }
            // Source preparation may preserve bounded ancillary data, but
            // freshly generated player rasters must never carry it.
            _ => layout.ancillary_or_unknown_chunks = true,
        }
    }
    let frame = frame.ok_or_else(invalid)?;
    if extended_flags & 0x2c != metadata_flags
        || (layout.lossless_alpha_offset.is_none() && (extended_flags & 0x10 != 0) != alpha_chunk)
    {
        return Err("WebP metadata flags do not agree with its chunks.".into());
    }
    if canvas.is_some_and(|canvas| canvas != frame) {
        return Err("WebP canvas and image frame dimensions do not agree.".into());
    }
    Ok(layout)
}

/// Pure conversion operation: no campaign changes, asset writes, or history entries.
fn convert_image(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err("Image must be between 1 byte and 10 MiB.".into());
    }
    let format = image::guess_format(bytes)
        .map_err(|_| "Choose a PNG, JPEG, or still WebP image.".to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    let cursor = Cursor::new(bytes);
    let mut decoder: Box<dyn ImageDecoder> = match format {
        ImageFormat::Png => {
            let decoder = PngDecoder::with_limits(cursor, limits.clone()).map_err(decode_error)?;
            if decoder.is_apng().map_err(decode_error)? {
                return Err("Animated images are not supported. Choose a still image.".into());
            }
            Box::new(decoder)
        }
        ImageFormat::Jpeg => Box::new(JpegDecoder::new(cursor).map_err(decode_error)?),
        ImageFormat::WebP => {
            validate_webp_container(bytes)?;
            let decoder = WebPDecoder::new(cursor).map_err(decode_error)?;
            if decoder.has_animation() {
                return Err("Animated images are not supported. Choose a still image.".into());
            }
            Box::new(decoder)
        }
        ImageFormat::Gif => {
            return Err(
                "GIF images are not supported. Choose a PNG, JPEG, or still WebP image.".into(),
            )
        }
        _ => return Err("Choose a PNG, JPEG, or still WebP image.".into()),
    };
    decoder.set_limits(limits).map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Image must contain at most 40 million pixels.".into());
    }
    if decoder.total_bytes() > MAX_DECODE_ALLOC {
        return Err("Image exceeds the decoding memory limit.".into());
    }
    let orientation = decoder.orientation().map_err(decode_error)?;
    let mut decoded = DynamicImage::from_decoder(decoder).map_err(decode_error)?;
    // Fully decode WebP to validate its payload, but preserve its original encoding.
    if format == ImageFormat::WebP {
        return Ok(bytes.to_vec());
    }
    decoded.apply_orientation(orientation);
    let rgba = decoded.into_rgba8();
    let encoded = webp::Encoder::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())
        .encode_simple(false, 82.0)
        .map_err(|_| "This image could not be encoded as WebP.".to_string())?;
    // Campaign storage currently enforces this limit on stored image data too.
    if encoded.len() > MAX_IMAGE_BYTES {
        return Err("Converted image exceeds 10 MiB. Choose a smaller image.".into());
    }
    Ok(encoded.to_vec())
}

/// Convert a compact base64 payload, serializing concurrent conversions so they
/// cannot multiply decoder memory use. Returns raw WebP bytes as base64.
pub fn convert_image_base64(encoded: &str) -> Result<String, String> {
    convert_encoded(encoded, |webp| Ok(STANDARD.encode(webp)))
}

/// A validated still WebP and its actual output dimensions. Preparation does
/// not create an asset, command history entry or campaign record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedImage {
    pub data_url: String,
    pub width: u32,
    pub height: u32,
}

/// Prepare compact input for a map, portrait or note-image draft. Dimensions
/// describe the converted bytes (including any applied EXIF orientation).
pub fn prepare_image_base64(encoded: &str) -> Result<PreparedImage, String> {
    convert_encoded(encoded, |webp| {
        let decoder = WebPDecoder::new(Cursor::new(webp.as_slice())).map_err(decode_error)?;
        let (width, height) = decoder.dimensions();
        Ok(PreparedImage {
            data_url: format!("data:image/webp;base64,{}", STANDARD.encode(webp)),
            width,
            height,
        })
    })
}

/// Verify an explicitly prepared public scene still WebP. Unlike the normal
/// import path, scene cues must not carry ancillary/unknown RIFF metadata.
/// This never silently converts another format or strips image metadata.
pub fn validate_prepared_scene_base64(encoded: &str) -> Result<PreparedImage, String> {
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("Scene image must be 10 MiB or smaller.".into());
    }
    let _guard = CONVERSION_LOCK
        .lock()
        .map_err(|_| "Image conversion is unavailable. Restart the app.".to_string())?;
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Scene image could not be read.".to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err("Scene image must be between 1 byte and 10 MiB.".into());
    }
    let layout = validate_webp_container(&bytes)?;
    if layout.ancillary_or_unknown_chunks {
        return Err("Public scene WebP must not contain ancillary metadata. Prepare a clean PNG/JPEG export or a metadata-free WebP.".into());
    }
    // Fully decode the actual still raster under the ordinary media limits.
    let verified = convert_image(&bytes)?;
    let decoder = WebPDecoder::new(Cursor::new(verified.as_slice())).map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    Ok(PreparedImage {
        data_url: format!("data:image/webp;base64,{}", STANDARD.encode(verified)),
        width,
        height,
    })
}

fn convert_encoded<T>(
    encoded: &str,
    output: impl FnOnce(Vec<u8>) -> Result<T, String>,
) -> Result<T, String> {
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("Image must be 10 MiB or smaller.".into());
    }
    let _guard = CONVERSION_LOCK
        .lock()
        .map_err(|_| "Image conversion is unavailable. Restart the app.".to_string())?;
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "This image could not be read.".to_string())?;
    output(convert_image(&bytes)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, Rgba, RgbaImage};

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        let pixels = RgbaImage::from_fn(7, 3, |x, _| {
            Rgba([30, 100, 180, if x == 0 { 0 } else { 128 }])
        });
        image::codecs::png::PngEncoder::new(&mut bytes)
            .write_image(pixels.as_raw(), 7, 3, image::ExtendedColorType::Rgba8)
            .unwrap();
        bytes
    }

    #[test]
    fn converts_real_png_preserving_dimensions_and_alpha() {
        let result = convert_image(&png()).unwrap();
        assert_eq!(image::guess_format(&result).unwrap(), ImageFormat::WebP);
        let decoded = image::load_from_memory(&result).unwrap().into_rgba8();
        assert_eq!(decoded.dimensions(), (7, 3));
        assert_eq!(decoded.get_pixel(0, 0)[3], 0);
        assert_eq!(decoded.get_pixel(1, 0)[3], 128);
        assert_eq!(convert_image(&result).unwrap(), result);
    }

    #[test]
    fn applies_jpeg_exif_orientation() {
        let pixels = image::RgbImage::from_pixel(7, 3, image::Rgb([30, 100, 180]));
        let mut jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new(&mut jpeg)
            .encode(pixels.as_raw(), 7, 3, image::ExtendedColorType::Rgb8)
            .unwrap();
        // APP1: Exif header, little-endian TIFF, orientation tag = 6 (rotate 90 CW).
        let exif = b"Exif\0\0II\x2a\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
        let mut oriented = jpeg[..2].to_vec();
        oriented.extend_from_slice(&[0xff, 0xe1]);
        oriented.extend_from_slice(&((exif.len() + 2) as u16).to_be_bytes());
        oriented.extend_from_slice(exif);
        oriented.extend_from_slice(&jpeg[2..]);
        let result = convert_image(&oriented).unwrap();
        assert_eq!(
            image::load_from_memory(&result)
                .unwrap()
                .into_rgba8()
                .dimensions(),
            (3, 7)
        );
        let prepared = prepare_image_base64(&STANDARD.encode(oriented)).unwrap();
        assert_eq!((prepared.width, prepared.height), (3, 7));
    }

    #[test]
    fn converts_base64_through_public_preparation_boundary() {
        let bytes = png();
        let expected = STANDARD.encode(convert_image(&bytes).unwrap());
        assert_eq!(
            convert_image_base64(&STANDARD.encode(bytes)).unwrap(),
            expected
        );
        assert_eq!(convert_image_base64(&expected).unwrap(), expected);
        assert!(convert_image_base64("not valid base64").is_err());
        assert!(convert_image_base64("").is_err());
        assert!(convert_image_base64(&"A".repeat(MAX_IMAGE_BYTES.div_ceil(3) * 4 + 1)).is_err());
    }

    #[test]
    fn public_preparation_returns_verified_webp_and_dimensions() {
        let encoded = STANDARD.encode(png());
        let prepared = prepare_image_base64(&encoded).unwrap();
        assert_eq!((prepared.width, prepared.height), (7, 3));
        let raw = prepared
            .data_url
            .strip_prefix("data:image/webp;base64,")
            .unwrap();
        assert_eq!(raw, convert_image_base64(&encoded).unwrap());
        assert_eq!(prepare_image_base64(raw).unwrap(), prepared);
        assert!(prepare_image_base64("not base64").is_err());
    }

    #[test]
    fn rejects_empty_oversized_unsupported_and_corrupt_inputs() {
        for bytes in [
            vec![],
            vec![0; MAX_IMAGE_BYTES + 1],
            b"GIF89a".to_vec(),
            b"<svg/>".to_vec(),
            b"RIFF\x04\0\0\0WEBP".to_vec(),
        ] {
            assert!(convert_image(&bytes).is_err());
        }
        let mut truncated = png();
        truncated.truncate(truncated.len() / 2);
        assert!(convert_image(&truncated).is_err());
    }

    #[test]
    fn validates_webp_container_before_reading_metadata() {
        let webp = convert_image(&png()).unwrap();
        assert!(validate_webp_container(&webp).is_ok());
        let rgb = vec![90; 7 * 3 * 3];
        for lossless in [false, true] {
            let simple = webp::Encoder::from_rgb(&rgb, 7, 3)
                .encode_simple(lossless, 82.0)
                .unwrap()
                .to_vec();
            assert!(validate_webp_container(&simple).is_ok());
            assert_eq!(convert_image(&simple).unwrap(), simple);
        }
        for end in [0, 4, 11, webp.len() - 1] {
            assert!(validate_webp_container(&webp[..end]).is_err());
            assert!(convert_image(&webp[..end]).is_err());
        }
        let mut trailing = webp.clone();
        trailing.push(0);
        assert!(validate_webp_container(&trailing).is_err());
        assert!(convert_image(&trailing).is_err());
    }

    #[test]
    fn rejects_excessive_pixels_before_decoding() {
        // Valid PNG header for 7000 × 7000 pixels; no large pixel allocation needed.
        let mut bytes = png();
        bytes[16..20].copy_from_slice(&7000u32.to_be_bytes());
        bytes[20..24].copy_from_slice(&7000u32.to_be_bytes());
        let crc = crc32(&bytes[12..29]);
        bytes[29..33].copy_from_slice(&crc.to_be_bytes());
        assert!(convert_image(&bytes).unwrap_err().contains("40 million"));
    }

    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = !0u32;
        for byte in bytes {
            crc ^= u32::from(*byte);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb88320 & (0u32.wrapping_sub(crc & 1)));
            }
        }
        !crc
    }

    #[test]
    fn rejects_animated_png() {
        let mut bytes = png();
        let mut chunk = Vec::from(&b"acTL"[..]);
        chunk.extend_from_slice(&1u32.to_be_bytes());
        chunk.extend_from_slice(&0u32.to_be_bytes());
        let crc = crc32(&chunk);
        let mut framed = 8u32.to_be_bytes().to_vec();
        framed.extend(chunk);
        framed.extend_from_slice(&crc.to_be_bytes());
        bytes.splice(33..33, framed);
        assert!(convert_image(&bytes).unwrap_err().contains("Animated"));
    }

    #[test]
    fn rejects_animated_webp() {
        let config = webp::WebPConfig::new().unwrap();
        let mut encoder = webp::AnimEncoder::new(7, 3, &config);
        let pixels = vec![128; 7 * 3 * 4];
        encoder.add_frame(webp::AnimFrame::from_rgba(&pixels, 7, 3, 0));
        let second = vec![255; 7 * 3 * 4];
        encoder.add_frame(webp::AnimFrame::from_rgba(&second, 7, 3, 100));
        let bytes = encoder.encode();
        assert!(convert_image(&bytes).unwrap_err().contains("Animated"));
    }
}
