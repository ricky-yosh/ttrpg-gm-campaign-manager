//! Fresh player-safe raster projection of a GM map. Fog is applied to decoded
//! pixels before encoding; no original file, metadata, transparency-hidden RGB,
//! or source reference is returned to the player.
use super::{
    decode_error, PreparedImage, CONVERSION_LOCK, MAX_DECODE_ALLOC, MAX_DIMENSION, MAX_IMAGE_BYTES,
    MAX_PIXELS,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use image::{
    codecs::{jpeg::JpegDecoder, png::PngDecoder, webp::WebPDecoder},
    metadata::Orientation,
    DynamicImage, ImageDecoder, ImageFormat, Limits,
};
use std::io::Cursor;

/// Upper bound on mask dimensions, independent of authored source dimensions.
const MAX_MASK_RESOLUTION: usize = 256;
/// Opaque, neutral concealed terrain color; never source-derived.
const FOG_COLOR: [u8; 4] = [20, 22, 27, 255];

/// Integral image of concealed tiles, providing O(1) full-footprint privacy
/// decisions for each decoded pixel even if a small image spans many tiles.
struct HiddenTiles {
    resolution: usize,
    sums: Vec<u32>,
}

impl HiddenTiles {
    fn new(resolution: usize, revealed: &[u8]) -> Result<Self, String> {
        if !(1..=MAX_MASK_RESOLUTION).contains(&resolution) {
            return Err("Invalid map fog mask resolution.".into());
        }
        let count = resolution * resolution;
        if revealed.len() != count.div_ceil(8) {
            return Err("Invalid map fog mask length.".into());
        }
        if !count.is_multiple_of(8) {
            let used_bits = (1u8 << (count % 8)) - 1;
            if revealed[revealed.len() - 1] & !used_bits != 0 {
                return Err("Invalid unused map fog mask bits.".into());
            }
        }
        let stride = resolution + 1;
        let mut sums = vec![0; stride * stride];
        for y in 0..resolution {
            let mut row_hidden = 0;
            for x in 0..resolution {
                let i = y * resolution + x;
                let hidden = revealed[i / 8] & (1 << (i % 8)) == 0;
                row_hidden += u32::from(hidden);
                sums[(y + 1) * stride + x + 1] = sums[y * stride + x + 1] + row_hidden;
            }
        }
        Ok(Self { resolution, sums })
    }

    /// Tile ranges intersecting each source pixel's normalized rectangular
    /// footprint with positive area. Use integer arithmetic to avoid rounding
    /// a fog boundary outward due to floating point error.
    fn ranges(&self, dimension: u32) -> Vec<(usize, usize)> {
        let dimension64 = u64::from(dimension);
        let resolution = self.resolution as u64;
        (0..dimension)
            .map(|pixel| {
                let start = (u64::from(pixel) * resolution) / dimension64;
                let end = ((u64::from(pixel) + 1) * resolution).div_ceil(dimension64);
                (start as usize, end as usize)
            })
            .collect()
    }

    /// A pixel is revealed only when *every* tile it overlaps is revealed.
    fn revealed(&self, (x0, x1): (usize, usize), (y0, y1): (usize, usize)) -> bool {
        let stride = self.resolution + 1;
        // Add the positive terms first (bounded by 2×65536) to avoid unsigned
        // intermediate subtraction underflow for an arbitrary rectangle.
        self.sums[y1 * stride + x1] + self.sums[y0 * stride + x0]
            == self.sums[y0 * stride + x1] + self.sums[y1 * stride + x0]
    }
}

/// Decode actual supported still image bytes. The same image limits and
/// process-wide conversion lock apply to this operation as to image imports.
/// Authored coordinates are never silently rotated or reflected: artwork with
/// nonidentity orientation metadata needs an explicit normalization/remapping
/// policy before it can be projected.
pub(crate) fn decode_still_map(bytes: &[u8]) -> Result<DynamicImage, String> {
    if bytes.is_empty() || bytes.len() > MAX_IMAGE_BYTES {
        return Err("Map image must be between 1 byte and 10 MiB.".into());
    }
    let format = image::guess_format(bytes)
        .map_err(|_| "Choose a PNG, JPEG, or still WebP map image.".to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_DIMENSION);
    limits.max_image_height = Some(MAX_DIMENSION);
    limits.max_alloc = Some(MAX_DECODE_ALLOC);
    // Lossless WebP's alpha-used bit is a hint rather than authoritative
    // transparency. Force RGBA decoding of a private validated copy so
    // transparent source RGB never survives compositing as opaque pixels.
    let webp_rgba = if format == ImageFormat::WebP {
        super::validate_webp_container(bytes)?.rgba_input(bytes)
    } else {
        std::borrow::Cow::Borrowed(bytes)
    };
    let cursor = Cursor::new(webp_rgba.as_ref());
    let mut decoder: Box<dyn ImageDecoder> = match format {
        ImageFormat::Png => {
            let decoder = PngDecoder::with_limits(cursor, limits.clone()).map_err(decode_error)?;
            if decoder.is_apng().map_err(decode_error)? {
                return Err("Animated map images are not supported.".into());
            }
            Box::new(decoder)
        }
        ImageFormat::Jpeg => Box::new(JpegDecoder::new(cursor).map_err(decode_error)?),
        ImageFormat::WebP => {
            let decoder = WebPDecoder::new(cursor).map_err(decode_error)?;
            if decoder.has_animation() {
                return Err("Animated map images are not supported.".into());
            }
            Box::new(decoder)
        }
        _ => return Err("Choose a PNG, JPEG, or still WebP map image.".into()),
    };
    decoder.set_limits(limits).map_err(decode_error)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("Map image must contain at most 40 million pixels.".into());
    }
    if decoder.total_bytes() > MAX_DECODE_ALLOC {
        return Err("Map image exceeds the decoding memory limit.".into());
    }
    let orientation = decoder.orientation().map_err(decode_error)?;
    if orientation != Orientation::NoTransforms {
        return Err("Map artwork has rotation or reflection metadata. Normalize the artwork and explicitly remap or reset its fog and placements before presenting.".into());
    }
    DynamicImage::from_decoder(decoder).map_err(decode_error)
}

/// Decode and validate a public map raster in a single pass. Current public
/// map frames are fresh, opaque, lossless WebP images with matching declared
/// dimensions and no orientation transform. Return the exact checked RGBA8
/// pixels so renderers need not decode the same data a second time. No source
/// artwork, metadata, path, or lossy fallback can enter this boundary.
pub fn decode_player_map_raster_base64(
    encoded: &str,
    expected_width: u32,
    expected_height: u32,
) -> Result<image::RgbaImage, String> {
    if expected_width == 0
        || expected_height == 0
        || expected_width > MAX_DIMENSION
        || expected_height > MAX_DIMENSION
        || u64::from(expected_width) * u64::from(expected_height) > MAX_PIXELS
        || encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4
    {
        return Err("Invalid player map raster dimensions or length.".into());
    }
    let _guard = CONVERSION_LOCK
        .lock()
        .map_err(|_| "Image conversion is unavailable. Restart the app.".to_string())?;
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Player map raster could not be read.".to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES || !super::validate_webp_container(&bytes)?.is_clean_lossless()
    {
        return Err(
            "Player map rasters must be lossless WebP images without ancillary metadata.".into(),
        );
    }
    let decoded = decode_still_map(&bytes)?;
    if decoded.width() != expected_width || decoded.height() != expected_height {
        return Err("Player map raster dimensions do not match the checkpoint.".into());
    }
    let rgba = decoded.into_rgba8();
    if rgba.pixels().any(|pixel| pixel[3] != 255) {
        return Err("Player map rasters must be opaque.".into());
    }
    Ok(rgba)
}

/// Validate a persisted player raster without retaining its pixels.
/// Package load and native rendering use exactly the same strict decoder.
pub fn validate_player_map_raster_base64(
    encoded: &str,
    expected_width: u32,
    expected_height: u32,
) -> Result<(), String> {
    decode_player_map_raster_base64(encoded, expected_width, expected_height).map(|_| ())
}

/// Encode a freshly redacted still WebP. `encoded` contains raw source image
/// bytes as base64 (no MIME prefix). The mask is square, row-major, least-
/// significant-bit first (1 = revealed). No input/output filesystem mutation.
///
/// Each source pixel must have its entire normalized footprint in revealed
/// tiles. Concealed pixels get new opaque RGB *and* alpha; visible pixels are
/// composited over the same neutral color so invisible RGB from transparent
/// source layers cannot survive. Fresh lossless encoding never forwards the
/// source bytes or metadata. No raw-image fallback on any failure.
pub fn redact_map_image_base64(
    encoded: &str,
    expected_width: u32,
    expected_height: u32,
    mask_resolution: usize,
    revealed: &[u8],
) -> Result<PreparedImage, String> {
    if expected_width == 0
        || expected_height == 0
        || expected_width > MAX_DIMENSION
        || expected_height > MAX_DIMENSION
        || u64::from(expected_width) * u64::from(expected_height) > MAX_PIXELS
    {
        return Err("Invalid declared map image dimensions.".into());
    }
    let tiles = HiddenTiles::new(mask_resolution, revealed)?;
    if encoded.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err("Map image must be 10 MiB or smaller.".into());
    }
    let _guard = CONVERSION_LOCK
        .lock()
        .map_err(|_| "Image conversion is unavailable. Restart the app.".to_string())?;
    let bytes = STANDARD
        .decode(encoded)
        .map_err(|_| "Map image could not be read.".to_string())?;
    let decoded = decode_still_map(&bytes)?;
    if decoded.width() != expected_width || decoded.height() != expected_height {
        return Err("Decoded map image dimensions do not match its declared dimensions.".into());
    }
    let mut rgba = decoded.into_rgba8();
    let x_ranges = tiles.ranges(expected_width);
    let y_ranges = tiles.ranges(expected_height);
    for (x, y, pixel) in rgba.enumerate_pixels_mut() {
        if !tiles.revealed(x_ranges[x as usize], y_ranges[y as usize]) {
            pixel.0 = FOG_COLOR;
        } else if pixel[3] != 255 {
            let alpha = u32::from(pixel[3]);
            for channel in 0..3 {
                pixel[channel] = ((u32::from(pixel[channel]) * alpha
                    + u32::from(FOG_COLOR[channel]) * (255 - alpha)
                    + 127)
                    / 255) as u8;
            }
            pixel[3] = 255;
        }
    }
    let output = encode_with_budget(MAX_IMAGE_BYTES, |effort| {
        // Every attempt receives only the same already-redacted opaque pixels.
        // Lossless quality controls compression effort, never pixel fidelity.
        webp::Encoder::from_rgba(rgba.as_raw(), expected_width, expected_height)
            .encode_simple(true, effort)
            .map_err(|_| "Player map image could not be encoded.".to_string())
    })?;
    Ok(PreparedImage {
        data_url: format!(
            "data:image/webp;base64,{}",
            STANDARD.encode(output.as_ref())
        ),
        width: expected_width,
        height: expected_height,
    })
}

/// Prefer a quicker lossless encode. Only an otherwise successful oversized
/// result warrants trying the previous maximum effort once, on the same pixels.
/// Keep at most one encoded allocation alive. Empty outputs and encoder errors
/// are failures, not a reason to retry or use the original image.
fn encode_with_budget<T: std::ops::Deref<Target = [u8]>>(
    limit: usize,
    mut encode: impl FnMut(f32) -> Result<T, String>,
) -> Result<T, String> {
    let output = encode(20.0)?;
    if output.is_empty() {
        return Err("Player map image could not be encoded.".into());
    }
    if output.len() <= limit {
        return Ok(output);
    }
    drop(output);
    let output = encode(100.0)?;
    if output.is_empty() {
        return Err("Player map image could not be encoded.".into());
    }
    if output.len() > limit {
        return Err("Redacted player map image exceeds 10 MiB. Choose a smaller map.".into());
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageEncoder, Rgba, RgbaImage};

    fn png(pixels: &RgbaImage) -> String {
        let mut encoded = Vec::new();
        image::codecs::png::PngEncoder::new(&mut encoded)
            .write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                image::ExtendedColorType::Rgba8,
            )
            .unwrap();
        STANDARD.encode(encoded)
    }

    fn output_pixels(image: &PreparedImage) -> RgbaImage {
        let bytes = STANDARD
            .decode(
                image
                    .data_url
                    .strip_prefix("data:image/webp;base64,")
                    .unwrap(),
            )
            .unwrap();
        image::load_from_memory(&bytes).unwrap().into_rgba8()
    }

    #[test]
    fn fallback_only_for_successful_oversize_and_drops_before_retry() {
        use std::{cell::Cell, ops::Deref};
        struct Tracked<'a> {
            bytes: Vec<u8>,
            live: &'a Cell<usize>,
        }
        impl Deref for Tracked<'_> {
            type Target = [u8];
            fn deref(&self) -> &[u8] {
                &self.bytes
            }
        }
        impl Drop for Tracked<'_> {
            fn drop(&mut self) {
                self.live.set(self.live.get() - 1);
            }
        }
        let trial = |first: Result<usize, String>, second: Result<usize, String>| {
            let calls = Cell::new(0);
            let live = Cell::new(0);
            let output = encode_with_budget(8, |effort| {
                assert_eq!(live.get(), 0, "oversized first allocation must be gone");
                let call = calls.get();
                calls.set(call + 1);
                let size = match call {
                    0 => {
                        assert_eq!(effort, 20.0);
                        first.clone()
                    }
                    1 => {
                        assert_eq!(effort, 100.0);
                        second.clone()
                    }
                    _ => panic!("more than one retry"),
                }?;
                live.set(1);
                Ok(Tracked {
                    bytes: vec![1; size],
                    live: &live,
                })
            });
            let result = output.map(|bytes| bytes.len());
            assert_eq!(live.get(), 0);
            (calls.get(), result)
        };
        assert_eq!(trial(Ok(8), Ok(2)), (1, Ok(8)));
        assert_eq!(trial(Ok(9), Ok(8)), (2, Ok(8)));
        for first in [Ok(0), Err("encoder error".into())] {
            let (calls, result) = trial(first, Ok(8));
            assert_eq!(calls, 1);
            assert!(result.is_err());
        }
        for second in [Ok(9), Ok(0), Err("encoder error".into())] {
            let (calls, result) = trial(Ok(9), second);
            assert_eq!(calls, 2);
            assert!(result.is_err());
        }
    }

    #[test]
    fn real_lower_effort_and_size_fallback_decode_identical_pixels() {
        // Highly repetitive synthetic atlas. Use a smaller injected budget to
        // exercise real fallback without allocating a 10 MiB test image.
        let (width, height) = (1024, 768);
        let pixels = RgbaImage::from_fn(width, height, |x, y| {
            if x >= width / 2 {
                Rgba(FOG_COLOR)
            } else if (x % 64).abs_diff(y % 64) <= 1 {
                Rgba([120, 160, 155, 255])
            } else {
                Rgba([
                    26 + (x / 64 % 3) as u8 * 20,
                    90 + (y / 64 % 4) as u8 * 15,
                    100,
                    255,
                ])
            }
        });
        let encode = |effort| {
            webp::Encoder::from_rgba(pixels.as_raw(), width, height)
                .encode_simple(true, effort)
                .map_err(|e| format!("{e:?}"))
        };
        let low = encode(20.0).unwrap();
        let high = encode(100.0).unwrap();
        assert!(low.len() > high.len());
        let high_size = high.len();
        drop(high);
        let mut calls = Vec::new();
        let fallback = encode_with_budget(high_size, |effort| {
            calls.push(effort);
            encode(effort)
        })
        .unwrap();
        assert_eq!(calls, [20.0, 100.0]);
        assert_eq!(fallback.len(), high_size);
        for webp in [low, fallback] {
            let encoded = STANDARD.encode(webp.as_ref());
            validate_player_map_raster_base64(&encoded, width, height).unwrap();
            let decoded = image::load_from_memory(webp.as_ref()).unwrap().into_rgba8();
            assert_eq!(decoded, pixels);
        }
    }

    #[test]
    fn diverse_fog_projection_is_exact_opaque_and_hidden_pixels_do_not_affect_bytes() {
        let (width, height) = (256, 192);
        let source = RgbaImage::from_fn(width, height, |x, y| {
            Rgba([
                ((x * 13 + y * 17) % 256) as u8,
                ((x * 19 + y * 23) % 256) as u8,
                ((x * 29 + y * 31) % 256) as u8,
                ((x * 7 + y * 11) % 256) as u8,
            ])
        });
        let changed = RgbaImage::from_fn(width, height, |x, y| {
            if x < width / 2 {
                *source.get_pixel(x, y)
            } else {
                Rgba([255, 1, 2, 255])
            }
        });
        let first = redact_map_image_base64(&png(&source), width, height, 2, &[0b0101]).unwrap();
        let second = redact_map_image_base64(&png(&changed), width, height, 2, &[0b0101]).unwrap();
        assert_eq!(first, second);
        validate_player_map_raster_base64(
            first
                .data_url
                .strip_prefix("data:image/webp;base64,")
                .unwrap(),
            width,
            height,
        )
        .unwrap();
        let decoded = output_pixels(&first);
        for (x, y, pixel) in decoded.enumerate_pixels() {
            let expected = if x >= width / 2 {
                Rgba(FOG_COLOR)
            } else {
                let raw = source.get_pixel(x, y).0;
                let alpha = u32::from(raw[3]);
                let channel = |i: usize| {
                    ((u32::from(raw[i]) * alpha + u32::from(FOG_COLOR[i]) * (255 - alpha) + 127)
                        / 255) as u8
                };
                Rgba([channel(0), channel(1), channel(2), 255])
            };
            assert_eq!(*pixel, expected);
        }
    }

    #[test]
    fn persisted_player_raster_requires_actual_opaque_lossless_dimensions() {
        let pixels = RgbaImage::from_fn(3, 2, |x, _| {
            Rgba([100, 50, 20, if x == 0 { 128 } else { 255 }])
        });
        let projection = redact_map_image_base64(&png(&pixels), 3, 2, 1, &[1]).unwrap();
        let encoded = projection
            .data_url
            .strip_prefix("data:image/webp;base64,")
            .unwrap();
        validate_player_map_raster_base64(encoded, 3, 2).unwrap();
        let rgba = decode_player_map_raster_base64(encoded, 3, 2).unwrap();
        assert_eq!(rgba, output_pixels(&projection));
        assert_eq!(rgba.get_pixel(0, 0).0, [60, 36, 23, 255],);
        assert_eq!(rgba.get_pixel(1, 0).0, [100, 50, 20, 255]);
        assert!(decode_player_map_raster_base64(encoded, 2, 2).is_err());
        assert!(validate_player_map_raster_base64(encoded, 2, 2).is_err());
        assert!(validate_player_map_raster_base64("not base64", 3, 2).is_err());

        let transparent = webp::Encoder::from_rgba(pixels.as_raw(), 3, 2)
            .encode_simple(true, 100.0)
            .unwrap()
            .to_vec();
        assert!(validate_player_map_raster_base64(&STANDARD.encode(transparent), 3, 2).is_err());
        let lossy = webp::Encoder::from_rgba(pixels.as_raw(), 3, 2)
            .encode_simple(false, 82.0)
            .unwrap()
            .to_vec();
        assert!(validate_player_map_raster_base64(&STANDARD.encode(lossy), 3, 2).is_err());
    }

    #[test]
    fn lossless_webp_uses_rgba_compositing_for_transparent_and_opaque_sources() {
        let mut pixels = RgbaImage::new(2, 1);
        pixels.put_pixel(0, 0, Rgba([250, 1, 99, 0]));
        pixels.put_pixel(1, 0, Rgba([30, 100, 180, 255]));
        let input = webp::Encoder::from_rgba(pixels.as_raw(), 2, 1)
            .encode_simple(true, 100.0)
            .unwrap()
            .to_vec();
        let projected = redact_map_image_base64(&STANDARD.encode(&input), 2, 1, 1, &[1]).unwrap();
        let output = output_pixels(&projected);
        assert_eq!(*output.get_pixel(0, 0), Rgba(FOG_COLOR));
        assert_eq!(*output.get_pixel(1, 0), Rgba([30, 100, 180, 255]));

        let rgb = vec![20, 40, 80, 100, 120, 140];
        let opaque = webp::Encoder::from_rgb(&rgb, 2, 1)
            .encode_simple(true, 100.0)
            .unwrap()
            .to_vec();
        let layout = super::super::validate_webp_container(&opaque).unwrap();
        let normalized = layout.rgba_input(&opaque);
        let decoder = WebPDecoder::new(Cursor::new(normalized.as_ref())).unwrap();
        assert_eq!(decoder.color_type(), image::ColorType::Rgba8);
        let projected = redact_map_image_base64(&STANDARD.encode(&opaque), 2, 1, 1, &[1]).unwrap();
        let output = output_pixels(&projected);
        assert_eq!(*output.get_pixel(0, 0), Rgba([20, 40, 80, 255]));
        assert_eq!(*output.get_pixel(1, 0), Rgba([100, 120, 140, 255]));
    }

    #[test]
    fn hidden_source_pixels_cannot_change_redacted_output() {
        let visible = Rgba([30, 100, 180, 255]);
        let first = RgbaImage::from_fn(4, 4, |x, _| {
            if x < 2 {
                visible
            } else {
                Rgba([255, 0, 0, 255])
            }
        });
        let second = RgbaImage::from_fn(
            4,
            4,
            |x, _| {
                if x < 2 {
                    visible
                } else {
                    Rgba([1, 200, 3, 0])
                }
            },
        );
        // 2×2 mask, both left-side cells revealed.
        let first = redact_map_image_base64(&png(&first), 4, 4, 2, &[0b0101]).unwrap();
        let second = redact_map_image_base64(&png(&second), 4, 4, 2, &[0b0101]).unwrap();
        // Stronger than checking only rendered appearance: the same public
        // pixels produce identical encoded bytes regardless of hidden terrain.
        assert_eq!(first, second);
        let decoded = output_pixels(&first);
        for (x, _, pixel) in decoded.enumerate_pixels() {
            assert_eq!(*pixel, if x < 2 { visible } else { Rgba(FOG_COLOR) });
        }
    }

    #[test]
    fn nondivisible_pixels_straddling_fog_are_concealed() {
        let pixels = RgbaImage::from_pixel(3, 1, Rgba([200, 30, 50, 255]));
        let output = redact_map_image_base64(&png(&pixels), 3, 1, 2, &[0b0101]).unwrap();
        let decoded = output_pixels(&output);
        assert_eq!(*decoded.get_pixel(0, 0), Rgba([200, 30, 50, 255]));
        assert_eq!(*decoded.get_pixel(1, 0), Rgba(FOG_COLOR));
        assert_eq!(*decoded.get_pixel(2, 0), Rgba(FOG_COLOR));
        // Tiny source pixel spans every mask tile, and one concealed tile is
        // sufficient to deny it.
        let tiny = png(&RgbaImage::from_pixel(1, 1, Rgba([255, 0, 0, 255])));
        let output = redact_map_image_base64(&tiny, 1, 1, 2, &[0b0111]).unwrap();
        assert_eq!(*output_pixels(&output).get_pixel(0, 0), Rgba(FOG_COLOR));
    }

    #[test]
    fn fully_revealed_map_is_reencoded_and_transparent_rgb_removed() {
        let source = png(&RgbaImage::from_fn(2, 1, |x, _| {
            if x == 0 {
                Rgba([255, 0, 0, 0])
            } else {
                Rgba([10, 20, 30, 255])
            }
        }));
        let output = redact_map_image_base64(&source, 2, 1, 1, &[1]).unwrap();
        assert_eq!((output.width, output.height), (2, 1));
        assert!(!output.data_url.contains(&source));
        let decoded = output_pixels(&output);
        assert_eq!(*decoded.get_pixel(0, 0), Rgba(FOG_COLOR));
        assert_eq!(*decoded.get_pixel(1, 0), Rgba([10, 20, 30, 255]));
    }

    /// An asymmetric, square source cannot be validated by width/height alone:
    /// reflection and quarter-turn orientation metadata still change which
    /// terrain a previously authored normalized reveal would expose.
    #[test]
    fn oriented_webp_map_is_rejected_even_when_dimensions_match() {
        let pixels = RgbaImage::from_fn(2, 2, |x, y| {
            Rgba([10 + (x * 90) as u8, 20 + (y * 100) as u8, 30, 255])
        });
        for (exif_value, expected_orientation) in [
            (1, Orientation::NoTransforms),
            (2, Orientation::FlipHorizontal),
            (6, Orientation::Rotate90),
        ] {
            // Raw little-endian TIFF with one IFD entry (tag 0x0112,
            // orientation). WebP stores raw Exif bytes in its EXIF chunk.
            let exif = vec![
                b'I', b'I', 0x2a, 0, 8, 0, 0, 0, 1, 0, 0x12, 0x01, 3, 0, 1, 0, 0, 0, exif_value, 0,
                0, 0, 0, 0, 0, 0,
            ];
            let mut bytes = Vec::new();
            let mut encoder = image::codecs::webp::WebPEncoder::new_lossless(&mut bytes);
            encoder.set_exif_metadata(exif).unwrap();
            encoder
                .write_image(pixels.as_raw(), 2, 2, image::ExtendedColorType::Rgba8)
                .unwrap();
            let mut decoder = WebPDecoder::new(Cursor::new(&bytes)).unwrap();
            assert_eq!(decoder.dimensions(), (2, 2));
            assert_eq!(decoder.orientation().unwrap(), expected_orientation);
            let encoded = STANDARD.encode(bytes);
            // Even identity orientation metadata is unnecessary in an
            // already-generated public checkpoint and must not be forwarded.
            assert!(validate_player_map_raster_base64(&encoded, 2, 2).is_err());
            let result = redact_map_image_base64(&encoded, 2, 2, 2, &[0b0101]);
            if expected_orientation == Orientation::NoTransforms {
                let decoded = output_pixels(&result.unwrap());
                assert_eq!(decoded.get_pixel(0, 0), pixels.get_pixel(0, 0));
                assert_eq!(decoded.get_pixel(0, 1), pixels.get_pixel(0, 1));
                assert_eq!(*decoded.get_pixel(1, 0), Rgba(FOG_COLOR));
            } else {
                assert!(result
                    .unwrap_err()
                    .contains("rotation or reflection metadata"));
            }
        }
    }

    #[test]
    fn decoded_dimensions_mismatch_rejects_without_resampling() {
        let source = png(&RgbaImage::from_pixel(2, 3, Rgba([10, 20, 30, 255])));
        let error = redact_map_image_base64(&source, 3, 2, 2, &[0b0101]).unwrap_err();
        assert!(error.contains("declared dimensions"));
    }

    #[test]
    fn truncated_webp_source_fails_without_raw_fallback() {
        let pixels = RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 255]));
        let mut bytes = Vec::new();
        image::codecs::webp::WebPEncoder::new_lossless(&mut bytes)
            .write_image(pixels.as_raw(), 2, 2, image::ExtendedColorType::Rgba8)
            .unwrap();
        assert!(redact_map_image_base64(&STANDARD.encode(&bytes), 2, 2, 2, &[0]).is_ok());
        bytes.pop();
        assert!(redact_map_image_base64(&STANDARD.encode(&bytes), 2, 2, 2, &[0]).is_err());
    }

    #[test]
    fn malformed_map_or_mask_fails_without_raw_fallback() {
        let source = png(&RgbaImage::from_pixel(2, 2, Rgba([10, 20, 30, 255])));
        for (width, height, resolution, mask) in [
            (0, 2, 2, vec![0]),
            (1, 2, 2, vec![0]), // decoded dimensions do not match declaration
            (2, 2, 0, vec![0]),
            (2, 2, MAX_MASK_RESOLUTION + 1, vec![0]),
            (2, 2, 2, vec![]),
            (2, 2, 2, vec![0, 0]),
            (2, 2, 2, vec![0b1000_0000]), // unused padding bit set
        ] {
            assert!(redact_map_image_base64(&source, width, height, resolution, &mask).is_err());
        }
        for encoded in [
            "not base64".into(),
            STANDARD.encode(b"<svg/>"),
            STANDARD.encode(b"RIFF\x04\0\0\0WEBP"),
            source[..source.len() / 2].to_owned(),
        ] {
            assert!(redact_map_image_base64(&encoded, 2, 2, 2, &[0]).is_err());
        }
    }
}
