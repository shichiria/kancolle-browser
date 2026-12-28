use log::info;
use std::sync::atomic::Ordering;
use tauri::{Manager, State};

use crate::game_window::{CONTROL_BAR_HEIGHT, MACOS_TITLEBAR_HEIGHT};
use crate::AppState;

#[tauri::command]
pub(crate) fn set_formation_hint_enabled(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    state
        .prefs
        .formation_hint_enabled
        .store(enabled, Ordering::Relaxed);

    crate::settings::persist_flag(&app, crate::settings::FORMATION_HINT_ENABLED, enabled)?;

    // Hide hint window immediately when disabled
    if !enabled {
        crate::api::hide_formation_hint(&app);
    }

    info!(
        "Formation hint set to {}",
        if enabled { "enabled" } else { "disabled" }
    );
    crate::control_bar::notify_overlay_settings(&app);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_formation_hint_enabled(state: State<AppState>) -> bool {
    state.prefs.formation_hint_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
pub(crate) fn set_taiha_alert_enabled(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    state
        .prefs
        .taiha_alert_enabled
        .store(enabled, Ordering::Relaxed);

    crate::settings::persist_flag(&app, crate::settings::TAIHA_ALERT_ENABLED, enabled)?;

    info!(
        "Taiha alert set to {}",
        if enabled { "enabled" } else { "disabled" }
    );
    crate::api::battle_info::refresh_taiha_notice(&app);
    crate::control_bar::notify_overlay_settings(&app);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_taiha_alert_enabled(state: State<AppState>) -> bool {
    state.prefs.taiha_alert_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
pub(crate) fn set_battle_info_enabled(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    state
        .prefs
        .battle_info_enabled
        .store(enabled, Ordering::Relaxed);

    crate::settings::persist_flag(&app, crate::settings::BATTLE_INFO_ENABLED, enabled)?;

    if enabled {
        // Re-show overlay with stored data if available
        let stored =
            crate::lock_or_recover(&state.overlay.last_battle_info, "last_battle_info").clone();
        if let Some(data) = stored {
            info!("Battle info re-enabled, re-showing stored data");
            crate::api::battle_info::show_battle_info_overlay(&app, &data);
        }
    } else {
        // Keep the stored data; hide_battle_info_overlay clears it on the next node.
        crate::api::battle_info::clear_battle_info(&app);
    }

    info!(
        "Battle info overlay set to {}",
        if enabled { "enabled" } else { "disabled" }
    );
    crate::control_bar::notify_overlay_settings(&app);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_battle_info_enabled(state: State<AppState>) -> bool {
    state.prefs.battle_info_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
pub(crate) fn set_fleet_cond_enabled(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    state
        .prefs
        .fleet_cond_enabled
        .store(enabled, Ordering::Relaxed);
    crate::settings::persist_flag(&app, crate::settings::FLEET_COND_ENABLED, enabled)?;
    crate::nozaki_timer::refresh_overlay(&app);
    info!("Fleet Cond overlay set to {enabled}");
    crate::control_bar::notify_overlay_settings(&app);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_fleet_cond_enabled(state: State<AppState>) -> bool {
    state.prefs.fleet_cond_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
pub(crate) fn set_equipment_bonus_enabled(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    state
        .prefs
        .equipment_bonus_enabled
        .store(enabled, Ordering::Relaxed);
    crate::settings::persist_flag(&app, crate::settings::EQUIPMENT_BONUS_ENABLED, enabled)?;
    crate::equipment_bonus::invalidate();
    crate::nozaki_timer::refresh_overlay(&app);
    crate::control_bar::notify_overlay_settings(&app);
    Ok(())
}
#[tauri::command]
pub(crate) fn get_equipment_bonus_enabled(state: State<AppState>) -> bool {
    state.prefs.equipment_bonus_enabled.load(Ordering::Relaxed)
}

#[tauri::command]
pub(crate) fn set_support_timer_enabled(
    app: tauri::AppHandle,
    state: State<AppState>,
    enabled: bool,
) -> Result<(), String> {
    state
        .prefs
        .support_timer_enabled
        .store(enabled, Ordering::Relaxed);
    crate::settings::persist_flag(&app, crate::settings::SUPPORT_TIMER_ENABLED, enabled)?;
    crate::nozaki_timer::refresh_overlay(&app);
    info!("Support timer overlay set to {enabled}");
    crate::control_bar::notify_overlay_settings(&app);
    Ok(())
}

#[tauri::command]
pub(crate) fn get_support_timer_enabled(state: State<AppState>) -> bool {
    state.prefs.support_timer_enabled.load(Ordering::Relaxed)
}

/// Geometry of the 1200x720 game canvas on screen.
#[derive(Debug, Clone, Copy)]
pub(crate) struct GameCanvas {
    /// Inner position of the game window in physical pixels.
    origin: (i32, i32),
    scale: f64,
    zoom: f64,
}

impl GameCanvas {
    pub(crate) fn current(app: &tauri::AppHandle) -> Result<Self, String> {
        let window = app.get_window("game").ok_or("Game window not found")?;
        let origin = window.inner_position().map_err(|error| error.to_string())?;
        Ok(Self {
            origin: (origin.x, origin.y),
            scale: window.scale_factor().unwrap_or(1.0),
            zoom: game_zoom(app),
        })
    }

    /// Screen position of a canvas point. The control bar above the canvas is
    /// scaled by the page zoom too.
    pub(crate) fn position(&self, x: f64, y: f64) -> tauri::PhysicalPosition<i32> {
        let top = (CONTROL_BAR_HEIGHT + y) * self.zoom + MACOS_TITLEBAR_HEIGHT;
        tauri::PhysicalPosition::new(
            self.origin.0 + (x * self.zoom * self.scale).round() as i32,
            self.origin.1 + (top * self.scale).round() as i32,
        )
    }

    pub(crate) fn size(&self, width: f64, height: f64) -> tauri::PhysicalSize<u32> {
        let physical = |length: f64| (length * self.zoom * self.scale).round().max(1.0) as u32;
        tauri::PhysicalSize::new(physical(width), physical(height))
    }
}

pub(crate) fn game_zoom(app: &tauri::AppHandle) -> f64 {
    app.try_state::<AppState>()
        .map(|state| *crate::lock_or_recover(&state.overlay.game_zoom, "game_zoom"))
        .unwrap_or(1.0)
}

/// Cover the whole game window with the 大破 dialog. Unlike every other
/// overlay it takes the mouse on purpose until the player confirms.
pub(crate) fn show_taiha_dialog(app: &tauri::AppHandle, ships: &[String]) -> Result<(), String> {
    app.state::<AppState>()
        .overlay
        .taiha_dialog_visible
        .store(true, Ordering::Relaxed);
    fit_taiha_dialog(app)?;
    let ships = serde_json::to_string(ships).map_err(|error| error.to_string())?;
    app.get_webview("game-overlay")
        .ok_or("Overlay not found")?
        .eval(format!("window.showTaihaWarning({ships})"))
        .map_err(|error| error.to_string())
}

/// Follow the game window size while the 大破 dialog is up.
pub(crate) fn fit_taiha_dialog(app: &tauri::AppHandle) -> Result<(), String> {
    if !app
        .state::<AppState>()
        .overlay
        .taiha_dialog_visible
        .load(Ordering::Relaxed)
    {
        return Ok(());
    }
    let size = app
        .get_window("game")
        .ok_or("Game window not found")?
        .inner_size()
        .map_err(|error| error.to_string())?;
    let overlay = app.get_webview("game-overlay").ok_or("Overlay not found")?;
    overlay
        .set_position(tauri::LogicalPosition::new(0.0, 0.0))
        .map_err(|error| error.to_string())?;
    overlay.set_size(size).map_err(|error| error.to_string())
}

/// Close the 大破 dialog and give the mouse back to the game.
#[tauri::command]
pub(crate) fn dismiss_overlay(app: tauri::AppHandle, state: State<AppState>) -> Result<(), String> {
    state
        .overlay
        .taiha_dialog_visible
        .store(false, Ordering::Relaxed);
    app.get_webview("game-overlay")
        .ok_or("Overlay not found")?
        .set_size(tauri::LogicalSize::new(1.0, 1.0))
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub(crate) async fn set_minimap_enabled(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    game_state: State<'_, crate::api::models::GameState>,
    enabled: bool,
) -> Result<bool, String> {
    state
        .prefs
        .minimap_enabled
        .store(enabled, Ordering::Relaxed);
    crate::settings::persist_flag(&app, crate::settings::MINIMAP_ENABLED, enabled)?;

    if enabled {
        // Outside a sortie there is no map to show yet.
        let inner = game_state.inner.read().await;
        if let Some(sortie) = inner.sortie.battle_logger.active_sortie_ref() {
            crate::api::send_minimap_data(&app, sortie);
        }
    } else {
        crate::minimap_window::clear(&app);
    }
    crate::control_bar::notify_overlay_settings(&app);
    Ok(enabled)
}

#[tauri::command]
pub(crate) fn get_minimap_enabled(state: State<AppState>) -> bool {
    state.prefs.minimap_enabled.load(Ordering::Relaxed)
}

/// Battle info sits between the phase heading and the enemy formation, the
/// only strip at the top that stays empty during a battle.
const BATTLE_INFO_CANVAS_POSITION: (f64, f64) = (450.0, 6.0);

pub(crate) fn reposition_battle_info(app: &tauri::AppHandle) {
    let Some(window) = app.get_window("battle-info") else {
        return;
    };
    let (x, y) = BATTLE_INFO_CANVAS_POSITION;
    let result = GameCanvas::current(app).and_then(|canvas| {
        window
            .set_position(canvas.position(x, y))
            .map_err(|error| error.to_string())
    });
    if let Err(error) = result {
        log::warn!("[BattleInfo] failed to position: {error}");
    }
}

/// Keep the formation hint on its button after the game window moved or changed
/// its zoom.
pub(crate) fn reposition_formation_hint(app: &tauri::AppHandle) -> Result<(), String> {
    let rect = *crate::lock_or_recover(
        &app.state::<AppState>().overlay.formation_hint_rect,
        "formation_hint_rect",
    );
    let Some((x, y, width, height)) = rect else {
        return Ok(());
    };
    let canvas = GameCanvas::current(app)?;
    let position = canvas.position(x, y);
    // Offset found by hand on macOS, on top of the title bar.
    #[cfg(target_os = "macos")]
    let position = tauri::PhysicalPosition::new(
        position.x + (6.0 * canvas.scale) as i32,
        position.y + (2.0 * canvas.scale) as i32,
    );
    let size = canvas.size(width, height);
    app.get_window("formation-hint")
        .ok_or("formation-hint window not found")?
        .set_size(size)
        .map_err(|error| error.to_string())?;
    app.get_webview("formation-hint-content")
        .ok_or("formation-hint-content webview not found")?
        .set_size(size)
        .map_err(|error| error.to_string())?;
    app.get_window("formation-hint")
        .ok_or("formation-hint window not found")?
        .set_position(position)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canvas_points_follow_window_zoom_and_dpi() {
        let canvas = GameCanvas {
            origin: (100, 50),
            scale: 1.5,
            zoom: 0.5,
        };
        let titlebar = (MACOS_TITLEBAR_HEIGHT * 1.5) as i32;
        let origin = canvas.position(0.0, 0.0);
        assert_eq!((origin.x, origin.y), (100, 50 + 21 + titlebar));
        let corner = canvas.position(1200.0, 720.0);
        assert_eq!((corner.x, corner.y), (1000, 50 + 561 + titlebar));
        let size = canvas.size(1200.0, 720.0);
        assert_eq!((size.width, size.height), (900, 540));
        // A window needs at least one pixel.
        assert_eq!(canvas.size(0.0, 0.0), tauri::PhysicalSize::new(1, 1));
    }
}
