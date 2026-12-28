//! What the bar above the game shows: open views, overlay switches and the
//! notices that must not cover the game.

use std::sync::atomic::Ordering;

use serde::Serialize;
use tauri::{Emitter, State};

use crate::api::models::{FleetSummary, GameState};
use crate::AppState;

/// ON/OFF of every overlay the player can switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct OverlayFlags {
    minimap: bool,
    formation_hint: bool,
    battle_info: bool,
    fleet_cond: bool,
    equipment_bonus: bool,
    support_timer: bool,
    taiha_alert: bool,
}

impl OverlayFlags {
    fn current(state: &AppState) -> Self {
        let prefs = &state.prefs;
        Self {
            minimap: prefs.minimap_enabled.load(Ordering::Relaxed),
            formation_hint: prefs.formation_hint_enabled.load(Ordering::Relaxed),
            battle_info: prefs.battle_info_enabled.load(Ordering::Relaxed),
            fleet_cond: prefs.fleet_cond_enabled.load(Ordering::Relaxed),
            equipment_bonus: prefs.equipment_bonus_enabled.load(Ordering::Relaxed),
            support_timer: prefs.support_timer_enabled.load(Ordering::Relaxed),
            taiha_alert: prefs.taiha_alert_enabled.load(Ordering::Relaxed),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ExpeditionNotice {
    fleet_id: i32,
    name: String,
    /// Unix time in milliseconds.
    return_time: i64,
}

fn expedition_notices(fleets: &[FleetSummary]) -> Vec<ExpeditionNotice> {
    fleets
        .iter()
        .filter_map(|fleet| {
            let expedition = fleet.expedition.as_ref()?;
            (expedition.return_time > 0).then(|| ExpeditionNotice {
                fleet_id: fleet.id,
                name: expedition.mission_name.clone(),
                return_time: expedition.return_time,
            })
        })
        .collect()
}

#[derive(Debug, Serialize)]
pub(crate) struct ControlBarState {
    open: Vec<String>,
    overlays: OverlayFlags,
    minimap_adjusting: bool,
    in_sortie: bool,
    /// Heavily damaged ships without damage control, known since the last
    /// battle result: the player is about to choose between advance and retreat.
    taiha: Vec<String>,
    expeditions: Vec<ExpeditionNotice>,
    /// Minutes until the practice list refreshes, while practice is still open.
    exercise_minutes: Option<i64>,
}

#[tauri::command]
pub(crate) async fn get_control_bar_state(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    game_state: State<'_, GameState>,
) -> Result<ControlBarState, String> {
    let (in_sortie, expeditions) = {
        let inner = game_state.inner.read().await;
        (
            inner.sortie.battle_logger.is_in_sortie(),
            inner
                .sortie
                .last_port_summary
                .as_ref()
                .map(|port| expedition_notices(&port.fleets))
                .unwrap_or_default(),
        )
    };
    let overlays = OverlayFlags::current(&state);
    let taiha = if overlays.taiha_alert {
        crate::lock_or_recover(&state.overlay.taiha_ships, "taiha_ships").clone()
    } else {
        Vec::new()
    };
    Ok(ControlBarState {
        open: crate::window_toggle::open_views(&app),
        overlays,
        minimap_adjusting: crate::minimap_window::is_adjusting(&app),
        in_sortie,
        taiha,
        expeditions,
        exercise_minutes: crate::practice_alert::minutes_remaining(&app),
    })
}

/// Keep the other place that shows the switches in step.
pub(crate) fn notify_overlay_settings(app: &tauri::AppHandle) {
    if let Err(error) = app.emit(crate::events::OVERLAY_SETTINGS_CHANGED, ()) {
        log::warn!("Failed to announce overlay settings: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::ExpeditionInfo;

    fn fleet(id: i32, return_time: Option<i64>) -> FleetSummary {
        FleetSummary {
            id,
            name: format!("第{id}艦隊"),
            expedition: return_time.map(|return_time| ExpeditionInfo {
                mission_id: 5,
                mission_name: "海上護衛任務".to_string(),
                return_time,
            }),
            ships: Vec::new(),
        }
    }

    #[test]
    fn only_fleets_on_an_expedition_are_listed() {
        let notices = expedition_notices(&[
            fleet(1, None),
            fleet(2, Some(1_800_000)),
            fleet(3, Some(0)),
            fleet(4, Some(900_000)),
        ]);
        let listed: Vec<_> = notices
            .iter()
            .map(|notice| (notice.fleet_id, notice.return_time))
            .collect();
        assert_eq!(listed, [(2, 1_800_000), (4, 900_000)]);
        assert!(expedition_notices(&[]).is_empty());
    }
}
