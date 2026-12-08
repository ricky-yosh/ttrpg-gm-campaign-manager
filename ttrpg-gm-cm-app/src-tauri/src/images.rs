//! Temporary legacy adapter to the shared Rust media service.
#[tauri::command]
pub async fn convert_image_to_webp(encoded: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || campaign_media::convert_image_base64(&encoded))
        .await
        .map_err(|_| "Image conversion could not finish. Try another file.".to_string())?
}
