use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

/// Show the sortie on the minimap, if the player has it switched on.
pub(crate) fn update_minimap_overlay(app: &AppHandle, sortie: &crate::battle_log::SortieRecord) {
    let Some(state) = app.try_state::<crate::AppState>() else {
        return;
    };
    state
        .overlay
        .minimap_in_battle
        .store(false, Ordering::Relaxed);
    if state.prefs.minimap_enabled.load(Ordering::Relaxed) {
        log::debug!("[Minimap] updating overlay for map {}", sortie.map_display);
        send_minimap_data(app, sortie);
    }
}

/// Make room for the enemy fleet until the battle result arrives.
pub(super) fn battle_started(app: &AppHandle) {
    let Some(state) = app.try_state::<crate::AppState>() else {
        return;
    };
    state
        .overlay
        .minimap_in_battle
        .store(true, Ordering::Relaxed);
    if let Err(error) = crate::minimap_window::reposition(app) {
        log::warn!("[Minimap] failed to move for the battle: {error}");
    }
}

/// Send the sortie to the minimap window and show it.
pub fn send_minimap_data(app: &AppHandle, sortie: &crate::battle_log::SortieRecord) {
    let nodes: Vec<serde_json::Value> = sortie
        .nodes
        .iter()
        .map(|node| {
            serde_json::json!({
                "cell_no": node.cell_no,
                "event_kind": node.event_kind,
                "event_id": node.event_id,
                "has_battle": node.battle.is_some(),
            })
        })
        .collect();
    crate::minimap_window::eval(
        app,
        &format!(
            "window.updateMinimap({}, {})",
            serde_json::json!(sortie.map_display),
            serde_json::Value::from(nodes),
        ),
    );
    if let Err(error) = crate::minimap_window::show(app) {
        log::warn!("[Minimap] failed to show: {error}");
    }
}
