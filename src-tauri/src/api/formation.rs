use std::collections::HashMap;
use std::path::Path;
use tauri::{AppHandle, Manager};

pub(crate) fn load_memory(path: &Path) -> HashMap<String, i32> {
    match std::fs::read_to_string(path) {
        Ok(contents) => serde_json::from_str(&contents).unwrap_or_default(),
        Err(_) => HashMap::new(),
    }
}

pub(super) fn save_memory(path: &Path, memory: &HashMap<String, i32>) {
    if let Ok(json) = serde_json::to_string_pretty(memory) {
        let _ = std::fs::write(path, json);
    }
}

fn fleet_kind(is_combined: bool) -> &'static str {
    if is_combined {
        "combined"
    } else {
        "normal"
    }
}

fn memory_key(map_area: i32, map_no: i32, cell_no: i32, is_combined: bool) -> String {
    format!(
        "{}-{}-{}-{}",
        map_area,
        map_no,
        cell_no,
        fleet_kind(is_combined)
    )
}

fn smoke_memory_key(formation_key: &str) -> String {
    format!("{formation_key}:smoke")
}

fn formation_matches_fleet(formation: i32, is_combined: bool) -> bool {
    if is_combined {
        (11..=14).contains(&formation)
    } else {
        (1..=6).contains(&formation)
    }
}

/// Event maps use three-digit map IDs (for example 621/622), while regular
/// maps use IDs such as 15 or 75. mapinfo is replaced on every refresh, so the
/// presence of an event-map gauge also tells us whether 警戒陣 is available.
pub(super) fn alert_formation_available(mapinfo_gauges: &HashMap<i32, i32>) -> bool {
    mapinfo_gauges.keys().any(|map_id| *map_id >= 100)
}

/// Read the formation and smoke selection remembered for a map cell.
///
/// Older files used a fleet-agnostic "{area}-{map}-{cell}" key. Keep those
/// entries usable only when the formation ID matches the current fleet type,
/// so a legacy normal-fleet choice is never drawn over the combined-fleet UI
/// (or vice versa).
pub(super) fn remembered_selection(
    memory: &HashMap<String, i32>,
    map_area: i32,
    map_no: i32,
    cell_no: i32,
    is_combined: bool,
) -> Option<(i32, i32)> {
    let key = memory_key(map_area, map_no, cell_no, is_combined);
    if let Some(&formation) = memory.get(&key) {
        let smoke_type = memory
            .get(&smoke_memory_key(&key))
            .copied()
            .unwrap_or(0)
            .max(0);
        return Some((formation, smoke_type));
    }

    let legacy_key = format!("{map_area}-{map_no}-{cell_no}");
    memory
        .get(&legacy_key)
        .copied()
        .filter(|formation| formation_matches_fleet(*formation, is_combined))
        .map(|formation| (formation, 0))
}

/// Store normal and combined-fleet selections independently. Smoke state lives
/// under a companion key so formation_memory.json remains compatible with the
/// existing integer-valued file format.
pub(super) fn remember_selection(
    memory: &mut HashMap<String, i32>,
    map_area: i32,
    map_no: i32,
    cell_no: i32,
    is_combined: bool,
    formation: i32,
    smoke_type: i32,
) -> String {
    let key = memory_key(map_area, map_no, cell_no, is_combined);
    memory.insert(key.clone(), formation);

    let smoke_key = smoke_memory_key(&key);
    if smoke_type > 0 {
        memory.insert(smoke_key, smoke_type);
    } else {
        memory.remove(&smoke_key);
    }

    key
}

/// Get Japanese name for a formation ID
pub(crate) fn formation_name(id: i32) -> &'static str {
    match id {
        1 => "単縦陣",
        2 => "複縦陣",
        3 => "輪形陣",
        4 => "梯形陣",
        5 => "単横陣",
        6 => "警戒陣",
        11 => "第一警戒航行序列(対潜警戒)",
        12 => "第二警戒航行序列(前方警戒)",
        13 => "第三警戒航行序列(輪形陣)",
        14 => "第四警戒航行序列(戦闘隊形)",
        _ => "不明",
    }
}

/// Standard labels with a small margin, and the longer combined-fleet ones.
const LABEL: (f64, f64) = (154.0, 48.0);
const COMBINED_LABEL: (f64, f64) = (214.0, 45.0);

/// Formation button label rect in game canvas (1200x720) coordinates: (x, y, w, h)
///
/// The places are those of the original client (`FormationBoxContainer`, box
/// position plus the label's offset of (15, 161); `FormationBoxContainerCombined`
/// plus (17, 143)) and were checked against recorded screens on 2026-12-28.
fn get_formation_button_rect(
    formation: i32,
    ship_count: usize,
    alert_formation_available: bool,
) -> Option<(f64, f64, f64, f64)> {
    const TOP: f64 = 253.0;
    const BOTTOM: f64 = 491.0;
    // The client offers 輪形陣 from five ships. The other two buttons of the top
    // row move over only while 警戒陣 is available.
    let has_ring = ship_count >= 5;
    let shifted_top = alert_formation_available && !has_ring;

    let (x, y, (width, height)) = match formation {
        1 => (if shifted_top { 695.0 } else { 596.0 }, TOP, LABEL),
        2 => (if shifted_top { 891.0 } else { 791.0 }, TOP, LABEL),
        3 if has_ring => (989.0, TOP, LABEL),
        // 警戒陣 adds a third button to the bottom row during some events.
        4 if alert_formation_available => (596.0, BOTTOM, LABEL),
        5 if alert_formation_available => (791.0, BOTTOM, LABEL),
        6 if alert_formation_available => (989.0, BOTTOM, LABEL),
        4 => (698.0, BOTTOM, LABEL),
        5 => (894.0, BOTTOM, LABEL),
        11 => (641.0, 239.0, COMBINED_LABEL), // 第一警戒航行序列
        12 => (888.0, 239.0, COMBINED_LABEL), // 第二警戒航行序列
        13 => (641.0, 445.0, COMBINED_LABEL), // 第三警戒航行序列
        14 => (888.0, 445.0, COMBINED_LABEL), // 第四警戒航行序列
        _ => return None,
    };

    Some((x, y, width, height))
}

/// Smoke button rect in game canvas coordinates, from the client's `SmokeButton`.
fn get_smoke_button_rect(
    is_combined: bool,
    alert_formation_available: bool,
) -> (f64, f64, f64, f64) {
    const SIZE: f64 = 52.0;
    let (x, y) = match (is_combined, alert_formation_available) {
        (true, _) => (565.0, 446.0),
        (false, true) => (522.0, 497.0),
        (false, false) => (623.0, 497.0),
    };
    (x, y, SIZE, SIZE)
}

fn union_rect(first: (f64, f64, f64, f64), second: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let left = first.0.min(second.0);
    let top = first.1.min(second.1);
    let right = (first.0 + first.2).max(second.0 + second.2);
    let bottom = (first.1 + first.3).max(second.1 + second.3);
    (left, top, right - left, bottom - top)
}

/// Show formation highlight using the click-through formation-hint window
pub(crate) fn show_formation_hint(
    app: &AppHandle,
    formation: i32,
    ship_count: usize,
    smoke: bool,
    alert_formation_available: bool,
) {
    log::info!(
        "[FormationHint] show: formation={} ({}), ships={}, smoke={}",
        formation,
        formation_name(formation),
        ship_count,
        smoke
    );

    let Some(state) = app.try_state::<crate::AppState>() else {
        return;
    };
    if !state
        .prefs
        .formation_hint_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }
    let Some(formation_rect) =
        get_formation_button_rect(formation, ship_count, alert_formation_available)
    else {
        log::warn!("[FormationHint] no button rect for formation={formation}");
        return;
    };
    let smoke_rect =
        smoke.then(|| get_smoke_button_rect(formation >= 11, alert_formation_available));
    let bounds = smoke_rect
        .map(|rect| union_rect(formation_rect, rect))
        .unwrap_or(formation_rect);

    *crate::lock_or_recover(&state.overlay.formation_hint_rect, "formation_hint_rect") =
        Some(bounds);
    if let Err(error) = draw_frames(app, bounds, formation_rect, smoke_rect)
        .and_then(|()| crate::overlay::reposition_formation_hint(app))
        .and_then(|()| hint_window(app)?.show().map_err(|error| error.to_string()))
    {
        log::warn!("[FormationHint] failed to show: {error}");
    }
}

/// Tell the page where the frames are inside the window.
fn draw_frames(
    app: &AppHandle,
    bounds: (f64, f64, f64, f64),
    formation: (f64, f64, f64, f64),
    smoke: Option<(f64, f64, f64, f64)>,
) -> Result<(), String> {
    let inside = |rect: (f64, f64, f64, f64)| {
        (
            (rect.0 - bounds.0) / bounds.2,
            (rect.1 - bounds.1) / bounds.3,
            rect.2 / bounds.2,
            rect.3 / bounds.3,
        )
    };
    app.get_webview("formation-hint-content")
        .ok_or("formation-hint-content webview not found")?
        .eval(format!(
            "window.setFormationHint({}, {});",
            serde_json::json!(inside(formation)),
            serde_json::json!(smoke.map(inside))
        ))
        .map_err(|error| error.to_string())
}

fn hint_window(app: &AppHandle) -> Result<tauri::Window, String> {
    app.get_window("formation-hint")
        .ok_or_else(|| "formation-hint window not found".to_string())
}

/// Hide formation hint window
pub fn hide_formation_hint(app: &AppHandle) {
    if let Some(state) = app.try_state::<crate::AppState>() {
        *crate::lock_or_recover(&state.overlay.formation_hint_rect, "formation_hint_rect") = None;
    }
    if let Err(error) =
        hint_window(app).and_then(|window| window.hide().map_err(|error| error.to_string()))
    {
        log::warn!("[FormationHint] failed to hide: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::{
        alert_formation_available, get_formation_button_rect, get_smoke_button_rect,
        remember_selection, remembered_selection, union_rect,
    };
    use std::collections::HashMap;

    #[test]
    fn standard_formation_uses_standard_label_size() {
        let (_, _, width, height) = get_formation_button_rect(1, 6, false).unwrap();
        assert_eq!((width, height), (154.0, 48.0));
    }

    #[test]
    fn event_map_gauge_enables_alert_formation_layout() {
        assert!(!alert_formation_available(&HashMap::from([(75, 3)])));
        assert!(alert_formation_available(&HashMap::from([
            (75, 3),
            (622, 3)
        ])));
    }

    /// Expected values: label edges measured on recorded 1200x720 screens
    /// (inside of the gold frame, so the highlight must start just outside).
    #[test]
    fn highlight_surrounds_the_buttons_on_recorded_screens() {
        let measured = [
            (1, 598.0, 747.0, 255.0, 296.0),
            (2, 794.0, 943.0, 255.0, 296.0),
            (3, 992.0, 1141.0, 255.0, 296.0),
            (4, 700.0, 849.0, 494.0, 535.0),
            (5, 897.0, 1046.0, 494.0, 535.0),
        ];
        for (formation, left, right, top, bottom) in measured {
            let (x, y, width, height) = get_formation_button_rect(formation, 6, false).unwrap();
            assert!((0.0..=4.0).contains(&(left - x)), "{formation} left");
            assert!(
                (0.0..=5.0).contains(&(x + width - right)),
                "{formation} right"
            );
            assert!((0.0..=4.0).contains(&(top - y)), "{formation} top");
            assert!(
                (0.0..=6.0).contains(&(y + height - bottom)),
                "{formation} bottom"
            );
        }
    }

    /// 1-1 to 1-3 with four ships, recorded on 2026-12-13.
    #[test]
    fn four_ships_keep_the_regular_places_outside_events() {
        for formation in [1, 2, 4, 5] {
            assert_eq!(
                get_formation_button_rect(formation, 4, false),
                get_formation_button_rect(formation, 6, false)
            );
        }
        assert!(get_formation_button_rect(3, 4, false).is_none());
        assert!(get_formation_button_rect(6, 6, false).is_none());
    }

    #[test]
    fn alert_formation_changes_the_layout_like_the_client() {
        let left = |formation, ships| get_formation_button_rect(formation, ships, true).unwrap().0;
        // Six buttons: the same three columns on both rows.
        assert_eq!([left(1, 6), left(2, 6), left(3, 6)], [596.0, 791.0, 989.0]);
        assert_eq!([left(4, 6), left(5, 6), left(6, 6)], [596.0, 791.0, 989.0]);
        // Without 輪形陣 the top row moves over, the bottom row stays.
        assert_eq!([left(1, 4), left(2, 4)], [695.0, 891.0]);
        assert_eq!([left(4, 4), left(5, 4), left(6, 4)], [596.0, 791.0, 989.0]);
        assert!(get_formation_button_rect(3, 4, true).is_none());
    }

    #[test]
    fn combined_fleet_formation_covers_the_long_label() {
        assert_eq!(
            get_formation_button_rect(13, 6, false),
            Some((641.0, 445.0, 214.0, 45.0))
        );
    }

    #[test]
    fn normal_and_combined_selections_are_stored_separately() {
        let mut memory = HashMap::new();
        remember_selection(&mut memory, 46, 1, 7, false, 6, 0);
        remember_selection(&mut memory, 46, 1, 7, true, 13, 2);

        assert_eq!(remembered_selection(&memory, 46, 1, 7, false), Some((6, 0)));
        assert_eq!(remembered_selection(&memory, 46, 1, 7, true), Some((13, 2)));
    }

    #[test]
    fn legacy_selection_is_only_used_for_matching_fleet_type() {
        let mut memory = HashMap::new();
        memory.insert("2-3-4".to_string(), 5);

        assert_eq!(remembered_selection(&memory, 2, 3, 4, false), Some((5, 0)));
        assert_eq!(remembered_selection(&memory, 2, 3, 4, true), None);
    }

    #[test]
    fn clearing_smoke_removes_companion_entry() {
        let mut memory = HashMap::new();
        remember_selection(&mut memory, 1, 1, 1, true, 13, 3);
        remember_selection(&mut memory, 1, 1, 1, true, 14, 0);

        assert_eq!(remembered_selection(&memory, 1, 1, 1, true), Some((14, 0)));
    }

    #[test]
    fn smoke_rect_is_left_of_third_combined_formation() {
        let formation = get_formation_button_rect(13, 12, true).unwrap();
        let smoke = get_smoke_button_rect(true, true);
        let bounds = union_rect(formation, smoke);

        assert!(smoke.0 + smoke.2 <= formation.0);
        assert_eq!(bounds, (565.0, 445.0, 290.0, 53.0));
    }

    #[test]
    fn normal_smoke_button_tracks_the_bottom_row_layout() {
        assert_eq!(
            get_smoke_button_rect(false, true),
            (522.0, 497.0, 52.0, 52.0)
        );
        assert_eq!(
            get_smoke_button_rect(false, false),
            (623.0, 497.0, 52.0, 52.0)
        );
    }
}
