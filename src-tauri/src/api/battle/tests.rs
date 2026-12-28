use super::{
    calculate_provisional_gauge_hp, escape_ship_ids, is_taiha_warning_exempt, taiha,
    taiha_ships_in_fleets,
};
use crate::api::models;
use serde_json::json;
use std::collections::HashSet;

#[test]
fn estimates_destruction_gauge_from_boss_damage() {
    assert_eq!(
        calculate_provisional_gauge_hp(Some(4410), Some(2), 5, 980, 0),
        Some(3430)
    );
    assert_eq!(
        calculate_provisional_gauge_hp(Some(4410), Some(3), 5, 980, 0),
        None,
        "transport gauges must wait for the authoritative API value"
    );
    assert_eq!(
        calculate_provisional_gauge_hp(Some(4410), Some(2), 4, 980, 0),
        None,
        "non-boss battles must not change the gauge"
    );
}

#[test]
fn resolves_retreat_ship_from_recorded_sortie_result() {
    let fleets = vec![
        vec![],
        vec![],
        vec![79689, 101, 138361, 44105, 7310, 8906, 21292],
    ];
    let api_data = json!({
        "api_escape": {
            "api_escape_idx": [4],
            "api_escape_type": 1
        }
    });

    assert_eq!(
        escape_ship_ids(&fleets, &[2], &api_data),
        HashSet::from([44105])
    );
}

#[test]
fn resolves_escape_and_tow_positions_across_combined_fleets() {
    let fleets = vec![vec![11, 12, 13], vec![21, 22, 23]];
    let api_data = json!({
        "api_escape": {
            "api_escape_idx": [2],
            "api_tow_idx": [8]
        }
    });

    assert_eq!(
        escape_ship_ids(&fleets, &[0, 1], &api_data),
        HashSet::from([12, 22])
    );
}

#[test]
fn ignores_missing_and_out_of_range_escape_positions() {
    let fleets = vec![vec![11, 12]];
    let api_data = json!({
        "api_escape": {
            "api_escape_idx": [0, 3]
        }
    });

    assert!(escape_ship_ids(&fleets, &[0], &api_data).is_empty());
    assert!(escape_ship_ids(&fleets, &[0], &json!({})).is_empty());
}

#[test]
fn combined_escort_flagship_is_exempt_from_taiha_warning() {
    assert!(is_taiha_warning_exempt(true, 1, 0));
}

#[test]
fn taiha_warning_still_applies_to_every_other_position() {
    assert!(!is_taiha_warning_exempt(true, 0, 0));
    assert!(!is_taiha_warning_exempt(true, 1, 1));
    assert!(!is_taiha_warning_exempt(false, 1, 0));
}

/// Fleet 1 with one ship per `(name, hp, maxhp, slot id in the expansion slot)`.
fn fleet_state(ships: &[(&str, i32, i32, i32)]) -> models::GameStateInner {
    let mut state = models::GameStateInner::default();
    let mut ids = Vec::new();
    for (index, &(name, hp, maxhp, slot_ex)) in ships.iter().enumerate() {
        let id = index as i32 + 1;
        ids.push(id);
        state.profile.ships.insert(
            id,
            models::ShipInfo {
                name: name.to_string(),
                hp,
                maxhp,
                slot_ex,
                ..Default::default()
            },
        );
    }
    state.profile.fleets = vec![ids];
    // Slot id 50 holds 応急修理要員, 51 a gun, 52 応急修理女神.
    for (slot, master, icon) in [(50, 42, 14), (51, 1, 1), (52, 43, 14)] {
        state.profile.slotitems.insert(
            slot,
            models::PlayerSlotItem {
                item_id: slot,
                slotitem_id: master,
                level: 0,
                alv: None,
                locked: false,
            },
        );
        state.master.slotitems.insert(
            master,
            models::MasterSlotItemInfo {
                name: String::new(),
                item_type: 0,
                icon_type: icon,
                firepower: 0,
                torpedo: 0,
                bombing: 0,
                aa: 0,
                asw: 0,
                los: 0,
            },
        );
    }
    state
}

#[test]
fn taiha_is_a_quarter_of_max_hp_or_less() {
    let state = fleet_state(&[
        ("quarter", 8, 32, 0),
        ("above", 9, 32, 0),
        // 7/31 is below a quarter, 8/31 above it.
        ("odd below", 7, 31, 0),
        ("odd above", 8, 31, 0),
        ("sunk", 0, 32, 0),
        ("full", 32, 32, 0),
    ]);
    assert_eq!(
        taiha_ships_in_fleets(&state, &[0], false),
        ["quarter", "odd below"]
    );
}

#[test]
fn damage_control_and_retreat_remove_the_risk() {
    let mut state = fleet_state(&[
        ("damecon", 1, 32, 50),
        ("gun", 1, 32, 51),
        ("retreated", 1, 32, 0),
        ("unknown item", 1, 32, 999),
    ]);
    state.sortie.escaped_ship_ids.insert(3);
    assert_eq!(
        taiha_ships_in_fleets(&state, &[0], false),
        ["gun", "unknown item"]
    );
    // A fleet that does not exist, and no fleet at all.
    assert!(taiha_ships_in_fleets(&state, &[3], false).is_empty());
    assert!(taiha_ships_in_fleets(&state, &[], false).is_empty());
}

#[test]
fn combined_fleets_report_both_fleets_except_the_escort_flagship() {
    let mut state = fleet_state(&[
        ("main flagship", 8, 32, 0),
        ("main second", 32, 32, 0),
        ("escort flagship", 1, 32, 0),
        ("escort second", 1, 32, 0),
    ]);
    state.profile.fleets = vec![vec![1, 2], vec![3, 4]];
    assert_eq!(
        taiha_ships_in_fleets(&state, &[0, 1], true),
        ["main flagship", "escort second"]
    );
    // Fleet 2 sailing alone: its flagship is an ordinary ship.
    assert_eq!(
        taiha_ships_in_fleets(&state, &[1], false),
        ["escort flagship", "escort second"]
    );
}

/// A response of the day or night battle, reduced to the HP of fleet 1.
fn hp_response(now: &[i32], max: &[i32], torpedo_damage: &[i32]) -> serde_json::Value {
    serde_json::json!({
        "api_data": {
            "api_f_nowhps": now,
            "api_f_maxhps": max,
            "api_raigeki": { "api_fdam": torpedo_damage, "api_edam": [0] },
        }
    })
}

fn start_sortie(state: &mut models::GameStateInner, deck_id: i32, combined_flag: i32) {
    let start = serde_json::json!({ "api_data": { "api_no": 1 } });
    state.sortie.battle_logger.on_sortie_start(
        &start,
        &format!("api_maparea_id=1&api_mapinfo_no=1&api_deck_id={deck_id}"),
        &state.profile.fleets,
        &state.profile.ships,
        &state.profile.slotitems,
        combined_flag,
        &Default::default(),
    );
}

fn api_data<T: serde::de::DeserializeOwned>(json: &serde_json::Value) -> T {
    serde_json::from_value(json["api_data"].clone()).expect("response")
}

/// Fight with one ship for each kind of damage control and name those at risk.
fn at_risk_after(day: &[i32], night: Option<(&[i32], &[i32])>) -> Vec<String> {
    let mut state = fleet_state(&[
        ("saved by 要員", 30, 30, 50),
        ("restored by 女神", 30, 30, 52),
        ("another in reserve", 30, 30, 50),
        ("unhurt with 要員", 30, 30, 50),
        ("lost", 30, 30, 0),
    ]);
    if let Some(ship) = state.profile.ships.get_mut(&3) {
        ship.slot = vec![53, -1];
    }
    let reserve = state.profile.slotitems[&50].clone();
    state.profile.slotitems.insert(53, reserve);
    start_sortie(&mut state, 1, 0);

    let max = [30; 5];
    taiha::load_damage_control(&mut state, "");
    let logger = &mut state.sortie.battle_logger;
    let response = hp_response(&max, &max, day);
    logger.on_battle(&api_data(&response), &response);
    if let Some((now, damage)) = night {
        let response = hp_response(now, &max, damage);
        logger.on_midnight_battle(&api_data(&response), &response);
    }
    let result = json!({ "api_data": { "api_win_rank": "S" } });
    logger.on_battle_result(&api_data(&result), &result, &Default::default());

    let left: Vec<i32> = logger
        .active_sortie_ref()
        .and_then(|sortie| sortie.nodes.last()?.battle.as_ref())
        .expect("battle detail")
        .friendly_hp
        .iter()
        .map(|hp| hp.after)
        .collect();
    for (id, hp) in (1..).zip(left) {
        if let Some(ship) = state.profile.ships.get_mut(&id) {
            ship.hp = hp;
        }
    }
    taiha::use_up_damage_control(&mut state);
    taiha::ships_at_risk(&state)
}

/// Damage control that was used leaves nothing for the next battle, although
/// the game still lists the item until the player has chosen to advance.
#[test]
fn used_up_damage_control_no_longer_protects() {
    let sunk_once = [30, 30, 30, 0, 30];
    assert_eq!(at_risk_after(&sunk_once, None), ["saved by 要員"]);
    // The night starts from the HP the items restored, and hits again.
    assert_eq!(
        at_risk_after(&sunk_once, Some((&[6, 30, 6, 30, 0], &[1, 25, 1, 25, 0]))),
        ["saved by 要員", "restored by 女神"]
    );
}

/// Fleets 1 and 2 stay combined while another fleet sorties.
#[test]
fn a_lone_fleet_beside_a_combined_fleet_is_judged_by_its_own_ships() {
    let mut state = fleet_state(&[("fleet 1", 1, 32, 0), ("fleet 3", 1, 32, 0)]);
    state.profile.fleets = vec![vec![1], vec![], vec![2]];
    start_sortie(&mut state, 3, 1);
    assert_eq!(taiha::ships_at_risk(&state), ["fleet 3"]);
    start_sortie(&mut state, 1, 1);
    assert_eq!(taiha::ships_at_risk(&state), ["fleet 1"]);
}

/// 5 of 400 reference battles have an enemy that cannot be attacked.
#[test]
fn an_enemy_without_hp_does_not_hide_the_battle() {
    let mut state = fleet_state(&[("damaged", 32, 32, 0)]);
    start_sortie(&mut state, 1, 0);
    let mut response = hp_response(&[32], &[32], &[30]);
    response["api_data"]["api_e_nowhps"] = json!([50, "N/A"]);
    response["api_data"]["api_e_maxhps"] = json!([50, "N/A"]);
    let logger = &mut state.sortie.battle_logger;
    logger.on_battle(&api_data(&response), &response);
    let result = json!({ "api_data": { "api_win_rank": "S" } });
    logger.on_battle_result(&api_data(&result), &result, &Default::default());

    let node = logger
        .active_sortie_ref()
        .and_then(|sortie| sortie.nodes.last());
    let detail = node
        .and_then(|node| node.battle.as_ref())
        .expect("battle detail");
    assert_eq!(detail.friendly_hp[0].after, 2);
    let enemy: Vec<_> = detail
        .enemy_hp
        .iter()
        .map(|hp| (hp.before, hp.max))
        .collect();
    assert_eq!(enemy, [(50, 50), (0, 0)]);
}

#[test]
fn damage_control_used_to_advance_is_taken_from_the_flagship() {
    let on_board = |request: &str| {
        let mut state = fleet_state(&[("flagship", 30, 30, 50), ("second", 30, 30, 50)]);
        if let Some(ship) = state.profile.ships.get_mut(&1) {
            ship.slot = vec![51, 52];
        }
        start_sortie(&mut state, 1, 0);
        taiha::load_damage_control(&mut state, request);
        state.sortie.battle_logger.damage_control().to_vec()
    };
    assert_eq!(on_board("api_recovery_type=0"), [vec![42, 43], vec![42]]);
    assert_eq!(on_board("api_recovery_type=1"), [vec![43], vec![42]]);
    assert_eq!(on_board("api_recovery_type=2"), [vec![42], vec![42]]);
}
