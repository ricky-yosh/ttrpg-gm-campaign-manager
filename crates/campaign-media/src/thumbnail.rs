//! Bounded private map artwork thumbnails. This is NOT player projection:
//! no fog, overlay, coordinates, labels or public frame enters the result.
use super::{
    decode_error, redact::decode_still_map, validate_webp_container, PreparedImage,
    CONVERSION_LOCK, MAX_DIMENSION, MAX_IMAGE_BYTES, MAX_PIXELS,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{
    codecs::webp::{WebPDecoder, WebPEncoder},
    imageops::FilterType,
    DynamicImage, ExtendedColorType, ImageDecoder, ImageEncoder, ImageFormat, Limits, RgbaImage,
};
use std::io::Cursor;

pub const GM_MAP_THUMBNAIL_MAX_WIDTH: u32 = 160;
pub const GM_MAP_THUMBNAIL_MAX_HEIGHT: u32 = 112;
pub const GM_MAP_THUMBNAIL_MAX_BYTES: usize = 96 * 1024;
const HEADER: &str = "data:image/webp;base64,";

pub fn gm_map_thumbnail_size(width: u32, height: u32) -> Result<[u32; 2], String> {
    if width == 0
        || height == 0
        || width > MAX_DIMENSION
        || height > MAX_DIMENSION
        || u64::from(width) * u64::from(height) > MAX_PIXELS
    {
        return Err("Invalid map artwork dimensions for private thumbnail.".into());
    }
    let tw = GM_MAP_THUMBNAIL_MAX_WIDTH;
    let th = GM_MAP_THUMBNAIL_MAX_HEIGHT;
    if width <= tw && height <= th {
        return Ok([width, height]);
    }
    // Integer contain-fit, with no upsampling/cropping. Source and cap
    // dimensions are already bounded; products fit u32.
    if width * th > height * tw {
        Ok([tw, (height * tw / width).max(1)])
    } else {
        Ok([(width * th / height).max(1), th])
    }
}

/// Construct a new small lossless WebP from a verified, accepted GM map's
/// source bytes. Preserve aspect ratio and alpha; discard source metadata.
pub fn prepare_gm_map_thumbnail(
    bytes: &[u8],
    mime: &str,
    width: u32,
    height: u32,
) -> Result<PreparedImage, String> {
    let [tw, th] = gm_map_thumbnail_size(width, height)?;
    let format = match mime {
        "image/png" => ImageFormat::Png,
        "image/jpeg" => ImageFormat::Jpeg,
        "image/webp" => ImageFormat::WebP,
        _ => return Err("Private map thumbnail requires PNG, JPEG or WebP artwork.".into()),
    };
    if bytes.is_empty()
        || bytes.len() > MAX_IMAGE_BYTES
        || image::guess_format(bytes).ok() != Some(format)
    {
        return Err("Invalid private map thumbnail source size or MIME type.".into());
    }
    let _guard = CONVERSION_LOCK
        .lock()
        .map_err(|_| "Image conversion is unavailable. Restart the app.".to_string())?;
    let decoded = decode_still_map(bytes)?;
    if decoded.width() != width || decoded.height() != height {
        return Err("Map artwork dimensions do not match its accepted record.".into());
    }
    let rgba = if (width, height) == (tw, th) {
        decoded.into_rgba8()
    } else {
        decoded
            .resize_exact(tw, th, FilterType::Triangle)
            .into_rgba8()
    };
    let mut webp = Vec::new();
    WebPEncoder::new_lossless(&mut webp)
        .write_image(rgba.as_raw(), tw, th, ExtendedColorType::Rgba8)
        .map_err(decode_error)?;
    if webp.len() > GM_MAP_THUMBNAIL_MAX_BYTES
        || !validate_webp_container(&webp)?.is_clean_lossless()
    {
        return Err("Private map thumbnail exceeds its output budget.".into());
    }
    Ok(PreparedImage {
        data_url: format!("{HEADER}{}", STANDARD.encode(webp)),
        width: tw,
        height: th,
    })
}

/// Native GM-only receiver: verify a clean bounded raster and its exact
/// dimensions before allocation. Never fall back to the source or player art.
pub fn decode_gm_map_thumbnail(
    data_url: &str,
    width: u32,
    height: u32,
) -> Result<RgbaImage, String> {
    if width == 0
        || height == 0
        || width > GM_MAP_THUMBNAIL_MAX_WIDTH
        || height > GM_MAP_THUMBNAIL_MAX_HEIGHT
    {
        return Err("Invalid private map thumbnail dimensions.".into());
    }
    let encoded = data_url
        .strip_prefix(HEADER)
        .ok_or("Unsupported private map thumbnail encoding.")?;
    if encoded.is_empty() || encoded.len() > GM_MAP_THUMBNAIL_MAX_BYTES.div_ceil(3) * 4 {
        return Err("Private map thumbnail exceeds its encoded budget.".into());
    }
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Private map thumbnail could not be read.".to_owned())?;
    if bytes.is_empty() || bytes.len() > GM_MAP_THUMBNAIL_MAX_BYTES {
        return Err("Private map thumbnail exceeds its byte budget.".into());
    }
    let layout = validate_webp_container(&bytes)?;
    if !layout.is_clean_lossless() {
        return Err("Private map thumbnail is not clean lossless WebP.".into());
    }
    // The validated VP8L header stores coded dimensions before the
    // alpha-used bit. Check the exact small frame before constructing a
    // decoder, rather than trusting an unbounded compressed claim.
    let alpha = layout
        .lossless_alpha_offset
        .ok_or("Missing private lossless frame.")?;
    let bits = u32::from_le_bytes(
        bytes
            .get(
                alpha
                    .checked_sub(3)
                    .ok_or("Invalid private lossless frame.")?..=alpha,
            )
            .and_then(|raw| raw.try_into().ok())
            .ok_or("Invalid private lossless frame.")?,
    );
    if ((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1) != (width, height) {
        return Err("Private map thumbnail coded dimensions differ.".into());
    }
    let normalized = layout.rgba_input(&bytes);
    let mut decoder = WebPDecoder::new(Cursor::new(normalized.as_ref())).map_err(decode_error)?;
    if decoder.has_animation() || decoder.dimensions() != (width, height) {
        return Err("Private map thumbnail dimensions or still-image format differ.".into());
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(GM_MAP_THUMBNAIL_MAX_WIDTH);
    limits.max_image_height = Some(GM_MAP_THUMBNAIL_MAX_HEIGHT);
    limits.max_alloc = Some(1024 * 1024);
    decoder.set_limits(limits).map_err(decode_error)?;
    if decoder.total_bytes() > u64::from(width) * u64::from(height) * 4 {
        return Err("Private map thumbnail decoded bytes exceed budget.".into());
    }
    Ok(DynamicImage::from_decoder(decoder)
        .map_err(decode_error)?
        .into_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::png::PngEncoder, Rgba};

    fn png(width: u32, height: u32) -> Vec<u8> {
        let pixels = RgbaImage::from_fn(width, height, |x, _| {
            if x < width / 2 {
                Rgba([220, 30, 40, 255])
            } else {
                Rgba([20, 180, 220, 128])
            }
        });
        let mut png = Vec::new();
        PngEncoder::new(&mut png)
            .write_image(pixels.as_raw(), width, height, ExtendedColorType::Rgba8)
            .unwrap();
        png
    }

    #[test]
    fn bounded_contain_thumbnail_preserves_whole_image_alpha_and_declared_size() {
        let png = png(400, 300);
        let image = prepare_gm_map_thumbnail(&png, "image/png", 400, 300).unwrap();
        assert_eq!([image.width, image.height], [149, 112]);
        let pixels = decode_gm_map_thumbnail(&image.data_url, image.width, image.height).unwrap();
        assert_eq!(*pixels.get_pixel(5, 55), Rgba([220, 30, 40, 255]));
        assert_eq!(*pixels.get_pixel(140, 55), Rgba([20, 180, 220, 128]));
        assert!(image.data_url.len() <= HEADER.len() + GM_MAP_THUMBNAIL_MAX_BYTES.div_ceil(3) * 4);
        assert_eq!(gm_map_thumbnail_size(7, 3).unwrap(), [7, 3]);
        assert_eq!(gm_map_thumbnail_size(1, 1000).unwrap(), [1, 112]);
        assert_eq!(gm_map_thumbnail_size(1000, 1).unwrap(), [160, 1]);
    }

    #[test]
    fn invalid_mime_dimensions_oversize_or_unexpected_encoding_are_rejected() {
        let png = png(8, 6);
        assert!(prepare_gm_map_thumbnail(&png, "image/jpeg", 8, 6).is_err());
        assert!(prepare_gm_map_thumbnail(&png, "image/png", 9, 6).is_err());
        assert!(gm_map_thumbnail_size(0, 6).is_err());
        assert!(gm_map_thumbnail_size(16383, 16383).is_err());
        let image = prepare_gm_map_thumbnail(&png, "image/png", 8, 6).unwrap();
        assert!(decode_gm_map_thumbnail(&image.data_url, 9, 6).is_err());
        assert!(decode_gm_map_thumbnail(&image.data_url, 161, 6).is_err());
        assert!(decode_gm_map_thumbnail("assets/private.webp", 8, 6).is_err());
        let oversized = format!(
            "{HEADER}{}",
            "A".repeat(GM_MAP_THUMBNAIL_MAX_BYTES.div_ceil(3) * 4 + 4)
        );
        assert!(decode_gm_map_thumbnail(&oversized, 8, 6).is_err());
    }
}
