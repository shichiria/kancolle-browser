use base64::Engine;
use log::info;
use std::path::PathBuf;
use tauri::Manager;

/// Reset all browsing data (cookies, session, cache, etc.).
/// If the game webview is open, uses the WebView API first, then deletes files.
#[tauri::command]
pub(crate) fn reset_browser_data(app: tauri::AppHandle) -> Result<String, String> {
    // Windows: require game window to be closed (EBWebView directory is locked)
    #[cfg(not(target_os = "macos"))]
    if app.get_window("game").is_some() {
        return Err("ゲーム画面を閉じてから実行してください".to_string());
    }

    let mut deleted = false;

    // macOS: if game webview is open, clear via API and close the window
    #[cfg(target_os = "macos")]
    {
        if let Some(game_wv) = app.get_webview("game-content") {
            if let Err(e) = game_wv.clear_all_browsing_data() {
                log::warn!("Failed to clear browsing data via API: {}", e);
            } else {
                info!("Cleared browsing data via WebView API");
                deleted = true;
            }
        }
        if let Some(win) = app.get_window("game") {
            let _ = win.close();
        }
    }

    // Windows: delete WebView2 user data
    #[cfg(not(target_os = "macos"))]
    {
        let webview_dir = app
            .path()
            .app_local_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("local")
            .join("game-webview")
            .join("EBWebView");

        if webview_dir.exists() {
            if let Err(e) = std::fs::remove_dir_all(&webview_dir) {
                log::warn!("Failed to delete WebView2 data: {}", e);
            } else {
                info!("Deleted WebView2 data: {}", webview_dir.display());
                deleted = true;
            }
        }
    }

    // macOS: delete WKWebView caches and WKWebsiteDataStore data
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = dirs::home_dir() {
            let app_names = ["kancolle-browser", "com.eo.kancolle-browser"];

            // ~/Library/Caches/<app-name>/ (HTTP cache, WebKit cache)
            let caches_dir = home.join("Library/Caches");
            for app_name in &app_names {
                let app_cache = caches_dir.join(app_name);
                if app_cache.exists() {
                    if let Err(e) = std::fs::remove_dir_all(&app_cache) {
                        log::warn!("Failed to delete cache for {}: {}", app_name, e);
                    } else {
                        info!("Deleted WKWebView cache: {}", app_name);
                        deleted = true;
                    }
                }
            }

            // ~/Library/WebKit/<app-name>/ (WKWebsiteDataStore: cookies, local storage, etc.)
            let webkit_dir = home.join("Library/WebKit");
            for app_name in &app_names {
                let app_data = webkit_dir.join(app_name);
                if app_data.exists() {
                    if let Err(e) = std::fs::remove_dir_all(&app_data) {
                        log::warn!("Failed to delete WebKit data for {}: {}", app_name, e);
                    } else {
                        info!("Deleted WKWebsiteDataStore: {}", app_name);
                        deleted = true;
                    }
                }
            }

            // ~/Library/HTTPStorages/<app-name>/ (cookies and HTTP storage)
            let http_storages_dir = home.join("Library/HTTPStorages");
            for app_name in &app_names {
                let app_storage = http_storages_dir.join(app_name);
                if app_storage.exists() {
                    if let Err(e) = std::fs::remove_dir_all(&app_storage) {
                        log::warn!("Failed to delete HTTPStorages for {}: {}", app_name, e);
                    } else {
                        info!("Deleted HTTPStorages: {}", app_name);
                        deleted = true;
                    }
                }
            }
        }
    }

    // Delete saved cookies
    let cookie_path = crate::cookie::cookie_file_path(&app);
    if cookie_path.exists() {
        if let Err(e) = std::fs::remove_file(&cookie_path) {
            log::warn!("Failed to delete cookies: {}", e);
        } else {
            info!("Deleted saved cookies");
            deleted = true;
        }
    }

    if deleted {
        Ok(
            "ブラウザデータをリセットしました（次回ゲーム起動時に再ログインが必要です）"
                .to_string(),
        )
    } else {
        Ok("リセット対象のデータはありません".to_string())
    }
}

/// Get a cached game resource (image or JSON) from the local cache.
/// For images, returns a data URI (data:image/png;base64,...).
/// For JSON/text files, returns the raw content string.
/// Returns empty string if the file is not cached.
#[tauri::command]
pub(crate) async fn get_cached_resource(
    app: tauri::AppHandle,
    path: String,
) -> Result<String, String> {
    let cache_dir = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("local")
        .join("cache");

    let file_path = cache_dir.join(&path);

    // Security: ensure the resolved path stays within cache_dir
    let canonical_cache = cache_dir
        .canonicalize()
        .unwrap_or_else(|_| cache_dir.clone());
    if let Ok(canonical_file) = file_path.canonicalize() {
        if !canonical_file.starts_with(&canonical_cache) {
            return Err("Invalid path".to_string());
        }
    }

    if !file_path.exists() {
        return Ok(String::new());
    }

    let ext = file_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();

    match ext.as_str() {
        "json" | "js" | "css" | "txt" | "html" => tokio::fs::read_to_string(&file_path)
            .await
            .map_err(|e| format!("Failed to read {}: {}", path, e)),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "svg" => {
            let mime = match ext.as_str() {
                "png" => "image/png",
                "jpg" | "jpeg" => "image/jpeg",
                "gif" => "image/gif",
                "webp" => "image/webp",
                "svg" => "image/svg+xml",
                _ => "application/octet-stream",
            };
            let data = tokio::fs::read(&file_path)
                .await
                .map_err(|e| format!("Failed to read {}: {}", path, e))?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
            Ok(format!("data:{};base64,{}", mime, b64))
        }
        _ => {
            // Binary fallback: return base64 with generic MIME
            let data = tokio::fs::read(&file_path)
                .await
                .map_err(|e| format!("Failed to read {}: {}", path, e))?;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&data);
            Ok(format!("data:application/octet-stream;base64,{}", b64))
        }
    }
}

/// Clear the proxy resource cache directory (game images, JSON, etc.).
#[tauri::command]
pub(crate) async fn clear_resource_cache(app: tauri::AppHandle) -> Result<String, String> {
    let cache_dir = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("local")
        .join("cache");

    if !cache_dir.exists() {
        return Ok("保存リソースはありません".to_string());
    }

    fn count_files(dir: &std::path::Path) -> u64 {
        let mut count = 0u64;
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    count += count_files(&path);
                } else {
                    count += 1;
                }
            }
        }
        count
    }
    let count = count_files(&cache_dir);

    std::fs::remove_dir_all(&cache_dir).map_err(|e| format!("削除失敗: {}", e))?;
    std::fs::create_dir_all(&cache_dir).map_err(|e| format!("ディレクトリ再作成失敗: {}", e))?;

    info!("Resource cache cleared: {} files deleted", count);
    Ok(format!("保存リソースを削除しました（{}ファイル）", count))
}

/// Clear the browser cache (HTTP cache, code cache, GPU cache, etc.).
/// If the game webview is open, uses the WebView API (clear_all_browsing_data).
/// If the game webview is closed, falls back to file-system deletion.
#[tauri::command]
pub(crate) async fn clear_browser_cache(app: tauri::AppHandle) -> Result<String, String> {
    // If game webview is open, use the WebView API to clear browsing data
    if let Some(game_wv) = app.get_webview("game-content") {
        game_wv
            .clear_all_browsing_data()
            .map_err(|e| e.to_string())?;
        info!("Browser cache cleared via WebView API");
        return Ok("ブラウザキャッシュを削除しました".to_string());
    }

    // Game webview is closed — fall back to file-system deletion
    let mut deleted = 0u64;

    #[cfg(not(target_os = "macos"))]
    {
        let webview_dir = app
            .path()
            .app_local_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("local")
            .join("game-webview")
            .join("EBWebView");

        if webview_dir.exists() {
            let cache_dirs = [
                "Default/Cache",
                "Default/Code Cache",
                "Default/GPUCache",
                "Default/DawnGraphiteCache",
                "Default/DawnWebGPUCache",
                "ShaderCache",
                "GrShaderCache",
                "GraphiteDawnCache",
            ];

            for dir_name in &cache_dirs {
                let dir_path = webview_dir.join(dir_name);
                if dir_path.exists() && std::fs::remove_dir_all(&dir_path).is_ok() {
                    deleted += 1;
                    info!("Deleted browser cache: {}", dir_name);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        // WKWebView stores NetworkCache under ~/Library/Caches/<app-name>/WebKit/
        if let Some(home) = dirs::home_dir() {
            let caches_dir = home.join("Library/Caches");
            let app_names = ["kancolle-browser", "com.eo.kancolle-browser"];

            for app_name in &app_names {
                let webkit_dir = caches_dir.join(app_name).join("WebKit");
                if webkit_dir.exists() {
                    match std::fs::remove_dir_all(&webkit_dir) {
                        Ok(_) => {
                            deleted += 1;
                            info!("Deleted WKWebView cache: {}/WebKit", app_name);
                        }
                        Err(e) => {
                            log::warn!("Failed to delete WebKit cache for {}: {}", app_name, e);
                        }
                    }
                }
            }
        }
    }

    if deleted == 0 {
        return Ok("ブラウザキャッシュはありません".to_string());
    }

    info!(
        "Browser cache cleared: {} directories/caches deleted",
        deleted
    );
    Ok(format!(
        "ブラウザキャッシュを削除しました（{}箇所）",
        deleted
    ))
}

/// Read a cached text resource. Files cached before the brotli fix are
/// still compressed on disk.
fn decode_cached_text(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.starts_with(b"{") || bytes.starts_with(b"[") {
        return String::from_utf8(bytes).map_err(|e| format!("Invalid UTF-8: {e}"));
    }
    let mut decoder = brotli::Decompressor::new(bytes.as_slice(), 4096);
    let mut decompressed = Vec::new();
    std::io::Read::read_to_end(&mut decoder, &mut decompressed)
        .map_err(|e| format!("Failed to decompress: {e}"))?;
    String::from_utf8(decompressed).map_err(|e| format!("Invalid decompressed UTF-8: {e}"))
}

/// Layout of a sortie map (`map_display` is e.g. "1-5") with its sprite sheet.
///
/// `ready` is false until the game has cached all three files of the map, so
/// the caller can ask again: the game requests them only after the sortie
/// starts, later than the first minimap update.
#[tauri::command]
pub(crate) async fn get_map_layout(
    app: tauri::AppHandle,
    map_display: String,
) -> Result<crate::map_layout::MapLayout, String> {
    use crate::map_layout::{build_layout, png_size, resource_key, spots_only, MapLayout};

    let (area, map) =
        resource_key(&map_display).ok_or_else(|| format!("Invalid map: {map_display}"))?;
    let dir = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("local")
        .join("cache")
        .join("kcs2/resources/map")
        .join(&area);

    let read = |name: String| {
        let path = dir.join(name);
        async move { tokio::fs::read(path).await.ok() }
    };
    // A file that is absent, unreadable or still being written by the proxy
    // is treated as not cached yet.
    let Some(Ok(info)) = read(format!("{map}_info.json"))
        .await
        .map(decode_cached_text)
    else {
        return Ok(MapLayout::default());
    };
    let not_ready = || {
        Ok(spots_only(&info).unwrap_or_else(|e| {
            log::warn!("get_map_layout: {map_display}: {e}");
            MapLayout::default()
        }))
    };
    let (Some(Ok(atlas)), Some(sheet)) = (
        read(format!("{map}_image.json"))
            .await
            .map(decode_cached_text),
        read(format!("{map}_image.png")).await,
    ) else {
        return not_ready();
    };
    let Some((sheet_w, sheet_h)) = png_size(&sheet) else {
        return not_ready();
    };
    let layout = match build_layout(&area, &map, &info, &atlas) {
        Ok(layout) => layout,
        Err(e) => {
            log::warn!("get_map_layout: {map_display}: {e}");
            return not_ready();
        }
    };
    if !layout.missing.is_empty() {
        log::warn!(
            "get_map_layout: {} lacks frames {:?}",
            map_display,
            layout.missing
        );
    }

    let sheet = tokio::task::spawn_blocking(move || {
        format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(sheet)
        )
    })
    .await
    .map_err(|e| format!("Spawn blocking failed: {e}"))?;

    Ok(MapLayout {
        sheet,
        sheet_w,
        sheet_h,
        ..layout
    })
}
