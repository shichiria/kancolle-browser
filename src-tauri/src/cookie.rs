use log::info;
use std::path::PathBuf;

/// Registrable DMM domains whose cookies are persisted for auto-login.
const DMM_DOMAIN_SUFFIXES: [&str; 2] = ["dmm.com", "dmm.co.jp"];

/// True if `domain` (with or without a leading dot) is a DMM domain or subdomain.
fn is_dmm_domain(domain: &str) -> bool {
    let d = domain.trim_start_matches('.');
    DMM_DOMAIN_SUFFIXES
        .iter()
        .any(|suffix| d == *suffix || d.ends_with(&format!(".{}", suffix)))
}

/// Collect all DMM-related cookies from the game webview.
///
/// Uses `cookies()` (full enumeration) with our own domain-suffix filter instead
/// of `cookies_for_url()`: wry 0.54's WKWebView backend filters `cookies_for_url`
/// by exact domain equality, which silently drops `.dmm.com`-scoped session
/// cookies on macOS — precisely the ones DMM login needs.
pub(crate) fn collect_dmm_cookies(game_wv: &tauri::Webview) -> Vec<serde_json::Value> {
    #[cfg(target_os = "windows")]
    {
        // On failure nothing is returned, so callers keep the previous file:
        // a listing without scope data would erase what the restore needs.
        let Some(cdp_cookies) = crate::game_window::browser_cookies(game_wv) else {
            log::warn!("CDP cookie listing failed; keeping the previously saved cookies");
            return Vec::new();
        };
        entries_from_cdp(&cdp_cookies)
    }

    #[cfg(not(target_os = "windows"))]
    {
        let cookies = match game_wv.cookies() {
            Ok(c) => c,
            Err(e) => {
                log::warn!("Failed to enumerate cookies: {}", e);
                return Vec::new();
            }
        };

        let mut all_cookies: Vec<serde_json::Value> = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for cookie in cookies {
            let domain = cookie.domain().unwrap_or("");
            if !is_dmm_domain(domain) {
                continue;
            }
            let key = format!("{}={}", cookie.name(), domain);
            if seen.insert(key) {
                all_cookies.push(serde_json::json!({
                    "name": cookie.name(),
                    "value": cookie.value(),
                    "domain": cookie.domain(),
                    "path": cookie.path(),
                    "http_only": cookie.http_only().unwrap_or(false),
                    "secure": cookie.secure().unwrap_or(false),
                }));
            }
        }
        all_cookies
    }
}

/// Saved entries for the DMM cookies in a CDP `Network.getAllCookies` result.
///
/// Unlike `Webview::cookies`, CDP reports whether a cookie is a session cookie
/// and whether it is bound to one host (no leading dot), which the restore on
/// Windows needs to put a cookie back exactly as DMM set it.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn entries_from_cdp(cdp_cookies: &[serde_json::Value]) -> Vec<serde_json::Value> {
    cdp_cookies
        .iter()
        .filter_map(|cookie| {
            let name = cookie.get("name")?.as_str()?;
            let value = cookie.get("value")?.as_str()?;
            let domain = cookie.get("domain")?.as_str()?;
            if !is_dmm_domain(domain) {
                return None;
            }
            let flag = |key: &str| cookie.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
            Some(serde_json::json!({
                "name": name,
                "value": value,
                "domain": domain,
                "path": cookie.get("path").and_then(|v| v.as_str()).unwrap_or("/"),
                "http_only": flag("httpOnly"),
                "secure": flag("secure"),
                "session": flag("session"),
                "host_only": !domain.starts_with('.'),
                "same_site": cookie.get("sameSite").and_then(|v| v.as_str()),
            }))
        })
        .collect()
}

/// `Network.setCookie` parameters that put the saved session cookies back.
///
/// WebView2 keeps cookies that have an expiry in its profile and deletes the
/// ones without at the next start; DMM's login state (`INT_SESID`,
/// `login_session_id`, ...) is of the second kind. Only those are restored,
/// again without an expiry and with the saved value: cookies the profile still
/// holds are never rewritten, so nothing outlives the lifetime DMM gave it.
/// Entries without the `session` and `host_only` flags (saved by an older
/// version, or through `Webview::cookies`) are skipped rather than guessed.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn session_cookie_cdp_params(
    raw_cookies: &[serde_json::Value],
) -> Vec<serde_json::Value> {
    let text = |entry: &serde_json::Value, key: &str| {
        entry
            .get(key)
            .and_then(|value| value.as_str())
            .map(str::to_string)
    };
    let flag = |entry: &serde_json::Value, key: &str| entry.get(key).and_then(|v| v.as_bool());

    let mut params = Vec::new();
    for entry in raw_cookies {
        let (Some(true), Some(host_only)) = (flag(entry, "session"), flag(entry, "host_only"))
        else {
            continue;
        };
        let (Some(name), Some(value), Some(domain)) = (
            text(entry, "name").filter(|name| !name.is_empty()),
            text(entry, "value"),
            text(entry, "domain").filter(|domain| is_dmm_domain(domain)),
        ) else {
            continue;
        };
        let host = domain.trim_start_matches('.');
        let path = text(entry, "path")
            .filter(|path| path.starts_with('/'))
            .unwrap_or_else(|| "/".to_string());
        let secure = flag(entry, "secure").unwrap_or(false);
        let mut cookie = serde_json::json!({
            "name": name,
            "value": value,
            "path": path,
            "secure": secure,
            "httpOnly": flag(entry, "http_only").unwrap_or(false),
        });
        // CDP makes a cookie host-only when it gets a `url` and no `domain`.
        if host_only {
            cookie["url"] = format!("https://{host}{path}").into();
        } else {
            cookie["domain"] = format!(".{host}").into();
        }
        // An absent SameSite stays absent. None is only valid when secure.
        match text(entry, "same_site").as_deref() {
            Some(kind @ ("Strict" | "Lax")) => cookie["sameSite"] = kind.into(),
            Some("None") if secure => cookie["sameSite"] = "None".into(),
            _ => {}
        }
        params.push(cookie);
    }
    params
}

/// Read the persistence file and build the session-cookie restore parameters.
#[cfg(target_os = "windows")]
pub(crate) async fn saved_session_cookie_params(app: &tauri::AppHandle) -> Vec<serde_json::Value> {
    let path = cookie_file_path(app);
    let Ok(content) = tokio::fs::read_to_string(&path).await else {
        return Vec::new(); // no saved cookies yet
    };
    match serde_json::from_str::<Vec<serde_json::Value>>(&content) {
        Ok(raw_cookies) => session_cookie_cdp_params(&raw_cookies),
        Err(error) => {
            log::warn!("Cookie file parse failed: {error}");
            Vec::new()
        }
    }
}

/// Write collected cookies to the persistence file. Returns the cookie count.
pub(crate) fn write_cookie_file(
    app: &tauri::AppHandle,
    cookies: &[serde_json::Value],
) -> Result<usize, String> {
    let path = cookie_file_path(app);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(cookies).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    info!("Saved {} DMM cookies to {}", cookies.len(), path.display());
    Ok(cookies.len())
}

/// Build `cookie::Cookie` values from the saved JSON entries, re-written with a
/// +365d expiry so DMM's session cookies survive across app restarts.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn build_restore_cookies(
    raw_cookies: &[serde_json::Value],
) -> Vec<tauri::webview::cookie::Cookie<'static>> {
    use tauri::webview::cookie::time::{Duration as CookieDuration, OffsetDateTime};
    use tauri::webview::cookie::Cookie;

    let expires = OffsetDateTime::now_utc() + CookieDuration::days(365);
    let mut cookies = Vec::new();
    for c in raw_cookies {
        let (Some(name), Some(value)) = (
            c.get("name").and_then(|v| v.as_str()),
            c.get("value").and_then(|v| v.as_str()),
        ) else {
            continue;
        };
        // A domain is required: wry's WKWebView backend panics when building an
        // NSHTTPCookie without one (cookieWithProperties returns nil).
        let Some(domain) = c
            .get("domain")
            .and_then(|v| v.as_str())
            .filter(|d| !d.is_empty())
        else {
            log::warn!("Skipping saved cookie {} without domain", name);
            continue;
        };
        let builder = Cookie::build((name.to_string(), value.to_string()))
            .domain(domain.to_string())
            .path(
                c.get("path")
                    .and_then(|v| v.as_str())
                    .unwrap_or("/")
                    .to_string(),
            )
            .secure(c.get("secure").and_then(|v| v.as_bool()).unwrap_or(true))
            .http_only(
                c.get("http_only")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false),
            )
            .expires(expires);
        cookies.push(builder.build());
    }
    cookies
}

/// Restore saved DMM cookies directly into the WKWebView cookie store (macOS).
///
/// `document.cookie` injection cannot restore these cookies: the injection page
/// (`about:blank`) has an opaque origin, cross-domain cookies cannot be set from
/// JS, and httpOnly cookies are invisible to `document.cookie` entirely.
/// `set_cookie` (WKHTTPCookieStore) has none of those restrictions.
#[cfg(target_os = "macos")]
pub(crate) async fn restore_cookies_native(
    app: &tauri::AppHandle,
    game_wv: &tauri::Webview,
) -> usize {
    let path = cookie_file_path(app);
    let raw_cookies = match tokio::fs::read_to_string(&path).await {
        Ok(content) => match serde_json::from_str::<Vec<serde_json::Value>>(&content) {
            Ok(v) => v,
            Err(e) => {
                log::warn!("Cookie file parse failed: {}", e);
                return 0;
            }
        },
        Err(_) => return 0, // no saved cookies yet
    };

    let mut count = 0;
    for cookie in build_restore_cookies(&raw_cookies) {
        let name = cookie.name().to_string();
        match game_wv.set_cookie(cookie) {
            Ok(()) => count += 1,
            Err(e) => log::warn!("set_cookie failed for {}: {}", name, e),
        }
    }
    info!("Natively restored {} DMM cookies (macOS)", count);
    count
}

/// Cookie persistence file path
pub(crate) fn cookie_file_path(app: &tauri::AppHandle) -> PathBuf {
    use tauri::Manager;
    app.path()
        .app_local_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("local")
        .join("dmm_cookies.json")
}

/// Save cookies from the game window to a file.
/// DMM uses session cookies which are deleted when the webview process dies;
/// we extract and save them to JSON so they can be restored on next launch.
#[tauri::command]
pub(crate) async fn save_game_cookies(app: tauri::AppHandle) -> Result<usize, String> {
    use tauri::Manager;

    let game_wv = app
        .get_webview("game-content")
        .ok_or("Game webview not found")?;

    let all_cookies = collect_dmm_cookies(&game_wv);
    if all_cookies.is_empty() {
        return Ok(0);
    }
    write_cookie_file(&app, &all_cookies)
}

/// Clear saved cookies
#[tauri::command]
pub(crate) fn clear_cookies(app: tauri::AppHandle) -> Result<(), String> {
    let path = cookie_file_path(&app);
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    info!("Cleared saved cookies");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn saved(name: &str, domain: &str, session: bool) -> serde_json::Value {
        json!({
            "name": name, "value": "v", "domain": domain, "path": "/",
            "http_only": false, "secure": true, "session": session,
            "host_only": !domain.starts_with('.'), "same_site": null,
        })
    }

    #[test]
    fn only_session_cookies_are_restored() {
        let params = session_cookie_cdp_params(&[
            saved("INT_SESID", ".dmm.com", true),
            saved("secid", ".dmm.com", false),
        ]);
        assert_eq!(params.len(), 1);
        assert_eq!(params[0]["name"], "INT_SESID");
    }

    #[test]
    fn restored_cookies_stay_session_cookies() {
        let params = session_cookie_cdp_params(&[saved("INT_SESID", ".dmm.com", true)]);
        assert!(params[0].get("expires").is_none());
        assert_eq!(params[0]["value"], "v");
    }

    #[test]
    fn cookies_saved_without_scope_data_are_skipped() {
        let legacy = json!({
            "name": "INT_SESID", "value": "v", "domain": "dmm.com", "path": "/",
            "http_only": false, "secure": true,
        });
        let mut no_scope = saved("INT_SESID", ".dmm.com", true);
        no_scope.as_object_mut().unwrap().remove("host_only");
        assert!(session_cookie_cdp_params(&[legacy, no_scope]).is_empty());
    }

    #[test]
    fn domain_cookies_keep_their_scope_and_host_cookies_use_a_url() {
        let mut host = saved("state", "accounts.dmm.com", true);
        host["path"] = json!("/service");
        host["http_only"] = json!(true);
        let params =
            session_cookie_cdp_params(&[saved("login_session_id", ".dmm.com", true), host]);
        assert_eq!(params[0]["domain"], ".dmm.com");
        assert!(params[0].get("url").is_none());
        assert!(params[1].get("domain").is_none());
        assert_eq!(params[1]["url"], "https://accounts.dmm.com/service");
        assert_eq!(params[1]["path"], "/service");
        assert_eq!(params[1]["httpOnly"], true);
    }

    #[test]
    fn same_site_is_kept_and_none_needs_a_secure_cookie() {
        let with = |name: &str, kind: serde_json::Value, secure: bool| {
            let mut entry = saved(name, ".dmm.com", true);
            entry["same_site"] = kind;
            entry["secure"] = json!(secure);
            entry
        };
        let params = session_cookie_cdp_params(&[
            with("a", json!("None"), false),
            with("b", json!("None"), true),
            with("c", json!("Strict"), true),
            with("d", json!("Lax"), true),
            with("e", json!(null), true),
            with("f", json!("Bogus"), true),
        ]);
        assert!(params[0].get("sameSite").is_none());
        assert_eq!(params[1]["sameSite"], "None");
        assert_eq!(params[2]["sameSite"], "Strict");
        assert_eq!(params[3]["sameSite"], "Lax");
        assert!(params[4].get("sameSite").is_none());
        assert!(params[5].get("sameSite").is_none());
    }

    #[test]
    fn entries_outside_dmm_or_without_a_name_are_skipped() {
        let params = session_cookie_cdp_params(&[
            saved("x", ".example.com", true),
            saved("y", "notdmm.com", true),
            saved("", ".dmm.com", true),
            json!({ "session": true, "host_only": true }),
            json!("text"),
        ]);
        assert!(params.is_empty());
    }

    #[test]
    fn a_path_that_is_not_absolute_falls_back_to_the_root() {
        let mut entry = saved("x", "play.games.dmm.com", true);
        entry["path"] = json!("@evil.example/");
        let params = session_cookie_cdp_params(&[entry]);
        assert_eq!(params[0]["url"], "https://play.games.dmm.com/");
        assert_eq!(params[0]["path"], "/");
    }

    #[test]
    fn cdp_cookies_become_saved_entries_with_scope_and_lifetime() {
        let entries = entries_from_cdp(&[
            json!({
                "name": "INT_SESID_SECURE", "value": "s", "domain": ".dmm.com", "path": "/",
                "expires": -1, "httpOnly": false, "secure": true, "session": true,
                "sameSite": "None",
            }),
            json!({
                "name": "state", "value": "h", "domain": "accounts.dmm.com", "path": "/",
                "expires": -1, "httpOnly": true, "secure": true, "session": true,
            }),
            json!({
                "name": "secid", "value": "p", "domain": ".dmm.com", "path": "/",
                "expires": 1828000000.5, "httpOnly": true, "secure": true, "session": false,
            }),
            json!({ "name": "other", "value": "x", "domain": ".example.com", "session": true }),
            json!({ "name": "broken" }),
        ]);
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0]["host_only"], false);
        assert_eq!(entries[0]["same_site"], "None");
        assert_eq!(entries[1]["host_only"], true);
        assert_eq!(entries[1]["same_site"], json!(null));
        assert_eq!(entries[1]["http_only"], true);
        assert_eq!(entries[2]["session"], false);
    }

    #[test]
    fn a_saved_cdp_listing_restores_only_its_session_cookies_unchanged() {
        let listing = [
            json!({
                "name": "login_session_id", "value": "abc", "domain": ".dmm.com", "path": "/",
                "httpOnly": false, "secure": true, "session": true, "sameSite": "None",
            }),
            json!({
                "name": "secid", "value": "keep", "domain": ".dmm.com", "path": "/",
                "httpOnly": true, "secure": true, "session": false,
            }),
        ];
        let params = session_cookie_cdp_params(&entries_from_cdp(&listing));
        assert_eq!(
            params,
            vec![json!({
                "name": "login_session_id", "value": "abc", "domain": ".dmm.com", "path": "/",
                "httpOnly": false, "secure": true, "sameSite": "None",
            })]
        );
    }
}
