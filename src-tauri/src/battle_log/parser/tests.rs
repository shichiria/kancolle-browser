use super::*;
use serde_json::{json, Value};
use std::path::Path;

fn after(api_data: &Value) -> Vec<i32> {
    FriendlyHp::read(api_data)
        .after(api_data, &[])
        .0
        .into_iter()
        .map(|(left, _)| left)
        .collect()
}

#[test]
fn both_strikes_of_an_air_battle_reach_the_hp() {
    let strike = |friendly: i32, enemy: i32| json!({ "api_stage3": { "api_fdam": [friendly, 0], "api_edam": [enemy, 0] } });
    let both = json!({
        "api_f_nowhps": [32, 30],
        "api_f_maxhps": [32, 30],
        "api_kouku": strike(5, 7),
        "api_kouku2": strike(20, 30),
    });
    assert_eq!(after(&both), [7, 30]);
    assert_eq!(calculate_enemy_hp_after(&[40, 30], &both), [3, 30]);

    // Every other battle has no second strike.
    let single = json!({
        "api_f_nowhps": [32, 30],
        "api_f_maxhps": [32, 30],
        "api_kouku": strike(5, 7),
        "api_kouku2": null,
    });
    assert_eq!(after(&single), [27, 30]);
}

#[test]
fn escort_ships_of_a_combined_fleet_take_damage() {
    let battle = json!({
        // Four ships in the main fleet: the escort is still numbered from 6.
        "api_f_nowhps": [50, 50, 50, 50],
        "api_f_maxhps": [60, 60, 60, 60],
        "api_f_nowhps_combined": [40, 40],
        "api_f_maxhps_combined": [45, 45],
        "api_kouku": {
            "api_stage3": { "api_fdam": [1, 0, 0, 0, 0, 0] },
            "api_stage3_combined": { "api_fdam": [0, 2.1, 0, 0, 0, 0] },
        },
        "api_raigeki": { "api_fdam": [0, 3, 0, 0, 0, 0, 4, 0, 0, 0, 0, 0] },
        "api_hougeki1": {
            "api_at_eflag": [1, 0, 1],
            // The player's own attack on enemy 7 must not hurt escort ship 7.
            "api_df_list": [[7, 7], [7], [3]],
            "api_damage": [[10, -1], [99], [60]],
        },
    });
    assert_eq!(after(&battle), [49, 47, 50, 0, 36, 28]);
    assert_eq!(FriendlyHp::read(&battle).before().len(), 6);
}

/// HP and damage control after shelling by the enemy, one attack per entry.
fn after_attacks(start: i32, items: &[i32], attacks: &[(i32, i32)]) -> (i32, Vec<i32>) {
    let battle = json!({
        "api_f_nowhps": [start],
        "api_f_maxhps": [33],
        "api_hougeki1": {
            "api_at_eflag": vec![1; attacks.len()],
            "api_df_list": vec![vec![0, 0]; attacks.len()],
            "api_damage": attacks.iter().map(|&(first, second)| vec![first, second]).collect::<Vec<_>>(),
        },
    });
    let (hp, left) = FriendlyHp::read(&battle).after(&battle, &[items.to_vec()]);
    (hp[0].0, left[0].clone())
}

/// `ShipModel.useRepairItem` and `causeDamage` of the game client.
#[test]
fn damage_control_works_once_for_each_attack_that_sinks_the_ship() {
    const TEAM: i32 = 42;
    const GODDESS: i32 = 43;
    // Not needed, or not on board.
    assert_eq!(after_attacks(33, &[TEAM], &[(32, 0)]), (1, vec![TEAM]));
    assert_eq!(after_attacks(33, &[], &[(33, 0)]), (0, vec![]));
    // A fifth, rounded down; the second hit of the same attack is lost.
    assert_eq!(after_attacks(33, &[TEAM], &[(33, 40)]), (6, vec![]));
    assert_eq!(after_attacks(33, &[GODDESS], &[(33, 40)]), (33, vec![]));
    // Attacked again after being saved.
    assert_eq!(
        after_attacks(33, &[GODDESS], &[(50, 0), (20, 8)]),
        (5, vec![])
    );
    assert_eq!(after_attacks(33, &[TEAM], &[(50, 0), (6, 0)]), (0, vec![]));
    assert_eq!(
        after_attacks(33, &[TEAM, GODDESS], &[(50, 0), (6, 0), (1, 0)]),
        (32, vec![])
    );
    // A ship that was lost before does not come back.
    assert_eq!(after_attacks(0, &[TEAM], &[(1, 0)]), (0, vec![TEAM]));
}

#[test]
fn damage_control_of_the_escort_fleet_is_found_behind_a_short_main_fleet() {
    let battle = json!({
        "api_f_nowhps": [50, 50, 50, 50],
        "api_f_maxhps": [50, 50, 50, 50],
        "api_f_nowhps_combined": [40, 40],
        "api_f_maxhps_combined": [40, 40],
        "api_raigeki": { "api_fdam": [0, 0, 0, 0, 0, 0, 0, 45, 0, 0, 0, 0] },
    });
    let on_board = [vec![], vec![], vec![], vec![42], vec![42], vec![42]];
    let (hp, left) = FriendlyHp::read(&battle).after(&battle, &on_board);
    assert_eq!(hp[5], (8, 40));
    assert_eq!(left, [vec![], vec![], vec![], vec![42], vec![42], vec![]]);
}

#[test]
fn a_single_fleet_of_seven_has_no_escort() {
    let battle = json!({
        "api_f_nowhps": [9, 9, 9, 9, 9, 9, 9],
        "api_f_maxhps": [9, 9, 9, 9, 9, 9, 9],
        "api_hougeki": { "api_at_eflag": [1], "api_df_list": [[6]], "api_damage": [[4]] },
    });
    assert_eq!(after(&battle), [9, 9, 9, 9, 9, 9, 5]);
    assert!(after(&json!({})).is_empty());
}

/// `(endpoint, api_data)` in the order the game sent them.
type Exchange = (String, Value);

fn player_recordings() -> Vec<Vec<Exchange>> {
    let dir = dirs::data_local_dir()
        .unwrap()
        .join("com.eo.kancolle-browser/sync/raw_api");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path.to_string_lossy();
            ["battle.json", "battleresult", "ship_deck", "port_port"]
                .iter()
                .any(|part| name.contains(part))
                && !name.contains("practice")
        })
        .collect();
    files.sort();
    let exchanges = files
        .iter()
        .filter_map(|path| serde_json::from_slice::<Value>(&std::fs::read(path).ok()?).ok())
        .map(|entry| {
            (
                entry["endpoint"].as_str().unwrap_or_default().to_string(),
                entry["response_body"]["api_data"].clone(),
            )
        })
        .collect();
    vec![exchanges]
}

fn reference_recordings() -> Vec<Vec<Exchange>> {
    fn visit(dir: &Path, found: &mut Vec<std::path::PathBuf>) {
        for path in std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
        {
            if path.is_dir() {
                visit(&path, found);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "json")
            {
                found.push(path);
            }
        }
    }
    let mut files = Vec::new();
    visit(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../REF/ElectronicObserver/ElectronicObserverCoreTests"),
        &mut files,
    );
    files
        .iter()
        .filter_map(|path| std::fs::read_to_string(path).ok())
        .filter_map(|text| serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')).ok())
        .flat_map(|records| records.as_array().cloned().unwrap_or_default())
        .filter_map(|record| record.get("ApiFiles")?.as_array().cloned())
        .map(|files| {
            files
                .iter()
                .filter(|file| file["ApiFileType"] == 1)
                .filter_map(|file| {
                    let content: Value = serde_json::from_str(
                        file["Content"].as_str()?.trim_start_matches("svdata="),
                    )
                    .ok()?;
                    Some((
                        format!("/kcsapi/{}", file["Name"].as_str()?),
                        content["api_data"].clone(),
                    ))
                })
                .collect()
        })
        .collect()
}

/// Compare the HP computed from each battle with the HP the game reported next.
/// Returns `(ships compared, escort ships among them, mismatches)`.
fn compare(recordings: &[Vec<Exchange>]) -> (usize, usize, Vec<String>) {
    // A ship brought to 0 may have been saved by damage control.
    let saved = |(left, max): (i32, i32), now: i32| left == 0 && (now == max || now == max / 5);
    let (mut ships, mut escorts, mut wrong) = (0, 0, Vec::new());
    for (sortie, exchanges) in recordings.iter().enumerate() {
        let mut computed: Option<(usize, Vec<(i32, i32)>)> = None;
        for (endpoint, data) in exchanges {
            if endpoint.contains("battle") && data.get("api_f_nowhps").is_some() {
                if let Err(error) = serde_json::from_value::<
                    crate::api::dto::battle::ApiBattleResponse,
                >(data.clone())
                {
                    wrong.push(format!("sortie {sortie} {endpoint}: unreadable, {error}"));
                }
                let friendly = FriendlyHp::read(data);
                // The night battle starts from the HP left by the day battle.
                if let Some((_, day)) = computed.take().filter(|_| endpoint.contains("midnight")) {
                    let before = friendly.before();
                    let explained = day.len() == before.len()
                        && day
                            .iter()
                            .zip(&before)
                            .all(|(&day, &(now, _))| day.0 == now || saved(day, now));
                    if !explained {
                        wrong.push(format!("sortie {sortie} {endpoint}: {day:?} != {before:?}"));
                    }
                }
                computed = Some((friendly.main.len(), friendly.after(data, &[]).0));
                continue;
            }
            let (ship_key, deck_key) = match endpoint.rsplit('/').next() {
                Some("ship_deck") => ("api_ship_data", "api_deck_data"),
                Some("port") => ("api_ship", "api_deck_port"),
                _ => continue,
            };
            let Some((main_count, hp)) = computed.take() else {
                continue;
            };
            let reported: std::collections::HashMap<i64, (i32, i32)> = data[ship_key]
                .as_array()
                .into_iter()
                .flatten()
                .map(|ship| {
                    let number = |key: &str| ship[key].as_i64().unwrap_or(0);
                    (
                        number("api_id"),
                        (number("api_nowhp") as i32, number("api_maxhp") as i32),
                    )
                })
                .collect();
            let decks = data[deck_key].as_array().cloned().unwrap_or_default();
            // A lone fleet may be any of the four; find it by its maximum HP.
            let candidates = decks.iter().map(|deck| {
                let combined = hp.len() > main_count;
                let mut ids: Vec<i64> = deck["api_ship"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|id| id.as_i64())
                    .filter(|&id| id > 0)
                    .collect();
                if combined {
                    ids.extend(
                        decks
                            .get(1)
                            .and_then(|deck| deck["api_ship"].as_array())
                            .into_iter()
                            .flatten()
                            .filter_map(|id| id.as_i64())
                            .filter(|&id| id > 0),
                    );
                }
                ids.iter()
                    .filter_map(|id| reported.get(id).copied())
                    .collect::<Vec<_>>()
            });
            let maximums =
                |list: &[(i32, i32)]| list.iter().map(|&(_, max)| max).collect::<Vec<_>>();
            let Some(actual) = candidates
                .into_iter()
                .find(|candidate| maximums(candidate) == maximums(&hp))
            else {
                // Recordings put together from several sorties.
                println!("sortie {sortie} {endpoint}: not compared, no fleet with these ships");
                continue;
            };
            ships += hp.len();
            escorts += hp.len() - main_count;
            let explained = actual
                .iter()
                .zip(&hp)
                .all(|(&(now, _), &computed)| computed.0 == now || saved(computed, now));
            if !explained {
                wrong.push(format!("sortie {sortie} {endpoint}: {hp:?} != {actual:?}"));
            }
        }
    }
    (ships, escorts, wrong)
}

#[test]
#[ignore = "needs the player's recorded battles"]
fn computed_hp_matches_the_players_recorded_sorties() {
    let (ships, _, wrong) = compare(&player_recordings());
    eprintln!("{ships} ships compared, {} mismatches", wrong.len());
    assert!(ships > 0 && wrong.is_empty(), "{wrong:#?}");
}

#[test]
#[ignore = "needs REF/ElectronicObserver"]
fn computed_hp_matches_recorded_combined_fleets() {
    let (ships, escorts, wrong) = compare(&reference_recordings());
    eprintln!(
        "{ships} ships compared ({escorts} escorts), {} mismatches",
        wrong.len()
    );
    assert!(escorts > 0 && wrong.is_empty(), "{wrong:#?}");
}
