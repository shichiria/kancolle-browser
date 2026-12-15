use crate::game_window::BrowserIdentity;
use log::info;
use std::path::Path;
use tauri::{AppHandle, Manager, Webview, WebviewBuilder, Window, Wry};
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, Error as WebView2Error};
use windows_core::HSTRING;

pub(crate) const TITLEBAR_HEIGHT: f64 = 0.0;

pub(crate) async fn initialization_script(_app: &AppHandle, base_script: String) -> String {
    base_script
}

pub(crate) fn configure_webview(
    builder: WebviewBuilder<Wry>,
    app: &AppHandle,
    proxy_port: u16,
) -> Result<WebviewBuilder<Wry>, String> {
    let data_dir = app
        .path()
        .app_local_data_dir()
        .map(|dir| dir.join("local").join("game-webview"))
        .map_err(|error| error.to_string())?;
    // `*.dmmapis.com` includes DMM's payment gateway (`gw.dmmapis.com`). Keep it off
    // the interception proxy, consistent with the other DMM-owned hosts; only
    // kancolle-server.com needs MITM for KanColle API capture.
    let browser_args = format!(
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
         --proxy-server=http://127.0.0.1:{proxy_port} \
         --proxy-bypass-list=*.dmm.com;*.dmm-corp.com;*.dmm.co.jp;*.dmmgames.com;*.dmmapis.com"
    );

    Ok(builder
        .data_directory(data_dir)
        .additional_browser_args(&browser_args))
}

/// Put the saved DMM session cookies back before the first DMM request.
///
/// WebView2 deletes cookies without an expiry when it starts, which logs the
/// user out of DMM on every launch. See `cookie::session_cookie_cdp_params`.
pub(crate) async fn prepare_navigation(app: &AppHandle, webview: &Webview<Wry>) {
    const RESTORE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

    let params = crate::cookie::saved_session_cookie_params(app).await;
    if params.is_empty() {
        info!("No saved DMM session cookies to restore");
        return;
    }
    let total = params.len();
    let (sender, receiver) = tokio::sync::oneshot::channel();
    let dispatched = webview.with_webview(move |webview| {
        let restored = params
            .iter()
            .filter(|cookie| set_cookie_by_cdp(&webview, cookie))
            .count();
        let _ = sender.send(restored);
    });
    if let Err(error) = dispatched {
        log::warn!("Cannot restore DMM session cookies: {error}");
        return;
    }
    match tokio::time::timeout(RESTORE_TIMEOUT, receiver).await {
        Ok(Ok(restored)) => info!("Restored {restored}/{total} DMM session cookies"),
        Ok(Err(_)) => log::warn!("DMM session cookie restore ended without a result"),
        Err(_) => log::warn!("DMM session cookie restore timed out"),
    }
}

/// Set one cookie through CDP. `ICoreWebView2CookieManager` is not used: it
/// rejects `SameSite=None` cookies scoped to a dotted domain.
fn set_cookie_by_cdp(
    webview: &tauri::webview::PlatformWebview,
    cookie: &serde_json::Value,
) -> bool {
    let name = cookie["name"].as_str().unwrap_or_default();
    let refused = |response: &str| {
        serde_json::from_str::<serde_json::Value>(response)
            .ok()
            .and_then(|value| value.get("success").and_then(|v| v.as_bool()))
            == Some(false)
    };
    match call_cdp(webview, "Network.setCookie", cookie.to_string()) {
        Ok(response) if !refused(&response) => true,
        Ok(_) => {
            log::warn!("Browser refused restored cookie {name}");
            false
        }
        Err(error) => {
            log::warn!("Failed to restore cookie {name}: {error}");
            false
        }
    }
}

/// Every cookie in the game profile as CDP reports it, or `None` on failure.
///
/// The response holds every cookie value, so it is never logged or returned
/// inside an error.
pub(crate) fn all_cookies_by_cdp(webview: &Webview<Wry>) -> Option<Vec<serde_json::Value>> {
    const LISTING_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3);

    let (sender, receiver) = std::sync::mpsc::channel();
    webview
        .with_webview(move |webview| {
            let _ = sender.send(call_cdp(
                &webview,
                "Network.getAllCookies",
                "{}".to_string(),
            ));
        })
        .ok()?;
    let response = match receiver.recv_timeout(LISTING_TIMEOUT) {
        Ok(Ok(response)) => response,
        Ok(Err(error)) => {
            log::warn!("Network.getAllCookies failed: {error}");
            return None;
        }
        Err(_) => {
            log::warn!("Network.getAllCookies timed out");
            return None;
        }
    };
    let cookies = serde_json::from_str::<serde_json::Value>(&response)
        .ok()
        .and_then(|value| value.get("cookies").and_then(|v| v.as_array()).cloned());
    if cookies.is_none() {
        log::warn!("Network.getAllCookies returned no cookie list");
    }
    cookies
}

/// Run one CDP method on the UI thread and return its JSON response.
///
/// WebView2 reports a protocol error through the failing HRESULT of the
/// completion. The error text is that HRESULT only, never the response body.
fn call_cdp(
    webview: &tauri::webview::PlatformWebview,
    method: &str,
    params: String,
) -> Result<String, String> {
    let core = unsafe { webview.controller().CoreWebView2() }.map_err(|e| e.to_string())?;
    let method = HSTRING::from(method);
    let response = std::rc::Rc::new(std::cell::RefCell::new(String::new()));
    let captured = response.clone();
    CallDevToolsProtocolMethodCompletedHandler::wait_for_async_operation(
        Box::new(move |handler| unsafe {
            core.CallDevToolsProtocolMethod(&method, &HSTRING::from(&params), &handler)
                .map_err(WebView2Error::WindowsError)
        }),
        Box::new(move |result, body| {
            result?;
            *captured.borrow_mut() = body;
            Ok(())
        }),
    )
    .map_err(|error| error.to_string())?;
    Ok(response.take())
}

/// Override both the User-Agent header and User-Agent Client Hints before DMM
/// navigation. `WebviewBuilder::user_agent` does not replace Sec-CH-UA, which
/// can otherwise reveal the WebView2 brand and trigger DMM's login loop.
pub(crate) fn apply_browser_identity(
    webview: &Webview<Wry>,
    browser: &BrowserIdentity,
) -> Result<(), String> {
    let params = browser.cdp_override_params();
    webview
        .with_webview(move |webview| unsafe {
            let core = match webview.controller().CoreWebView2() {
                Ok(core) => core,
                Err(error) => {
                    log::error!("Cannot apply browser identity: {error}");
                    return;
                }
            };
            let core_for_call = core.clone();
            let result = CallDevToolsProtocolMethodCompletedHandler::wait_for_async_operation(
                Box::new(move |handler| {
                    core_for_call
                        .CallDevToolsProtocolMethod(
                            &HSTRING::from("Emulation.setUserAgentOverride"),
                            &HSTRING::from(&params),
                            &handler,
                        )
                        .map_err(WebView2Error::WindowsError)
                }),
                Box::new(|result, response| {
                    result?;
                    if response.contains("\"error\"") {
                        return Err(windows_core::Error::new(
                            windows_core::HRESULT(0x80004005_u32 as i32),
                            response,
                        ));
                    }
                    Ok(())
                }),
            );
            match result {
                Ok(()) => log::info!("WebView2 HTTP client hints overridden as Microsoft Edge"),
                Err(error) => log::error!("Failed to override WebView2 client hints: {error}"),
            }
        })
        .map_err(|error| error.to_string())
}

pub(crate) fn install_diagnostics(webview: &Webview<Wry>) -> Result<(), String> {
    crate::game_window::webview_diagnostics::install(webview)
}

pub(crate) fn install_input_tracking(
    app: &AppHandle,
    game_window: &Window<Wry>,
) -> Result<(), String> {
    let hwnd = game_window.hwnd().map_err(|error| error.to_string())?;
    let data_dir = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| std::path::PathBuf::from("."));

    match crate::mouse_hook::install(hwnd.0 as isize) {
        Ok(receiver) => {
            info!("Mouse hook installed for game window");
            let click_app = app.clone();
            tauri::async_runtime::spawn(async move {
                crate::mouse_hook::consume_clicks(receiver, click_app, data_dir).await;
            });
        }
        Err(error) => log::warn!("Failed to install mouse hook: {error}"),
    }
    crate::ship_selector::start(app.clone());
    crate::equipment_bonus::start(app.clone());
    Ok(())
}

pub(crate) fn set_muted(webview: &Webview<Wry>, muted: bool) -> Result<(), String> {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
    use windows_core::Interface;

    webview
        .with_webview(move |webview| unsafe {
            let controller = webview.controller();
            if let Ok(core) = controller.CoreWebView2() {
                if let Ok(core8) = core.cast::<ICoreWebView2_8>() {
                    let _ = core8.SetIsMuted(muted);
                }
            }
        })
        .map_err(|error| error.to_string())
}

pub(crate) fn save_screenshot(window: &Window<Wry>, path: &Path) -> Result<(), String> {
    capture_game_image(window)?
        .save(path)
        .map_err(|error| format!("PNGの保存に失敗しました: {error}"))
}

pub(crate) fn capture_game_image(window: &Window<Wry>) -> Result<image::DynamicImage, String> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::{
        ClientToScreen, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC,
        GetDIBits, ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows_sys::Win32::Storage::Xps::PrintWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClientRect, GetWindowRect, PW_RENDERFULLCONTENT,
    };

    let hwnd = window.hwnd().map_err(|error| error.to_string())?.0;
    unsafe {
        let mut window_rect: windows_sys::Win32::Foundation::RECT = std::mem::zeroed();
        let mut client_rect: windows_sys::Win32::Foundation::RECT = std::mem::zeroed();
        if GetWindowRect(hwnd, &mut window_rect) == 0 {
            return Err("GetWindowRect failed".to_string());
        }
        if GetClientRect(hwnd, &mut client_rect) == 0 {
            return Err("GetClientRect failed".to_string());
        }
        let outer_width = window_rect.right - window_rect.left;
        let outer_height = window_rect.bottom - window_rect.top;
        let client_width = client_rect.right - client_rect.left;
        let client_height = client_rect.bottom - client_rect.top;
        if outer_width <= 0 || outer_height <= 0 || client_width <= 0 || client_height <= 0 {
            return Err(format!(
                "Invalid game window size: outer={outer_width}x{outer_height}, client={client_width}x{client_height}"
            ));
        }
        let mut client_origin = POINT { x: 0, y: 0 };
        if ClientToScreen(hwnd, &mut client_origin) == 0 {
            return Err("ClientToScreen failed".to_string());
        }

        let window_dc = GetDC(hwnd);
        if window_dc.is_null() {
            return Err("GetDC failed".to_string());
        }
        let memory_dc = CreateCompatibleDC(window_dc);
        if memory_dc.is_null() {
            ReleaseDC(hwnd, window_dc);
            return Err("CreateCompatibleDC failed".to_string());
        }
        let bitmap = CreateCompatibleBitmap(window_dc, outer_width, outer_height);
        if bitmap.is_null() {
            DeleteDC(memory_dc);
            ReleaseDC(hwnd, window_dc);
            return Err("CreateCompatibleBitmap failed".to_string());
        }
        let previous_bitmap = SelectObject(memory_dc, bitmap);

        if PrintWindow(hwnd, memory_dc, PW_RENDERFULLCONTENT) == 0 {
            SelectObject(memory_dc, previous_bitmap);
            DeleteObject(bitmap);
            DeleteDC(memory_dc);
            ReleaseDC(hwnd, window_dc);
            return Err("PrintWindow failed".to_string());
        }

        let mut bitmap_info: BITMAPINFO = std::mem::zeroed();
        bitmap_info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bitmap_info.bmiHeader.biWidth = outer_width;
        bitmap_info.bmiHeader.biHeight = -outer_height;
        bitmap_info.bmiHeader.biPlanes = 1;
        bitmap_info.bmiHeader.biBitCount = 32;
        bitmap_info.bmiHeader.biCompression = BI_RGB;
        let mut pixels = vec![0_u8; (outer_width * outer_height) as usize * 4];
        let copied = GetDIBits(
            memory_dc,
            bitmap,
            0,
            outer_height as u32,
            pixels.as_mut_ptr().cast(),
            &mut bitmap_info,
            DIB_RGB_COLORS,
        );

        SelectObject(memory_dc, previous_bitmap);
        DeleteObject(bitmap);
        DeleteDC(memory_dc);
        ReleaseDC(hwnd, window_dc);

        if copied == 0 {
            return Err("GetDIBits failed".to_string());
        }
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let image = image::RgbaImage::from_raw(outer_width as u32, outer_height as u32, pixels)
            .ok_or_else(|| "Failed to create screenshot image".to_string())?;
        let client_left = (client_origin.x - window_rect.left).max(0) as u32;
        let client_top = (client_origin.y - window_rect.top).max(0) as u32;
        let client_width = client_width as u32;
        let client_height = client_height as u32;
        let expected_game_height = (client_width as f64 * crate::game_window::GAME_HEIGHT
            / crate::game_window::GAME_WIDTH)
            .round() as u32;
        let game_height = expected_game_height.min(client_height);
        let game_top = client_top + client_height - game_height;
        let game = image::DynamicImage::ImageRgba8(image).crop_imm(
            client_left,
            game_top,
            client_width,
            game_height,
        );
        Ok(game)
    }
}
