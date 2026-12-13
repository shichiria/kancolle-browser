//! Reconstruct the original normal-slot picker from owned instance IDs.
//! Catalog tables are exported from the version-pinned, isolated client.
use crate::api::models::GameStateInner;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Default)]
pub struct Inventory {
    unset: Option<HashMap<i32, Vec<i32>>>,
    pending_ship_refresh: bool,
}

pub(crate) fn assigned(game: &GameStateInner) -> HashSet<i32> {
    game.profile
        .ships
        .values()
        .flat_map(|s| s.slot.iter().chain(std::iter::once(&s.slot_ex)))
        .copied()
        .filter(|id| *id > 0)
        .collect()
}

/// Forget the unset list after a response that could not be inspected.
pub(crate) fn distrust(game: &mut GameStateInner) {
    game.equipment_inventory.unset = None;
}

/// Called in the same ordered API consumer/lock as the normal state update.
pub(crate) fn observe_api(
    game: &mut GameStateInner,
    before: &HashSet<i32>,
    endpoint: &str,
    json: &serde_json::Value,
) {
    let endpoint = endpoint
        .strip_prefix("/kcsapi/")
        .unwrap_or(endpoint.trim_start_matches('/'));
    if json["api_result"].as_i64() != Some(1) {
        return;
    }
    if matches!(
        endpoint,
        "api_req_kaisou/slotset"
            | "api_req_kaisou/slotset_ex"
            | "api_req_kaisou/unsetslot_all"
            | "api_req_kaisou/preset_slot_select"
    ) {
        // These responses acknowledge only; Ship3 carries the updated slots.
        game.equipment_inventory.pending_ship_refresh = true;
        return;
    }
    let completing_change = game.equipment_inventory.pending_ship_refresh
        && matches!(
            endpoint,
            "api_get_member/ship3"
                | "api_get_member/ship2"
                | "api_get_member/ship_deck"
                | "api_port/port"
        );
    if completing_change {
        game.equipment_inventory.pending_ship_refresh = false;
    }
    let data = &json["api_data"];
    let by_type = |v: &&serde_json::Value| {
        v.as_object()
            .is_some_and(|m| m.keys().any(|k| k.starts_with("api_slottype")))
    };
    // The client replaces its whole unset list from each of these fields
    // (ship3 carries it as api_slot_data).
    let full = if endpoint.ends_with("/unsetslot") {
        Some(data)
    } else {
        data.get("api_unsetslot")
            .or_else(|| data.get("api_unset_list").filter(by_type))
            .or_else(|| data.get("api_slot_data").filter(by_type))
    };
    if let Some(full) = full {
        let Some(map) = full.as_object() else {
            game.equipment_inventory.unset = None;
            return;
        };
        let mut result = HashMap::new();
        for (key, value) in map {
            let Some(kind) = key
                .strip_prefix("api_slottype")
                .and_then(|s| s.parse::<i32>().ok())
            else {
                continue;
            };
            if value.as_i64() == Some(-1) {
                result.insert(kind, vec![]);
                continue;
            }
            let Some(ids) = value.as_array().and_then(|a| {
                a.iter()
                    .map(|v| {
                        v.as_i64()
                            .and_then(|n| i32::try_from(n).ok())
                            .filter(|n| *n > 0)
                    })
                    .collect::<Option<Vec<_>>>()
            }) else {
                game.equipment_inventory.unset = None;
                return;
            };
            result.insert(kind, ids);
        }
        game.equipment_inventory.unset = (!result.is_empty()).then_some(result);
        return;
    }
    // Ship equipment changes are reflected by owned IDs, not by equipment names.
    let after = assigned(game);
    // Scrapping or feeding ships with their equipment destroyed leaves the
    // unset list untouched (the client only deletes the item models).
    let consumed_ships = matches!(
        endpoint,
        "api_req_kaisou/powerup" | "api_req_kousyou/destroyship"
    );
    if !before.is_subset(&after)
        && !completing_change
        && !consumed_ships
        && !endpoint.starts_with("api_req_kaisou/")
        && !endpoint.ends_with("/slot_preset_select")
        && data.get("api_unset_list").is_none()
    {
        // For example, disappearance after battle may mean a consumed item,
        // not an item returned to inventory. Do not invent an unset entry.
        game.equipment_inventory.unset = None;
        return;
    }
    if game.equipment_inventory.unset.is_none() {
        return;
    }
    // Equipment that left a ship returns to the unset list. An item that cannot
    // be resolved must not be dropped silently: that would shift later rows.
    let mut returned = vec![];
    for id in before.difference(&after) {
        let kind = game
            .profile
            .slotitems
            .get(id)
            .map(|item| game.master.slotitems.get(&item.slotitem_id));
        match kind {
            Some(Some(master)) => returned.push((master.item_type, *id)),
            // Destroyed together with its scrapped or consumed ship.
            None if consumed_ships => {}
            _ => {
                game.equipment_inventory.unset = None;
                return;
            }
        }
    }
    // api_unset_list (kaisou) and port's api_plane_info.api_unset_slot replace
    // one equipment type each, exactly as the client's updateUnsetData does.
    let mut replaced = vec![];
    let partial = data
        .get("api_unset_list")
        .or_else(|| {
            data.get("api_plane_info")
                .and_then(|p| p.get("api_unset_slot"))
        })
        .filter(|v| !v.is_null());
    if let Some(partial) = partial {
        let updates: Vec<_> = partial
            .as_array()
            .map(|a| a.iter().collect())
            .unwrap_or_else(|| vec![partial]);
        for update in updates {
            let kind = update["api_type3No"]
                .as_i64()
                .and_then(|n| i32::try_from(n).ok());
            let ids = update["api_slot_list"].as_array().and_then(|values| {
                values
                    .iter()
                    .map(|v| {
                        v.as_i64()
                            .and_then(|n| i32::try_from(n).ok())
                            .filter(|n| *n > 0)
                    })
                    .collect::<Option<Vec<_>>>()
            });
            let (Some(kind), Some(ids)) = (kind, ids) else {
                game.equipment_inventory.unset = None;
                return;
            };
            replaced.push((kind, ids));
        }
    }
    let Some(unset) = &mut game.equipment_inventory.unset else {
        return;
    };
    for ids in unset.values_mut() {
        ids.retain(|id| !after.contains(id));
    }
    for (kind, id) in returned {
        let ids = unset.entry(kind).or_default();
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    for (kind, ids) in replaced {
        unset.insert(kind, ids);
    }
    // Unknown inventory/base mutations must not silently shift every later row.
    if endpoint.starts_with("api_req_air_corps/")
        || (endpoint.starts_with("api_req_kousyou/") && endpoint != "api_req_kousyou/destroyship")
        || endpoint.ends_with("/getship")
        || endpoint.ends_with("/remodeling")
    {
        game.equipment_inventory.unset = None;
    }
}

#[derive(Debug, Deserialize, Default)]
pub(crate) struct Catalog {
    pub items: HashMap<i32, Item>,
    pub ships: HashMap<i32, Eligibility>,
    pub filters: Vec<Filter>,
    pub set_mode: i32,
    pub unset_mode: i32,
    pub set_types: Vec<i32>,
}
#[derive(Debug, Deserialize)]
pub(crate) struct Item {
    pub kind: i32,
    pub sort: i32,
    pub filter: i32,
    pub equip: i32,
}
#[derive(Debug, Deserialize)]
pub(crate) struct Eligibility {
    pub types: Vec<i32>,
    pub items: Vec<i32>,
    pub exclusions: Vec<Vec<i32>>,
}
#[derive(Debug, Deserialize)]
pub(crate) struct Filter {
    pub filter: i32,
    pub detail: i32,
    pub items: Vec<i32>,
    pub level: Option<i32>,
    pub sort: i32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Selection {
    pub mode: i32,
    pub filter: i32,
    pub detail: i32,
    pub page: usize,
}

pub(crate) fn list(
    game: &GameStateInner,
    catalog: &Catalog,
    ship: i32,
    slot: usize,
    selection: &Selection,
) -> Option<Vec<i32>> {
    if game.equipment_inventory.pending_ship_refresh {
        return None;
    }
    let target = game.profile.ships.get(&ship)?;
    if slot >= target.slot.len() {
        return None;
    }
    let eligibility = catalog.ships.get(&target.ship_id)?;
    let exclusions = eligibility.exclusions.get(slot)?;
    let filter = catalog
        .filters
        .iter()
        .find(|f| f.filter == selection.filter && f.detail == selection.detail)?;
    let used = assigned(game);
    let own = target
        .slot
        .iter()
        .chain(std::iter::once(&target.slot_ex))
        .copied()
        .collect::<HashSet<_>>();
    let set = selection.mode == catalog.set_mode;
    let mut source = if set {
        used.into_iter()
            .filter(|id| !own.contains(id))
            .collect::<Vec<_>>()
    } else if selection.mode == catalog.unset_mode {
        let unset = game
            .equipment_inventory
            .unset
            .as_ref()?
            .values()
            .flatten()
            .copied()
            .collect::<Vec<_>>();
        // An item cannot be both unset and on a ship: the two sources disagree.
        if unset.iter().any(|id| used.contains(id)) {
            return None;
        }
        unset
    } else {
        return None;
    };
    source.sort_unstable();
    if source.windows(2).any(|w| w[0] == w[1]) {
        return None;
    }
    let mut items = vec![];
    for id in source {
        let owned = game.profile.slotitems.get(&id)?;
        let item = catalog.items.get(&owned.slotitem_id)?;
        if set && !catalog.set_types.contains(&item.sort) {
            continue;
        }
        let allowed = eligibility.items.contains(&owned.slotitem_id);
        let normal = allowed
            && if set {
                !exclusions.contains(&item.kind)
            } else {
                eligibility.types.contains(&item.equip) && !exclusions.contains(&item.equip)
            };
        let land = !set && selection.filter == 12 && [47, 48, 49, 53, 91].contains(&item.equip);
        if selection.filter != 16 && !normal && !land {
            continue;
        }
        if let Some(level) = filter.level {
            if owned.level != level {
                continue;
            }
        } else if !filter.items.contains(&owned.slotitem_id) {
            continue;
        }
        items.push((owned, item));
    }
    items.sort_by(|(a, am), (b, bm)| {
        let night = if filter.sort == 3 {
            (bm.filter == 85).cmp(&(am.filter == 85))
        } else {
            std::cmp::Ordering::Equal
        };
        night
            .then_with(|| am.sort.cmp(&bm.sort))
            .then_with(|| a.slotitem_id.cmp(&b.slotitem_id))
            .then_with(|| match filter.sort {
                1 => b.level.cmp(&a.level),
                2 => a.level.cmp(&b.level),
                _ => std::cmp::Ordering::Equal,
            })
            .then_with(|| a.item_id.cmp(&b.item_id))
    });
    Some(items.into_iter().map(|(e, _)| e.item_id).collect())
}

pub(crate) fn rows(
    game: &GameStateInner,
    catalog: &Catalog,
    ship: i32,
    slot: usize,
    selection: &Selection,
) -> Option<Vec<i32>> {
    let items = list(game, catalog, ship, slot, selection)?;
    let start = selection.page.checked_mul(10)?;
    if start >= items.len() && !(start == 0 && items.is_empty()) {
        return None;
    }
    Some(items.into_iter().skip(start).take(10).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{MasterSlotItemInfo, PlayerSlotItem, ShipInfo};
    fn fixture() -> (GameStateInner, Catalog, Selection) {
        let mut game = GameStateInner::default();
        let ship = ShipInfo {
            ship_id: 100,
            name: "same name".into(),
            stype: 2,
            sort_id: 1,
            lv: 99,
            hp: 10,
            maxhp: 10,
            cond: 49,
            ndock_time: 0,
            fuel: 0,
            bull: 0,
            firepower: 0,
            torpedo: 0,
            aa: 0,
            armor: 0,
            asw: 0,
            evasion: 0,
            los: 0,
            luck: 0,
            locked: true,
            slot: vec![1, -1],
            slot_ex: 2,
            slot_num: 2,
            soku: 10,
            sally_area: 0,
        };
        game.profile.ships.insert(10, ship.clone());
        game.profile.ships.insert(
            20,
            ShipInfo {
                slot: vec![3],
                slot_ex: 4,
                ..ship
            },
        );
        for id in 1..=25 {
            game.profile.slotitems.insert(
                id,
                PlayerSlotItem {
                    item_id: id,
                    slotitem_id: 1,
                    level: id % 3,
                    alv: Some(id % 8),
                    locked: id % 2 == 0,
                },
            );
        }
        game.master.slotitems.insert(
            1,
            MasterSlotItemInfo {
                name: "long identical visible prefix".into(),
                item_type: 1,
                icon_type: 1,
                firepower: 0,
                torpedo: 0,
                bombing: 0,
                aa: 0,
                asw: 0,
                los: 0,
            },
        );
        game.equipment_inventory.unset = Some(HashMap::from([(1, (5..=24).collect())])); // 25 belongs to neither ship nor unset (e.g. unavailable).
        let catalog = serde_json::from_value(serde_json::json!({
            "items":{"1":{"kind":1,"sort":1,"filter":1,"equip":1}},
            "ships":{"100":{"types":[1],"items":[1],"exclusions":[[],[1]]}},
            "filters":[{"filter":0,"detail":0,"items":[1],"level":null,"sort":0},
                {"filter":15,"detail":0,"items":[1],"level":null,"sort":1},
                {"filter":15,"detail":151,"items":[1],"level":null,"sort":2},
                {"filter":15,"detail":152,"items":[],"level":0,"sort":0},
                {"filter":16,"detail":0,"items":[1],"level":null,"sort":0}],
            "set_mode":1,"unset_mode":0,"set_types":[1]
        }))
        .unwrap();
        (
            game,
            catalog,
            Selection {
                mode: 0,
                filter: 0,
                detail: 0,
                page: 0,
            },
        )
    }
    #[test]
    fn owned_ids_not_names_levels_proficiency_or_lock_determine_rows() {
        let (game, catalog, mut selection) = fixture();
        assert_eq!(
            rows(&game, &catalog, 10, 0, &selection).unwrap(),
            (5..=14).collect::<Vec<_>>()
        );
        selection.page = 1;
        assert_eq!(
            rows(&game, &catalog, 10, 0, &selection).unwrap(),
            (15..=24).collect::<Vec<_>>()
        );
        selection.page = 0;
        selection.filter = 15;
        let desc = list(&game, &catalog, 10, 0, &selection).unwrap();
        assert_eq!(&desc[..7], &[5, 8, 11, 14, 17, 20, 23]);
        selection.detail = 151;
        let asc = list(&game, &catalog, 10, 0, &selection).unwrap();
        assert_eq!(&asc[..7], &[6, 9, 12, 15, 18, 21, 24]);
        selection.detail = 152;
        assert_eq!(
            list(&game, &catalog, 10, 0, &selection).unwrap(),
            [6, 9, 12, 15, 18, 21, 24]
        );
        selection.mode = 1;
        selection.filter = 0;
        selection.detail = 0;
        assert_eq!(list(&game, &catalog, 10, 0, &selection).unwrap(), [3, 4]);
        assert!(list(&game, &catalog, 10, 1, &selection).unwrap().is_empty());
        selection.filter = 16;
        assert_eq!(list(&game, &catalog, 10, 1, &selection).unwrap(), [3, 4]);
    }
    #[test]
    fn passive_inventory_updates_and_unknown_mutations_fail_closed() {
        let (mut game, catalog, selection) = fixture();
        let before = assigned(&game);
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_req_kaisou/slotset",
            &serde_json::json!({"api_result":1,"api_data":{}}),
        );
        assert!(list(&game, &catalog, 10, 0, &selection).is_none());
        game.profile.ships.get_mut(&10).unwrap().slot[0] = 5;
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_get_member/ship3",
            &serde_json::json!({"api_result":1,"api_data":{}}),
        );
        let ids = list(&game, &catalog, 10, 0, &selection).unwrap();
        assert!(ids.contains(&1));
        assert!(!ids.contains(&5));
        assert!(!ids.contains(&25));
        observe_api(
            &mut game,
            &assigned(&GameStateInner::default()),
            "/kcsapi/api_req_air_corps/set_plane",
            &serde_json::json!({"api_result":1,"api_data":{}}),
        );
        assert!(list(&game, &catalog, 10, 0, &selection).is_none());
        observe_api(
            &mut game,
            &Default::default(),
            "api_get_member/unsetslot",
            &serde_json::json!({"api_result":1,"api_data":{"api_slottype1":[6,7,8],"api_slottype2":-1}}),
        );
        assert_eq!(list(&game, &catalog, 10, 0, &selection).unwrap(), [6, 7, 8]);
        observe_api(
            &mut game,
            &Default::default(),
            "api_req_kaisou/slot_deprive",
            &serde_json::json!({"api_result":1,"api_data":{"api_unset_list":{"api_type3No":1,"api_slot_list":[8,9]}}}),
        );
        assert_eq!(list(&game, &catalog, 10, 0, &selection).unwrap(), [8, 9]);
        observe_api(
            &mut game,
            &Default::default(),
            "api_get_member/unsetslot",
            &serde_json::json!({"api_result":1,"api_data":{"api_slottype1":["invalid"]}}),
        );
        assert!(list(&game, &catalog, 10, 0, &selection).is_none());
    }
    #[test]
    fn ship3_full_list_port_partial_list_and_unresolvable_items() {
        let (mut game, catalog, selection) = fixture();
        // ship3 after an equipment change carries the complete unset list.
        observe_api(
            &mut game,
            &assigned(&GameStateInner::default()),
            "/kcsapi/api_get_member/ship3",
            &serde_json::json!({"api_result":1,"api_data":{"api_ship_data":[],
                "api_slot_data":{"api_slottype1":[7,9],"api_slottype2":-1}}}),
        );
        assert_eq!(list(&game, &catalog, 10, 0, &selection).unwrap(), [7, 9]);
        // Port replaces single types (planes back from an air-base relocation).
        let before = assigned(&game);
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_port/port",
            &serde_json::json!({"api_result":1,"api_data":{"api_plane_info":{
                "api_unset_slot":[{"api_type3No":1,"api_slot_list":[7,9,11]}]}}}),
        );
        assert_eq!(
            list(&game, &catalog, 10, 0, &selection).unwrap(),
            [7, 9, 11]
        );
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_port/port",
            &serde_json::json!({"api_result":1,"api_data":{"api_plane_info":{
                "api_unset_slot":[{"api_type3No":1}]}}}),
        );
        assert!(list(&game, &catalog, 10, 0, &selection).is_none());

        // The unset list and the ships disagree about item 3 (on ship 20).
        let (mut game, catalog, selection) = fixture();
        game.equipment_inventory.unset = Some(HashMap::from([(1, vec![3, 5])]));
        assert!(list(&game, &catalog, 10, 0, &selection).is_none());

        // An unequipped item unknown to the inventory must not vanish from the list.
        let (mut game, catalog, selection) = fixture();
        let before = assigned(&game);
        game.profile.ships.get_mut(&20).unwrap().slot[0] = -1;
        game.profile.slotitems.remove(&3);
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_req_kaisou/slot_exchange_index",
            &serde_json::json!({"api_result":1,"api_data":{}}),
        );
        assert!(list(&game, &catalog, 10, 0, &selection).is_none());
    }
    // Modernization consumes ship 20 (items 3 and 4). The client keeps its
    // equipment only when api_slot_dest_flag is 0 and then reports api_unset_list.
    #[test]
    fn consumed_ship_equipment_is_returned_or_destroyed_not_left_assigned() {
        let (mut game, catalog, mut selection) = fixture();
        let before = assigned(&game);
        game.profile.ships.remove(&20);
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_req_kaisou/powerup",
            &serde_json::json!({"api_result":1,"api_data":{"api_unset_list":[
                {"api_type3No":1,"api_slot_list":[3,4,5,6]}]}}),
        );
        assert_eq!(
            list(&game, &catalog, 10, 0, &selection).unwrap(),
            [3, 4, 5, 6]
        );
        selection.mode = 1;
        assert!(list(&game, &catalog, 10, 0, &selection).unwrap().is_empty());

        let (mut game, catalog, mut selection) = fixture();
        let before = assigned(&game);
        game.profile.ships.remove(&20);
        game.profile.slotitems.remove(&3);
        game.profile.slotitems.remove(&4);
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_req_kaisou/powerup",
            &serde_json::json!({"api_result":1,"api_data":{}}),
        );
        assert_eq!(
            list(&game, &catalog, 10, 0, &selection).unwrap(),
            (5..=24).collect::<Vec<_>>()
        );
        selection.mode = 1;
        assert!(list(&game, &catalog, 10, 0, &selection).unwrap().is_empty());

        // Scrapping with equipment destroyed: the client leaves its list as is.
        let (mut game, catalog, selection) = fixture();
        let before = assigned(&game);
        game.profile.ships.remove(&20);
        game.profile.slotitems.remove(&3);
        game.profile.slotitems.remove(&4);
        observe_api(
            &mut game,
            &before,
            "/kcsapi/api_req_kousyou/destroyship",
            &serde_json::json!({"api_result":1,"api_data":{"api_material":[1,2,3,4]}}),
        );
        assert_eq!(
            list(&game, &catalog, 10, 0, &selection).unwrap(),
            (5..=24).collect::<Vec<_>>()
        );
    }
}
