use super::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

/// Resolve the asset directory inside the package before creating image files.
pub(super) fn prepare_asset_directory(folder: &Path) -> Result<PathBuf, String> {
    let root = folder.canonicalize().map_err(|e| e.to_string())?;
    let directory = root.join("assets");
    fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let directory = directory.canonicalize().map_err(|e| e.to_string())?;
    if !directory.starts_with(&root) {
        return Err("Assets folder resolves outside the campaign package.".into());
    }
    Ok(directory)
}

#[cfg(feature = "legacy-sqlite")]
pub(super) fn transform_location_image(
    location: &mut Location,
    folder: &Path,
    saving: bool,
) -> Result<(), String> {
    let mut value = serde_json::to_value(&*location).map_err(|e| e.to_string())?;
    transform_images(&mut value, folder, saving)?;
    *location = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(feature = "legacy-sqlite")]
pub(super) fn transform_faction_image(
    faction: &mut Faction,
    folder: &Path,
    saving: bool,
) -> Result<(), String> {
    let mut value = serde_json::to_value(&*faction).map_err(|e| e.to_string())?;
    transform_images(&mut value, folder, saving)?;
    *faction = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(feature = "legacy-sqlite")]
pub(super) fn transform_presentation_images(
    presentation: &mut NpcPresentation,
    folder: &Path,
    saving: bool,
) -> Result<(), String> {
    let mut value = serde_json::to_value(&*presentation).map_err(|e| e.to_string())?;
    transform_images(&mut value, folder, saving)?;
    *presentation = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(feature = "legacy-sqlite")]
pub(super) fn transform_statblock_image(
    statblock: &mut NpcStatblock,
    folder: &Path,
    saving: bool,
) -> Result<(), String> {
    let mut value = serde_json::to_value(&*statblock).map_err(|e| e.to_string())?;
    transform_images(&mut value, folder, saving)?;
    *statblock = serde_json::from_value(value).map_err(|e| e.to_string())?;
    Ok(())
}

fn image_type(mime: &str) -> Result<&'static str, String> {
    match mime {
        "image/png" => Ok("png"),
        "image/jpeg" => Ok("jpg"),
        "image/gif" => Ok("gif"),
        "image/webp" => Ok("webp"),
        "image/svg+xml" => Ok("svg"),
        "image/avif" => Ok("avif"),
        _ => Err(format!("Unsupported image type: {mime}")),
    }
}

pub(super) fn decode_image_data_url(url: &str) -> Result<(Vec<u8>, &'static str), String> {
    let (header, encoded) = url.split_once(',').ok_or("Invalid image data.")?;
    let mime = header
        .strip_prefix("data:")
        .and_then(|s| s.strip_suffix(";base64"))
        .ok_or("Invalid image encoding.")?;
    let extension = image_type(mime)?;
    let bytes = STANDARD.decode(encoded).map_err(|e| e.to_string())?;
    Ok((bytes, extension))
}

fn parse_asset_reference(url: &str) -> Result<(&str, &'static str), String> {
    let filename = url
        .strip_prefix("assets/")
        .ok_or("Images must be imported files, not external URLs.")?;
    let (hash, extension) = filename.split_once('.').ok_or("Invalid image path.")?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid image path.".into());
    }
    let mime = match extension {
        "png" => "image/png",
        "jpg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        _ => return Err("Invalid image extension.".into()),
    };
    Ok((filename, mime))
}

pub(super) fn validate_player_asset_reference(url: &str) -> Result<&'static str, String> {
    let (_, mime) = parse_asset_reference(url)?;
    if !matches!(mime, "image/png" | "image/jpeg" | "image/webp") {
        return Err("Player images must use PNG, JPEG or WebP raster bytes.".into());
    }
    Ok(mime)
}

fn asset_file(url: &str, folder: &Path) -> Result<(PathBuf, &'static str), String> {
    let (filename, mime) = parse_asset_reference(url)?;
    let file = folder.join("assets").join(filename);
    // A moved campaign must never resolve an asset outside its own folder through a symlink.
    let root = folder.canonicalize().map_err(|e| e.to_string())?;
    let canonical = file
        .canonicalize()
        .map_err(|e| format!("Missing or unreadable image {filename}: {e}"))?;
    if !canonical.starts_with(&root) {
        return Err("Image resolves outside the campaign folder.".into());
    }
    Ok((canonical, mime))
}

fn read_verified_image(url: &str, folder: &Path) -> Result<(Vec<u8>, &'static str), String> {
    let (file, mime) = asset_file(url, folder)?;
    let bytes = fs::read(file).map_err(|e| e.to_string())?;
    let expected = format!("assets/{:x}.{}", Sha256::digest(&bytes), image_type(mime)?);
    if expected != url {
        return Err(format!("Image hash mismatch: {url}"));
    }
    Ok((bytes, mime))
}

pub(super) fn read_image_data_url(url: &str, folder: &Path) -> Result<String, String> {
    let (bytes, mime) = read_verified_image(url, folder)?;
    Ok(format!("data:{mime};base64,{}", STANDARD.encode(bytes)))
}

/// Read only a bounded, exact accepted GM map's still raster. Private
/// thumbnail preparation must not resolve external URLs, use unverified
/// package paths, or inherit player projection behavior.
pub(super) fn read_gm_thumbnail_source(
    url: &str,
    folder: Option<&Path>,
) -> Result<(Vec<u8>, &'static str), String> {
    const MAX_BYTES: usize = 10 * 1024 * 1024;
    if url.starts_with("data:") {
        let (header, encoded) = url.split_once(',').ok_or("Invalid map artwork data.")?;
        let mime = match header {
            "data:image/png;base64" => "image/png",
            "data:image/jpeg;base64" => "image/jpeg",
            "data:image/webp;base64" => "image/webp",
            _ => return Err("Private map thumbnail requires still raster artwork.".into()),
        };
        if encoded.is_empty() || encoded.len() > MAX_BYTES.div_ceil(3) * 4 {
            return Err("Private map thumbnail source exceeds its size limit.".into());
        }
        let bytes = STANDARD
            .decode(encoded)
            .map_err(|_| "Invalid map artwork data.")?;
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err("Private map thumbnail source exceeds its size limit.".into());
        }
        return Ok((bytes, mime));
    }
    let folder = folder.ok_or("Managed map artwork requires a saved campaign.")?;
    let (path, mime) = asset_file(url, folder)?;
    if !matches!(mime, "image/png" | "image/jpeg" | "image/webp") {
        return Err("Private map thumbnail requires still raster artwork.".into());
    }
    let check = |metadata: fs::Metadata| {
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > MAX_BYTES as u64 {
            return Err("Private map thumbnail source exceeds its size limit.".to_owned());
        }
        Ok(())
    };
    check(fs::metadata(&path).map_err(|e| e.to_string())?)?;
    let file = fs::File::open(path).map_err(|e| e.to_string())?;
    check(file.metadata().map_err(|e| e.to_string())?)?;
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err("Private map thumbnail source exceeds its size limit.".into());
    }
    let expected = format!("assets/{:x}.{}", Sha256::digest(&bytes), image_type(mime)?);
    if expected != url {
        return Err("Map artwork hash does not match its accepted asset reference.".into());
    }
    Ok((bytes, mime))
}

/// Hydrate a player raster under both an individual raw limit and the
/// caller's remaining serialized URL budget. Check file size before reading
/// and cap the read itself so a concurrent size change cannot amplify it.
pub(super) fn read_player_image_data_url(
    url: &str,
    folder: &Path,
    max_url_bytes: usize,
) -> Result<String, String> {
    const MAX_RASTER_BYTES: usize = 10 * 1024 * 1024;
    let (path, mime) = asset_file(url, folder)?;
    if !matches!(mime, "image/png" | "image/jpeg" | "image/webp") {
        return Err("Player images must use PNG, JPEG or WebP raster bytes.".into());
    }
    let header = format!("data:{mime};base64,");
    let raw_limit = max_url_bytes
        .checked_sub(header.len())
        .map(|available| (available / 4).saturating_mul(3))
        .unwrap_or(0)
        .min(MAX_RASTER_BYTES);
    let validate_size = |metadata: fs::Metadata| {
        if !metadata.is_file() || metadata.len() == 0 || metadata.len() > raw_limit as u64 {
            Err(
                "Player image exceeds the individual or remaining serialized byte limit."
                    .to_owned(),
            )
        } else {
            Ok(metadata)
        }
    };
    validate_size(fs::metadata(&path).map_err(|error| error.to_string())?)?;
    let file = fs::File::open(path).map_err(|error| error.to_string())?;
    let metadata = validate_size(file.metadata().map_err(|error| error.to_string())?)?;
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    file.take(raw_limit as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.is_empty() || bytes.len() > raw_limit {
        return Err(
            "Player image exceeds the individual or remaining serialized byte limit.".into(),
        );
    }
    let expected = format!("assets/{:x}.{}", Sha256::digest(&bytes), image_type(mime)?);
    if expected != url {
        return Err(format!("Image hash mismatch: {url}"));
    }
    Ok(format!("{header}{}", STANDARD.encode(bytes)))
}

/// Optimize one GM storage hydration of already persisted immutable assets.
/// This cache is deliberately not shared with save, scene/player hydration,
/// legacy repository calls, another folder, or a subsequent load. Only a
/// successful canonical-path and content-hash read can populate an entry.
const MAX_TRACKED_STORAGE_ASSETS: usize = 4096;
const MAX_STORAGE_COUNT_NODES: usize = 1_000_000;
const MAX_CACHED_STORAGE_URL_BYTES: usize = 32 * 1024 * 1024;

struct RepeatedAsset {
    remaining: usize,
    hydrated: Option<String>,
}

struct StorageHydrationCache {
    repeated: HashMap<String, RepeatedAsset>,
    cached_bytes: usize,
    byte_budget: usize,
}

impl StorageHydrationCache {
    fn new(node: &Value, tracked_limit: usize, node_limit: usize, byte_budget: usize) -> Self {
        fn count(
            node: &Value,
            counts: &mut HashMap<String, usize>,
            limit: usize,
            nodes_left: &mut usize,
        ) -> bool {
            if *nodes_left == 0 {
                return false;
            }
            *nodes_left -= 1;
            if let Some(object) = node.as_object() {
                let managed_url = object
                    .get("type")
                    .and_then(Value::as_str)
                    .filter(|kind| *kind == "img")
                    .and_then(|_| object.get("url"))
                    .and_then(Value::as_str)
                    .filter(|url| parse_asset_reference(url).is_ok());
                if let Some(url) = managed_url {
                    if let Some(count) = counts.get_mut(url) {
                        *count = count.saturating_add(1);
                    } else if counts.len() < limit {
                        counts.insert(url.to_owned(), 1);
                    }
                }
                object
                    .values()
                    .all(|value| count(value, counts, limit, nodes_left))
            } else if let Some(array) = node.as_array() {
                array
                    .iter()
                    .all(|value| count(value, counts, limit, nodes_left))
            } else {
                true
            }
        }

        let mut counts = HashMap::new();
        let mut nodes_left = node_limit;
        if !count(node, &mut counts, tracked_limit, &mut nodes_left) {
            // A partially traversed document has unknown final occurrence
            // positions. Prefer ordinary hydration to retaining partial data.
            counts.clear();
        }
        let repeated = counts
            .into_iter()
            .filter(|(_, count)| *count > 1)
            .map(|(url, remaining)| {
                (
                    url,
                    RepeatedAsset {
                        remaining,
                        hydrated: None,
                    },
                )
            })
            .collect();
        Self {
            repeated,
            cached_bytes: 0,
            byte_budget,
        }
    }

    fn hydrate(
        &mut self,
        url: &str,
        read_verified: impl FnOnce() -> Result<String, String>,
    ) -> Result<String, String> {
        let Some(entry) = self.repeated.get_mut(url) else {
            return read_verified();
        };
        if entry.remaining == 0 {
            return read_verified();
        }
        entry.remaining -= 1;
        if entry.remaining == 0 {
            // Transfer the last copy rather than retaining or cloning it.
            if let Some(hydrated) = entry.hydrated.take() {
                self.cached_bytes -= hydrated.capacity();
                return Ok(hydrated);
            }
            return read_verified();
        }
        if let Some(hydrated) = entry.hydrated.as_ref() {
            return Ok(hydrated.clone());
        }
        let hydrated = read_verified()?;
        let available = self.byte_budget.saturating_sub(self.cached_bytes);
        if hydrated.len() <= available {
            // Store only a duplicate known to have a later reference; never
            // keep an extra allocation for a unique asset or exceed the budget.
            let cached = hydrated.clone();
            if cached.capacity() <= available {
                self.cached_bytes += cached.capacity();
                entry.hydrated = Some(cached);
            }
        }
        Ok(hydrated)
    }
}

pub(super) fn hydrate_storage_images(node: &mut Value, folder: &Path) -> Result<(), String> {
    let mut cache = Some(StorageHydrationCache::new(
        node,
        MAX_TRACKED_STORAGE_ASSETS,
        MAX_STORAGE_COUNT_NODES,
        MAX_CACHED_STORAGE_URL_BYTES,
    ));
    transform_images_inner(node, folder, false, &mut cache)
}

pub(super) fn transform_images(
    node: &mut Value,
    folder: &Path,
    saving: bool,
) -> Result<(), String> {
    transform_images_inner(node, folder, saving, &mut None)
}

fn transform_images_inner(
    node: &mut Value,
    folder: &Path,
    saving: bool,
    cache: &mut Option<StorageHydrationCache>,
) -> Result<(), String> {
    if let Some(object) = node.as_object_mut() {
        if object.get("type").and_then(Value::as_str) == Some("img") {
            let url = object
                .get("url")
                .and_then(Value::as_str)
                .ok_or("Image has no URL.")?
                .to_owned();
            if saving && url.starts_with("data:") {
                let (bytes, extension) = decode_image_data_url(&url)?;
                if bytes.is_empty() || bytes.len() > 10 * 1024 * 1024 {
                    return Err("Images must be between 1 byte and 10 MB.".into());
                }
                let filename = format!("{:x}.{extension}", Sha256::digest(&bytes));
                let asset = prepare_asset_directory(folder)?.join(&filename);
                if !asset.exists() {
                    atomic_write(&asset, &bytes)?;
                }
                // Also verify an existing asset before committing a reference to it.
                let (file, _) = asset_file(&format!("assets/{filename}"), folder)?;
                if fs::read(file).map_err(|e| e.to_string())? != bytes {
                    return Err("Campaign image hash mismatch.".into());
                }
                object.insert("url".into(), Value::String(format!("assets/{filename}")));
            } else if saving {
                read_verified_image(&url, folder)?;
            } else {
                let hydrated = match cache {
                    Some(cache) => cache.hydrate(&url, || read_image_data_url(&url, folder))?,
                    None => read_image_data_url(&url, folder)?,
                };
                object.insert("url".into(), Value::String(hydrated));
            }
        }
        for value in object.values_mut() {
            transform_images_inner(value, folder, saving, cache)?;
        }
    } else if let Some(array) = node.as_array_mut() {
        for value in array {
            transform_images_inner(value, folder, saving, cache)?;
        }
    }
    Ok(())
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path.parent().ok_or("Choose a campaign package folder.")?;
    let mut temporary = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    temporary.write_all(bytes).map_err(|e| e.to_string())?;
    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
    temporary.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod storage_cache_tests {
    use super::*;
    use serde_json::json;
    use std::cell::Cell;

    fn reference(marker: char) -> String {
        format!("assets/{}.png", marker.to_string().repeat(64))
    }

    fn node(url: &str) -> Value {
        json!({"type":"img","url":url,"children":[{"text":""}]})
    }

    #[test]
    fn cache_reuses_only_verified_duplicates_and_releases_last_value() {
        let duplicate = reference('a');
        let unique = reference('b');
        let input = json!([
            node(&duplicate),
            node(&unique),
            node(&duplicate),
            node(&duplicate)
        ]);
        let mut cache = StorageHydrationCache::new(&input, 8, 1000, 32);
        assert_eq!(cache.repeated.len(), 1);
        let duplicate_reads = Cell::new(0);
        let read_duplicate = || {
            duplicate_reads.set(duplicate_reads.get() + 1);
            Ok("exact-data-url".to_owned())
        };
        assert_eq!(
            cache.hydrate(&duplicate, read_duplicate).unwrap(),
            "exact-data-url"
        );
        assert!(cache.cached_bytes > 0 && cache.cached_bytes <= 32);
        let retained = cache.cached_bytes;
        let unique_reads = Cell::new(0);
        assert_eq!(
            cache
                .hydrate(&unique, || {
                    unique_reads.set(unique_reads.get() + 1);
                    Ok("other".to_owned())
                })
                .unwrap(),
            "other"
        );
        assert_eq!(unique_reads.get(), 1);
        assert_eq!(cache.cached_bytes, retained);
        assert_eq!(
            cache.hydrate(&duplicate, read_duplicate).unwrap(),
            "exact-data-url"
        );
        assert_eq!(
            cache.hydrate(&duplicate, read_duplicate).unwrap(),
            "exact-data-url"
        );
        assert_eq!(cache.cached_bytes, 0);
        assert_eq!(duplicate_reads.get(), 1);

        // A new traversal must perform its own verification, not reuse bytes
        // from a preceding load or another campaign with the same reference.
        let mut fresh = StorageHydrationCache::new(&input, 8, 1000, 32);
        assert_eq!(
            fresh
                .hydrate(&duplicate, || Err("corrupt".to_owned()))
                .unwrap_err(),
            "corrupt"
        );
        assert_eq!(fresh.cached_bytes, 0);
    }

    #[test]
    fn tracking_and_byte_budget_fallbacks_read_without_unbounded_retention() {
        let first = reference('a');
        let second = reference('b');
        let oversized = reference('c');
        // First and second overlap; first's final use makes room for second.
        let input = json!([
            node(&first),
            node(&second),
            node(&first),
            node(&second),
            node(&second),
            node(&oversized),
            node(&oversized)
        ]);
        let mut cache = StorageHydrationCache::new(&input, 8, 1000, 8);
        let read_count = Cell::new(0);
        let load_small = || {
            read_count.set(read_count.get() + 1);
            Ok("12345678".to_owned())
        };
        for reference in [&first, &second, &first, &second, &second] {
            assert_eq!(cache.hydrate(reference, load_small).unwrap(), "12345678");
            assert!(cache.cached_bytes <= 8);
        }
        // Two loads for second (while busy, then after first released); one
        // for first. Cached value is released at the owner's final use.
        assert_eq!(read_count.get(), 3);
        assert_eq!(cache.cached_bytes, 0);
        let oversized_reads = Cell::new(0);
        for _ in 0..2 {
            assert_eq!(
                cache
                    .hydrate(&oversized, || {
                        oversized_reads.set(oversized_reads.get() + 1);
                        Ok("too-large".to_owned())
                    })
                    .unwrap(),
                "too-large"
            );
            assert_eq!(cache.cached_bytes, 0);
        }
        assert_eq!(oversized_reads.get(), 2);

        // Tracking is independently bounded. Repeated references beyond
        // the candidate limit still take the ordinary verified-read path.
        let mut limited = StorageHydrationCache::new(&input, 1, 1000, 32);
        assert_eq!(limited.repeated.len(), 1);
        assert!(limited.repeated.contains_key(&first));
        assert!(!limited.repeated.contains_key(&second));
        let reads = Cell::new(0);
        for _ in 0..3 {
            limited
                .hydrate(&second, || {
                    reads.set(reads.get() + 1);
                    Ok("verified".to_owned())
                })
                .unwrap();
        }
        assert_eq!(reads.get(), 3);
        assert_eq!(limited.cached_bytes, 0);

        // A document beyond the auxiliary scan budget is not partially
        // cached; its original verified traversal is preserved.
        let mut scan_limited = StorageHydrationCache::new(&input, 8, 1, 32);
        assert!(scan_limited.repeated.is_empty());
        let reads = Cell::new(0);
        for _ in 0..2 {
            scan_limited
                .hydrate(&first, || {
                    reads.set(reads.get() + 1);
                    Ok("verified".to_owned())
                })
                .unwrap();
        }
        assert_eq!(reads.get(), 2);
        assert_eq!(scan_limited.cached_bytes, 0);
    }
}
