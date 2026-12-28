//! Which ships could sink if the player advances now.

use tauri::{AppHandle, Manager};

use crate::api::models;

/// Master `api_type[3]` of 応急修理要員 / 応急修理女神.
const DAMAGE_CONTROL_ICON: i32 = 14;
/// Their master IDs.
const REPAIR_TEAM: i32 = 42;
const REPAIR_GODDESS: i32 = 43;

/// The escort-fleet flagship in a combined fleet cannot sink, so it must not
/// trigger an advance warning even when its HP is at the taiha threshold.
pub(super) fn is_exempt(is_combined: bool, fleet_index: usize, ship_index: usize) -> bool {
    is_combined && fleet_index == 1 && ship_index == 0
}

/// Indices of the fleets on the sortie. A combined fleet always sorties as
/// fleets 1 (main) and 2 (escort).
pub(super) fn sortie_fleets(state: &models::GameStateInner) -> Vec<usize> {
    match state.sortie.battle_logger.active_sortie_ref() {
        Some(sortie) if sortie.is_combined => vec![0, 1],
        Some(sortie) => vec![(sortie.fleet_id as usize).saturating_sub(1)],
        None => Vec::new(),
    }
}

/// Ships of the sortie that could sink in the next battle: 大破, still in the
/// fleet, and without damage control.
pub(super) fn ships_at_risk(state: &models::GameStateInner) -> Vec<String> {
    let fleet_indices = sortie_fleets(state);
    ships_in_fleets(state, &fleet_indices, fleet_indices.len() > 1)
}

pub(super) fn ships_in_fleets(
    state: &models::GameStateInner,
    fleet_indices: &[usize],
    is_combined: bool,
) -> Vec<String> {
    fleet_indices
        .iter()
        .filter_map(|&index| Some((index, state.profile.fleets.get(index)?)))
        .flat_map(|(index, ship_ids)| {
            ship_ids
                .iter()
                .enumerate()
                .filter(move |&(position, _)| !is_exempt(is_combined, index, position))
                .map(|(_, ship_id)| ship_id)
        })
        .filter(|ship_id| !state.sortie.escaped_ship_ids.contains(ship_id))
        .filter_map(|ship_id| state.profile.ships.get(ship_id))
        .filter(|ship| ship.hp > 0 && ship.hp * 4 <= ship.maxhp)
        .filter(|ship| damage_control_of(state, ship).is_empty())
        .map(|ship| ship.name.clone())
        .collect()
}

/// `(slot ID, master ID)` of the damage control a ship carries, in the order
/// the game uses it up: the expansion slot, then the others from the top.
fn damage_control_of(state: &models::GameStateInner, ship: &models::ShipInfo) -> Vec<(i32, i32)> {
    std::iter::once(&ship.slot_ex)
        .chain(&ship.slot)
        .filter_map(|slot_id| Some((*slot_id, state.profile.slotitems.get(slot_id)?.slotitem_id)))
        .filter(|(_, master_id)| {
            state
                .master
                .slotitems
                .get(master_id)
                .is_some_and(|master| master.icon_type == DAMAGE_CONTROL_ICON)
        })
        .collect()
}

/// Ships in the order the battle responses number them.
fn sortie_ships(state: &models::GameStateInner) -> Vec<i32> {
    sortie_fleets(state)
        .into_iter()
        .filter_map(|index| state.profile.fleets.get(index))
        .flatten()
        .copied()
        .collect()
}

/// The flagship that advanced in 大破 with damage control used one item up on
/// the way. The game says so only in the request for the next battle
/// (`api_recovery_type`: 1 = 応急修理要員, 2 = 応急修理女神).
fn use_up_on_advance(state: &mut models::GameStateInner, request_body: &str) {
    let used = match crate::battle_log::form_value(request_body, "api_recovery_type").as_deref() {
        Some("1") => REPAIR_TEAM,
        Some("2") => REPAIR_GODDESS,
        _ => return,
    };
    let Some(flagship) = sortie_ships(state).first().copied() else {
        return;
    };
    let slot = state.profile.ships.get(&flagship).and_then(|ship| {
        damage_control_of(state, ship)
            .into_iter()
            .find(|&(_, master_id)| master_id == used)
    });
    if let Some((slot_id, _)) = slot {
        empty_slots(state, flagship, &[slot_id]);
    }
}

fn empty_slots(state: &mut models::GameStateInner, ship_id: i32, slot_ids: &[i32]) {
    if let Some(ship) = state.profile.ships.get_mut(&ship_id) {
        for slot in ship.slot.iter_mut().chain([&mut ship.slot_ex]) {
            if slot_ids.contains(slot) {
                *slot = -1;
            }
        }
    }
}

/// Tell the battle log what is on board, before a battle starts.
pub(super) fn load_damage_control(state: &mut models::GameStateInner, request_body: &str) {
    use_up_on_advance(state, request_body);
    let on_board = sortie_ships(state)
        .iter()
        .map(|ship_id| {
            state
                .profile
                .ships
                .get(ship_id)
                .map(|ship| damage_control_of(state, ship))
                .unwrap_or_default()
                .into_iter()
                .map(|(_, master_id)| master_id)
                .collect()
        })
        .collect();
    state.sortie.battle_logger.load_damage_control(on_board);
}

/// Take away what the battle used up. The game reports the empty slots only
/// after the choice between advance and retreat.
pub(super) fn use_up_damage_control(state: &mut models::GameStateInner) {
    let ships = sortie_ships(state);
    let left: Vec<usize> = state
        .sortie
        .battle_logger
        .damage_control()
        .iter()
        .map(Vec::len)
        .collect();
    for (ship_id, left) in ships.into_iter().zip(left) {
        let Some(ship) = state.profile.ships.get(&ship_id) else {
            continue;
        };
        let on_board = damage_control_of(state, ship);
        let used: Vec<i32> = on_board
            .iter()
            .take(on_board.len().saturating_sub(left))
            .map(|&(slot_id, _)| slot_id)
            .collect();
        empty_slots(state, ship_id, &used);
    }
}

pub(super) fn alert_enabled(app: &AppHandle) -> bool {
    app.try_state::<crate::AppState>().is_none_or(|state| {
        state
            .prefs
            .taiha_alert_enabled
            .load(std::sync::atomic::Ordering::Relaxed)
    })
}

/// Names for the notices shown before advance / retreat.
pub(in crate::api) fn publish(app: &AppHandle, names: Vec<String>) {
    if let Some(state) = app.try_state::<crate::AppState>() {
        *crate::lock_or_recover(&state.overlay.taiha_ships, "taiha_ships") = names;
    }
    crate::api::battle_info::refresh_taiha_notice(app);
}
