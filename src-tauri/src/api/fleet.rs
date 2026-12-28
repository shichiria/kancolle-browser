use log::{error, info, warn};
use tauri::{AppHandle, Emitter};

use super::models;
use super::ship::{collect_ship_marks, resolve_command_facility};

fn cached_fleet(fleets: &[models::FleetSummary], fleet_id: i32) -> Option<&models::FleetSummary> {
    fleets.iter().find(|fleet| fleet.id == fleet_id)
}

/// Process api_req_hensei/change - fleet composition change
/// request body has: api_id (fleet 1-4), api_ship_idx (position 0-5), api_ship_id (ship instance ID, -1=remove, -2=remove all except flagship)
pub(super) fn process_hensei_change(
    state: &mut models::GameStateInner,
    fleet_id: usize,
    ship_idx: i32,
    ship_id: i32,
    app: &AppHandle,
) {
    if fleet_id == 0 || fleet_id > state.profile.fleets.len() {
        warn!("hensei/change: invalid fleet_id {}", fleet_id);
        return;
    }
    let fidx = fleet_id - 1;

    if ship_id == -2 {
        // Remove all except flagship
        let flagship = if !state.profile.fleets[fidx].is_empty() {
            state.profile.fleets[fidx][0]
        } else {
            return;
        };
        state.profile.fleets[fidx] = vec![flagship];
        info!(
            "Fleet {} cleared (flagship {} retained)",
            fleet_id, flagship
        );
    } else if ship_id == -1 {
        // Remove ship at index
        let idx = ship_idx as usize;
        if idx < state.profile.fleets[fidx].len() {
            state.profile.fleets[fidx].remove(idx);
            info!("Fleet {} removed ship at index {}", fleet_id, idx);
        }
    } else {
        // Add/swap ship
        let idx = ship_idx as usize;

        // Find the ship being replaced at this position (if any)
        let replaced_id = if idx < state.profile.fleets[fidx].len() {
            state.profile.fleets[fidx][idx]
        } else {
            -1
        };

        // Check if this ship is already in another fleet (or same fleet different position) and swap
        for fi in 0..state.profile.fleets.len() {
            for si in 0..state.profile.fleets[fi].len() {
                if state.profile.fleets[fi][si] == ship_id && !(fi == fidx && si == idx) {
                    // Found the ship in another position — swap or remove
                    if replaced_id > 0 {
                        state.profile.fleets[fi][si] = replaced_id;
                    } else {
                        state.profile.fleets[fi].remove(si);
                    }
                    break;
                }
            }
        }

        // Place the ship at the target position
        while state.profile.fleets[fidx].len() <= idx {
            state.profile.fleets[fidx].push(-1);
        }
        state.profile.fleets[fidx][idx] = ship_id;

        // Remove any -1 gaps from all affected fleets
        for fi in 0..state.profile.fleets.len() {
            state.profile.fleets[fi].retain(|&id| id > 0);
        }

        info!("Fleet {} set index {} to ship {}", fleet_id, idx, ship_id);
    }

    emit_fleet_update(
        state,
        app,
        crate::nozaki_timer::SyncReason::CompositionChange,
    );
}

/// Process api_req_hensei/preset_select - load preset fleet
pub(super) fn process_hensei_preset_select(
    state: &mut models::GameStateInner,
    data: &crate::api::dto::member::ApiHenseiPresetSelectResponse,
    app: &AppHandle,
) {
    let fleet_id = data.api_id as usize;
    if fleet_id == 0 || fleet_id > state.profile.fleets.len() {
        warn!("preset_select: invalid fleet_id {}", fleet_id);
        return;
    }
    let fidx = fleet_id - 1;

    let ship_ids: Vec<i32> = data
        .api_ship
        .iter()
        .filter(|&&id| id > 0)
        .copied()
        .collect();

    // Remove these ships from other fleets (preset load can pull ships)
    for fi in 0..state.profile.fleets.len() {
        if fi == fidx {
            continue;
        }
        state.profile.fleets[fi].retain(|id| !ship_ids.contains(id));
    }

    state.profile.fleets[fidx] = ship_ids;
    info!(
        "Fleet {} loaded from preset: {} ships",
        fleet_id,
        state.profile.fleets[fidx].len()
    );

    emit_fleet_update(state, app, crate::nozaki_timer::SyncReason::Observe);
}

/// Build and emit fleet summaries to the frontend
pub(super) fn emit_fleet_update(
    state: &models::GameStateInner,
    app: &AppHandle,
    timer_reason: crate::nozaki_timer::SyncReason,
) {
    let cached_fleets = state
        .sortie
        .last_port_summary
        .as_ref()
        .map(|port| port.fleets.as_slice())
        .unwrap_or_default();
    let fleets: Vec<models::FleetSummary> = state
        .profile
        .fleets
        .iter()
        .enumerate()
        .map(|(i, ship_ids)| {
            let mut ships: Vec<models::ShipSummary> = ship_ids
                .iter()
                .filter_map(|&id| {
                    state.profile.ships.get(&id).map(|info| {
                        let marks = collect_ship_marks(
                            info,
                            &state.profile.slotitems,
                            &state.master.slotitems,
                        );
                        models::ShipSummary {
                            id,
                            name: info.name.clone(),
                            lv: info.lv,
                            hp: info.hp,
                            maxhp: info.maxhp,
                            cond: info.cond,
                            fuel: info.fuel,
                            bull: info.bull,
                            damecon_name: marks.damecon_name,
                            command_facility_name: None,
                            special_equips: marks.special_equips,
                            can_opening_asw: marks.can_opening_asw,
                            soku: info.soku,
                        }
                    })
                })
                .collect();

            let fleet_id = (i + 1) as i32;
            resolve_command_facility(
                &mut ships,
                fleet_id,
                state.profile.combined_flag,
                &state.profile,
                &state.master.slotitems,
            );

            models::FleetSummary {
                id: fleet_id,
                name: cached_fleet(cached_fleets, fleet_id)
                    .map(|fleet| fleet.name.clone())
                    .unwrap_or_else(|| format!("第{}艦隊", i + 1)),
                ships,
                // Composition and equipment APIs do not include mission data.
                // Preserve the last authoritative port value for other fleets.
                expedition: cached_fleet(cached_fleets, fleet_id)
                    .and_then(|fleet| fleet.expedition.clone()),
            }
        })
        .collect();

    crate::action_log::log(
        "Event",
        "fleet-updated",
        &format!("{} fleets", fleets.len()),
    );
    match app.emit(crate::events::FLEET_UPDATED, &fleets) {
        Ok(_) => info!("fleet-updated event emitted: {} fleets", fleets.len()),
        Err(e) => error!("Failed to emit fleet-updated: {}", e),
    }
    crate::nozaki_timer::sync(app, state, timer_reason);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cached_fleet_keeps_expedition_metadata_for_partial_updates() {
        let fleets = vec![models::FleetSummary {
            id: 2,
            name: "第二艦隊".to_string(),
            ships: Vec::new(),
            expedition: Some(models::ExpeditionInfo {
                mission_id: 5,
                mission_name: "海上護衛任務".to_string(),
                return_time: 1_800_000,
            }),
        }];

        let cached = cached_fleet(&fleets, 2).expect("fleet should be retained");
        assert_eq!(cached.name, "第二艦隊");
        assert_eq!(cached.expedition.as_ref().unwrap().mission_id, 5);
        assert!(cached_fleet(&fleets, 1).is_none());
    }

    #[test]
    fn a_departing_expedition_is_known_before_the_next_port() {
        let summary = |id| models::FleetSummary {
            id,
            name: format!("第{id}艦隊"),
            ships: Vec::new(),
            expedition: None,
        };
        let mut fleets = [summary(1), summary(2), summary(3)];
        fleets[2].expedition = Some(models::ExpeditionInfo {
            mission_id: 37,
            mission_name: String::new(),
            return_time: 1,
        });
        // Shape of the recorded api_get_member/deck after api_req_mission/start.
        let decks: Vec<models::Fleet> = serde_json::from_value(serde_json::json!([
            { "api_id": 1, "api_mission": [0, 0, 0, 0] },
            { "api_id": 2, "api_mission": [1, 24, 1_797_703_041_237_i64, 0] },
            { "api_id": 3, "api_mission": [0, 0, 0, 0] },
        ]))
        .unwrap();

        apply_expeditions(&mut fleets, &decks, &std::collections::HashMap::new());

        let returns: Vec<_> = fleets
            .iter()
            .map(|fleet| fleet.expedition.as_ref().map(|info| info.return_time))
            .collect();
        assert_eq!(returns, [None, Some(1_797_703_041_237), None]);
    }
}

/// The deck list sent right after an expedition departs is the first to carry
/// its return time; the next port response may be minutes away.
pub(super) fn apply_expeditions(
    fleets: &mut [models::FleetSummary],
    decks: &[models::Fleet],
    master_missions: &std::collections::HashMap<i32, models::MissionInfo>,
) {
    for deck in decks {
        if let Some(fleet) = fleets.iter_mut().find(|fleet| fleet.id == deck.api_id) {
            fleet.expedition = parse_expedition(&deck.api_mission, master_missions);
        }
    }
}

/// Parse expedition info from a fleet's api_mission array.
pub(super) fn parse_expedition(
    mission: &[serde_json::Value],
    master_missions: &std::collections::HashMap<i32, models::MissionInfo>,
) -> Option<models::ExpeditionInfo> {
    if mission.len() < 4 {
        return None;
    }

    let mission_type = mission[0].as_i64().unwrap_or(0);
    if mission_type == 0 {
        return None;
    }

    let mission_id = mission[1].as_i64().unwrap_or(0) as i32;
    // api_mission format: [type, mission_id, return_time, ?]
    let return_time = mission[2].as_i64().unwrap_or(0);

    let mission_name = master_missions
        .get(&mission_id)
        .map(|m| m.name.clone())
        .unwrap_or_else(|| {
            warn!("Unknown mission ID: {}", mission_id);
            format!("Mission {}", mission_id)
        });

    Some(models::ExpeditionInfo {
        mission_id,
        mission_name,
        return_time,
    })
}
