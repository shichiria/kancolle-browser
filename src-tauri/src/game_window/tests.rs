use super::*;

#[test]
fn window_fits_the_zoomed_control_bar_and_game_exactly() {
    assert_eq!(
        game_window_inner_size(1.0),
        (1200.0, 748.0 + MACOS_TITLEBAR_HEIGHT)
    );
    // Every zoom the control bar offers (game_init.js `kc-zoom`).
    for zoom in [0.5, 0.67, 0.75, 1.0, 1.25, 1.5, 2.0] {
        let (width, height) = game_window_inner_size(zoom);
        let page_height = height - MACOS_TITLEBAR_HEIGHT;
        // In page (CSS) pixels the window must show 28px of bar + 720px of game.
        assert!((width / zoom - GAME_WIDTH).abs() < 1e-9, "zoom {zoom}");
        assert!(
            (page_height / zoom - (CONTROL_BAR_HEIGHT + GAME_HEIGHT)).abs() < 1e-9,
            "zoom {zoom}"
        );
    }
    let (min_width, min_height) = game_window_inner_size(MIN_GAME_ZOOM);
    assert_eq!(
        (min_width, min_height),
        (600.0, 374.0 + MACOS_TITLEBAR_HEIGHT)
    );
    let script = build_game_init_script(&BrowserIdentity::fallback());
    assert!(script.contains(r#"<option value="0.5">50%</option>"#));
    assert!(!script.contains(r#"<option value="0.4"#));
}

#[test]
fn browser_identity_parses_a_supplied_webview_version() {
    let browser = BrowserIdentity::from_webview_version("151.0.4129.59").unwrap();

    assert_eq!(browser.major_version, "151");
    assert_eq!(browser.full_version, "151.0.4129.59");
    assert!(browser.user_agent().contains("Chrome/151.0.4129.59"));
    assert!(browser.user_agent().contains("Edg/151.0.4129.59"));

    let script = build_game_init_script(&browser);
    assert!(script.contains(r#"brand: "Microsoft Edge", version: "151""#));
    assert!(script.contains(r#"uaFullVersion: "151.0.4129.59""#));
    assert!(script.contains(r#"brand: "Chromium", version: "151.0.4129.59""#));
    assert!(!script.contains("__KC_"));

    let cdp: serde_json::Value = serde_json::from_str(&browser.cdp_override_params()).unwrap();
    assert_eq!(cdp["userAgentMetadata"]["brands"][0]["version"], "151");
    assert_eq!(
        cdp["userAgentMetadata"]["fullVersionList"][0]["version"],
        "151.0.4129.59"
    );
    assert_eq!(cdp["userAgentMetadata"]["fullVersion"], "151.0.4129.59");
}

#[test]
fn browser_identity_rejects_non_version_input() {
    for invalid in ["", "151", "151.beta.1", "151.0.0.0;alert(1)"] {
        assert!(BrowserIdentity::from_webview_version(invalid).is_none());
    }
}

#[test]
fn game_init_script_expands_rust_layout_constants() {
    let script = build_game_init_script(&BrowserIdentity::fallback());
    assert!(!script.contains("__KC_"));
    assert!(script.contains("width: 1200px"));
    assert!(script.contains("height: 720px"));
    assert!(script.contains("top: 28px"));
}

#[test]
fn game_init_script_exits_child_frames_before_touching_browser_state() {
    let script = build_game_init_script(&BrowserIdentity::fallback());
    let child_frame_guard = script
        .find("if (!isTop) return;")
        .expect("initialization script must exit in child frames");
    let user_agent_override = script
        .find("Object.defineProperty(navigator, 'userAgentData'")
        .expect("user agent override must remain available to the DMM host page");
    let stylesheet_definition = script
        .find("var COMMON_CSS")
        .expect("DMM host-page stylesheet must remain available");

    assert!(child_frame_guard < user_agent_override);
    assert!(child_frame_guard < stylesheet_definition);
}

#[test]
fn game_layout_keeps_dmm_purchase_dialog_above_the_game() {
    let script = build_game_init_script(&BrowserIdentity::fallback());

    assert!(script.contains("#game_frame"));
    assert!(script.contains("z-index: 1 !important"));
    assert!(!script.contains(
        "if (sibling !== node) sibling.style.setProperty('display', 'none', 'important')"
    ));
}

#[test]
fn game_iframe_disables_its_own_scrollbars() {
    let script = build_game_init_script(&BrowserIdentity::fallback());

    assert!(script.contains("frame.setAttribute('scrolling', 'no')"));
}

/// Every id the bar can send must exist on the Rust side; see
/// `window_toggle::tests` for the views and `overlay.rs` for the switches.
#[test]
fn control_bar_opens_every_view_with_one_button() {
    let script = build_game_init_script(&BrowserIdentity::fallback());

    for view in [
        "homeport",
        "quests",
        "kantai",
        "ships",
        "equips",
        "improvement",
        "battle",
        "event",
        "options",
    ] {
        assert_eq!(
            script.matches(&format!("['{view}',")).count(),
            1,
            "{view} must have exactly one button"
        );
    }
    assert!(script.contains("run('toggle_view', { view: "));
}

#[test]
fn control_bar_switches_every_overlay() {
    let script = build_game_init_script(&BrowserIdentity::fallback());
    let commands = include_str!("../lib.rs");

    for command in [
        "set_minimap_enabled",
        "set_formation_hint_enabled",
        "set_battle_info_enabled",
        "set_fleet_cond_enabled",
        "set_equipment_bonus_enabled",
        "set_support_timer_enabled",
        "set_taiha_alert_enabled",
    ] {
        assert!(script.contains(&format!("'{command}'")), "{command}");
        assert!(commands.contains(command), "{command} is not registered");
    }
    assert!(script.contains("id=\"kc-minimap\""));
}

#[test]
fn control_bar_has_screenshot_and_guarded_reload() {
    let script = build_game_init_script(&BrowserIdentity::fallback());

    assert!(script.contains("invoke('take_game_screenshot')"));
    assert!(script.contains("window.location.reload()"));
    assert!(script.contains("barState.in_sortie && !reloadArmed"));
    // Without a saved zoom the page really is at 100%.
    assert!(script.contains(r#"<option value="1" selected>100%</option>"#));
}

#[test]
fn event_map_shows_unsupplied_airbase_warning() {
    let script = build_game_init_script(&BrowserIdentity::fallback());

    assert!(script.contains("id = 'kc-airbase-supply-warning'"));
    assert!(script.contains("invoke('get_air_bases')"));
    assert!(script.contains("plane.count) < Number(plane.max_count"));
    assert!(script.contains("screen === 'SortieSelectEvent' && needsSupply"));
    assert!(script.contains("kc-airbase-supply-blink"));
}

#[test]
fn game_window_has_support_timers() {
    let module = include_str!("mod.rs");
    let page = include_str!("../../../public/nozaki-timer.html");

    assert!(module.contains("\"nozaki-timer\""));
    assert!(module.contains("nozaki_timer::reposition_overlay"));
    assert!(page.contains("window.showFleetStatus"));
    assert!(page.contains("Cond"));
    assert!(page.contains("母港更新待ち"));
    assert!(
        module.contains(".focusable(!matches!(window_label, \"nozaki-timer\" | \"fleet-status\"))")
    );
    let timer = include_str!("../nozaki_timer.rs");
    assert!(timer.contains("SW_SHOWNOACTIVATE"));
}

#[test]
fn game_popups_only_accept_https_urls() {
    assert!(is_allowed_popup_url(
        &Url::parse("https://point.dmm.com/choice/pay").unwrap()
    ));
    assert!(!is_allowed_popup_url(
        &Url::parse("javascript:alert(1)").unwrap()
    ));
    assert!(!is_allowed_popup_url(
        &Url::parse("data:text/html,unsafe").unwrap()
    ));
}

#[test]
fn point_charge_return_urls_close_the_popup() {
    for url in [
        "https://point.dmm.com/close?basket_service_type=freegame",
        "https://point.dmm.com/window/close",
        "https://point.dmm.com/close.html",
    ] {
        assert!(is_point_charge_return_url(&Url::parse(url).unwrap()));
    }

    assert!(!is_point_charge_return_url(
        &Url::parse(
            "https://point.dmm.com/choice/pay?back_url=https%3A%2F%2Fpoint.dmm.com%2Fwindow%2Fclose"
        )
        .unwrap()
    ));
    assert!(!is_point_charge_return_url(
        &Url::parse("https://example.com/close?basket_service_type=freegame").unwrap()
    ));
}
