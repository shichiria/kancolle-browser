//! Passive equipment-bonus stars. All rule/image data stays in a local,
//! version-pinned pack. Neither game input nor live script injection is used.
use crate::api::models::GameStateInner;
use crate::ui_event::Screen;
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{
    atomic::{AtomicI32, Ordering},
    Mutex,
};
use std::time::Instant;
use tauri::Manager;

#[derive(Debug, Deserialize)]
struct Template {
    group: String,
    value: i32,
    samples: Vec<[u16; 5]>,
}
#[derive(Debug, Deserialize)]
struct Equipment {
    id: i32,
    name: String,
    kind: i32,
    icon: i32,
    aa: i32,
    los: i32,
    accuracy: i32,
}
#[derive(Debug, Deserialize)]
struct Ship {
    id: i32,
    name: String,
}
#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Rule {
    ships: Vec<i32>,
    types: Vec<i32>,
    ids: Vec<i32>,
    bonus: HashMap<String, i32>,
    requires_type: Vec<i32>,
    requires_id: Vec<i32>,
    requires_id2: Vec<i32>,
    requires_id_num: usize,
    requires_id_level: i32,
    requires_id_level2: i32,
    #[serde(rename = "requiresSR")]
    requires_sr: i32,
    #[serde(rename = "requiresAR")]
    requires_ar: i32,
    #[serde(rename = "requiresAccR")]
    requires_acc_r: i32,
    remodel: i32,
    num: usize,
}
#[derive(Debug, Deserialize)]
struct Pack {
    schema: u32,
    client_md5: String,
    templates: Vec<Template>,
    rules: Vec<Rule>,
    equipment: Vec<Equipment>,
    ships: Vec<Ship>,
    selector: crate::equipment_selector::Catalog,
    pages: Vec<crate::ship_selector::PageTemplate>,
    #[serde(default)]
    bonus_sources: Option<BonusSources>,
}
#[derive(Debug, Deserialize)]
struct BonusSources {
    akashi_covered: Vec<i32>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tier {
    Large,
    Small,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Star {
    pub row: usize,
    pub equipment: i32,
    pub instance: i32,
    pub tier: Tier,
    pub score: i32,
    pub reference: &'static str,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct View {
    ship: i32,
    slot: usize,
    selection: crate::equipment_selector::Selection,
    rows: Vec<i32>,
    stars: Vec<Star>,
}
#[derive(Default)]
struct Tracker {
    pending: Option<View>,
    confirmed: Option<View>,
    at: Option<Instant>,
    revision: u64,
}
static TRACKER: Mutex<Tracker> = Mutex::new(Tracker {
    pending: None,
    confirmed: None,
    at: None,
    revision: 0,
});
static SLOT: AtomicI32 = AtomicI32::new(-1);

pub(crate) fn may_observe(screen: Screen) -> bool {
    matches!(
        screen,
        Screen::Remodel
            | Screen::RemodelEquipmentSelect
            | Screen::RemodelEquipmentFilter
            | Screen::RemodelEquipmentConfirm
    )
}
pub(crate) fn on_click(screen: Screen, x: i32, y: i32) {
    // Only the center of known normal-slot hit regions is accepted. Slot
    // identity is retained through filter/page changes, never counted wheels.
    if screen == Screen::Remodel {
        SLOT.store(
            if (570..=790).contains(&x) && (252..=482).contains(&y) {
                let relative = y - 248;
                if relative % 47 <= 40 {
                    relative / 47
                } else {
                    -1
                }
            } else {
                -1
            },
            Ordering::SeqCst,
        );
    } else if !may_observe(screen) || ((150..=495).contains(&x) && (145..=710).contains(&y)) {
        SLOT.store(-1, Ordering::SeqCst);
    }
}
pub(crate) fn invalidate() {
    *crate::lock_or_recover(&TRACKER, "equipment_bonus") = Tracker::default();
}
pub(crate) fn stars() -> Vec<Star> {
    let t = crate::lock_or_recover(&TRACKER, "equipment_bonus");
    if t.revision != crate::ship_selector::input_revision()
        || !t.at.is_some_and(|at| at.elapsed().as_millis() < 900)
    {
        return vec![];
    }
    t.confirmed
        .as_ref()
        .map(|v| v.stars.clone())
        .unwrap_or_default()
}
fn classify(image: &RgbaImage, pack: &Pack, group: &str, dy: u32) -> Option<i32> {
    let found = classify_candidates(image, pack, group, dy);
    (found.len() == 1).then(|| found[0])
}
fn classify_candidates(image: &RgbaImage, pack: &Pack, group: &str, dy: u32) -> Vec<i32> {
    // A strict pixel match plus a runner-up gap. Stop once the accumulated
    // error proves that a template cannot be either an answer or a competitor.
    const LIMIT: f64 = 2.0;
    const MARGIN: f64 = 0.75;
    let mut scores = vec![];
    for t in pack.templates.iter().filter(|t| t.group == group) {
        if t.samples.len() < 15 {
            return vec![];
        }
        let mut total = 0u64;
        let count = t.samples.len().div_ceil(2);
        let ceiling = (LIMIT + MARGIN) * (count * 3) as f64;
        for &[x, y, r, g, b] in t.samples.iter().step_by(2) {
            let y = u32::from(y) + dy;
            if x >= 1200 || y >= 720 || r > 255 || g > 255 || b > 255 {
                return vec![];
            }
            let p = image.get_pixel(x.into(), y);
            for (a, b) in p.0[..3].iter().zip([r, g, b]) {
                total += u64::from(u16::from(*a).abs_diff(b));
            }
            if total as f64 > ceiling {
                break;
            }
        }
        if total as f64 <= ceiling {
            scores.push((t.value, total as f64 / (count * 3) as f64));
        }
    }
    scores.sort_by(|a, b| a.1.total_cmp(&b.1));
    let Some(best) = scores.first().filter(|best| best.1 <= LIMIT) else {
        return vec![];
    };
    let mut found = scores
        .iter()
        .filter(|score| score.1 < best.1 + MARGIN)
        .map(|score| score.0)
        .collect::<Vec<_>>();
    found.sort_unstable();
    found.dedup();
    found
}
struct Evaluator<'a> {
    equipment: HashMap<i32, &'a Equipment>,
    rules: Vec<&'a Rule>,
}
impl<'a> Evaluator<'a> {
    fn new(pack: &'a Pack, ship: i32) -> Self {
        Self {
            equipment: pack.equipment.iter().map(|e| (e.id, e)).collect(),
            rules: pack
                .rules
                .iter()
                .filter(|r| r.ships.contains(&ship))
                .collect(),
        }
    }
    fn total(&self, items: &[(i32, i32)]) -> Option<HashMap<String, i32>> {
        let equipped = items
            .iter()
            .map(|(id, level)| Some((*self.equipment.get(id)?, *level)))
            .collect::<Option<Vec<_>>>()?;
        let mut result = HashMap::new();
        for r in &self.rules {
            let fit = equipped
                .iter()
                .filter(|(e, l)| {
                    (if r.types.is_empty() {
                        r.ids.contains(&e.id)
                    } else {
                        r.types.contains(&e.kind)
                    }) && *l >= r.remodel
                })
                .count();
            if fit == 0 || (r.num > 0 && fit < r.num) {
                continue;
            }
            if r.requires_sr > 0 && !equipped.iter().any(|(e, _)| e.icon == 11 && e.los >= 5) {
                continue;
            }
            if r.requires_ar > 0 && !equipped.iter().any(|(e, _)| e.icon == 11 && e.aa >= 2) {
                continue;
            }
            if r.requires_acc_r > 0
                && !equipped
                    .iter()
                    .any(|(e, _)| e.icon == 11 && e.accuracy >= 8)
            {
                continue;
            }
            if !r.requires_type.is_empty()
                && !equipped
                    .iter()
                    .any(|(e, _)| r.requires_type.contains(&e.kind))
            {
                continue;
            }
            if !r.requires_id.is_empty() {
                let required = equipped
                    .iter()
                    .filter(|(e, _)| r.requires_id.contains(&e.id))
                    .collect::<Vec<_>>();
                if required.len() < r.requires_id_num.max(1)
                    || !required.iter().any(|(_, l)| *l >= r.requires_id_level)
                {
                    continue;
                }
            }
            if !r.requires_id2.is_empty()
                && !equipped
                    .iter()
                    .any(|(e, l)| r.requires_id2.contains(&e.id) && *l >= r.requires_id_level2)
            {
                continue;
            }
            let count = if r.num > 0 { 1 } else { fit as i32 };
            for (stat, value) in &r.bonus {
                *result.entry(stat.clone()).or_insert(0) += value * count;
            }
        }
        Some(result)
    }
}
#[cfg(test)]
fn total_bonus(pack: &Pack, ship: i32, items: &[(i32, i32)]) -> Option<HashMap<String, i32>> {
    Evaluator::new(pack, ship).total(items)
}
#[cfg(test)]
fn difference(
    pack: &Pack,
    ship: i32,
    base: &[(i32, i32)],
    candidate: (i32, i32),
) -> Option<HashMap<String, i32>> {
    let before = total_bonus(pack, ship, base)?;
    let mut after_items = base.to_vec();
    after_items.push(candidate);
    let mut after = total_bonus(pack, ship, &after_items)?;
    for (stat, value) in before {
        *after.entry(stat).or_insert(0) -= value;
    }
    after.retain(|_, v| *v != 0);
    after.values().any(|v| *v > 0).then_some(after)
}

// Deliberately a transparent heuristic, not combat damage or base stats. Signed
// deltas prevent +1 firepower / -5 evasion from being ranked above +2 firepower.
fn tier(score: i32, maximum: i32) -> Tier {
    if score > 0 && i64::from(score) * 100 >= i64::from(maximum) * 80 {
        Tier::Large
    } else {
        Tier::Small
    }
}
#[derive(Debug)]
struct Rating {
    kind: i32,
    score: i32,
    tier: Tier,
}
fn rank_owned(
    pack: &Pack,
    game: &GameStateInner,
    ship_id: i32,
    slot: usize,
    base: &[(i32, i32)],
) -> Option<HashMap<(i32, i32), Rating>> {
    let ship = game.profile.ships.get(&ship_id)?;
    let eligibility = pack.selector.ships.get(&ship.ship_id)?;
    let exclusions = eligibility.exclusions.get(slot)?;
    let unavailable = ship
        .slot
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != slot)
        .map(|(_, id)| *id)
        .chain(std::iter::once(ship.slot_ex))
        .collect::<HashSet<_>>();
    let evaluator = Evaluator::new(pack, ship.ship_id);
    let before = evaluator.total(base)?;
    let mut ratings = HashMap::new();
    let mut seen = HashSet::new();
    let mut maxima = HashMap::<i32, i32>::new();
    let mut items = base.to_vec();
    for owned in game.profile.slotitems.values() {
        if unavailable.contains(&owned.item_id) {
            continue;
        }
        let key = (owned.slotitem_id, owned.level);
        if !seen.insert(key) {
            continue;
        }
        let item = pack.selector.items.get(&owned.slotitem_id)?;
        if !eligibility.items.contains(&owned.slotitem_id) || exclusions.contains(&item.kind) {
            continue;
        }
        items.push(key);
        let mut delta = evaluator.total(&items)?;
        items.pop();
        for (stat, value) in &before {
            *delta.entry(stat.clone()).or_default() -= value;
        }
        if !delta.values().any(|value| *value > 0) {
            continue;
        }
        // Range is ordinal, not a comparable +1 ability point.
        let score = delta
            .iter()
            .filter(|(stat, _)| stat.as_str() != "range")
            .map(|(_, value)| *value)
            .sum::<i32>();
        maxima
            .entry(item.kind)
            .and_modify(|max| *max = (*max).max(score))
            .or_insert(score);
        ratings.insert(
            key,
            Rating {
                kind: item.kind,
                score,
                tier: Tier::Small,
            },
        );
    }
    for rating in ratings.values_mut() {
        rating.tier = tier(rating.score, maxima[&rating.kind]);
    }
    Some(ratings)
}
/// `slot` comes from a click on the remodel screen. `api_slot` always has five
/// entries, and a row beyond the ship's real slot count is not clickable in the
/// game, so such a click cannot have opened the picker for that slot.
fn usable_slot(ship: &crate::api::models::ShipInfo, slot: usize) -> bool {
    slot < ship.slot.len() && usize::try_from(ship.slot_num).is_ok_and(|count| slot < count)
}
fn recognize(image: &RgbaImage, pack: &Pack, game: &GameStateInner, slot: usize) -> Option<View> {
    if image.dimensions() != (1200, 720) || pack.schema != 2 {
        return None;
    }
    classify(image, pack, "guard", 0)?;
    classify(image, pack, "list-guard", 0)?;
    let known = pack
        .equipment
        .iter()
        .map(|e| (e.id, e))
        .collect::<HashMap<_, _>>();
    if game.master.slotitems.iter().any(|(id, m)| {
        !known.get(id).is_some_and(|e| {
            e.name == m.name
                && e.kind == m.item_type
                && e.icon == m.icon_type
                && e.aa == m.aa
                && e.los == m.los
        })
    }) {
        return None;
    }
    let filter = classify(image, pack, "selection", 0)?;
    let selection = crate::equipment_selector::Selection {
        mode: classify(image, pack, "mode", 0)?,
        filter: filter / 1000,
        detail: filter % 1000,
        page: crate::ship_selector::read_numbered_page(image, &pack.pages, 716, 658)?,
    };
    let master = classify(image, pack, "ship", 0)?;
    let level = classify(image, pack, "ship-level", 0)?;
    let matches = game
        .profile
        .ships
        .iter()
        .filter(|(_, s)| s.ship_id == master && s.lv == level)
        .collect::<Vec<_>>();
    if matches.len() != 1 {
        return None;
    }
    let (&id, ship) = matches[0];
    if pack.ships.iter().find(|s| s.id == master)?.name != ship.name || !usable_slot(ship, slot) {
        return None;
    }
    let mut base = vec![];
    for &item in ship
        .slot
        .iter()
        .enumerate()
        .filter(|(i, _)| *i != slot)
        .map(|(_, v)| v)
        .chain(std::iter::once(&ship.slot_ex))
    {
        if item <= 0 {
            continue;
        }
        let equipment = game.profile.slotitems.get(&item)?;
        base.push((equipment.slotitem_id, equipment.level));
    }
    let rows = crate::equipment_selector::rows(game, &pack.selector, id, slot, &selection)?;
    let ratings = rank_owned(pack, game, id, slot, &base)?;
    let eligibility = pack.selector.ships.get(&master)?;
    let exclusions = eligibility.exclusions.get(slot)?;
    let mut stars = vec![];
    for (row, instance) in rows.iter().copied().enumerate() {
        let owned = game.profile.slotitems.get(&instance)?;
        let equipment = owned.slotitem_id;
        let item = pack.selector.items.get(&equipment)?;
        // The ALL filter deliberately includes grey, unequippable items.
        if !eligibility.items.contains(&equipment) || exclusions.contains(&item.kind) {
            continue;
        }
        if let Some(rating) = ratings.get(&(equipment, owned.level)) {
            stars.push(Star {
                row,
                equipment,
                instance,
                tier: rating.tier,
                score: rating.score,
                reference: if pack
                    .bonus_sources
                    .as_ref()
                    .is_some_and(|s| s.akashi_covered.contains(&equipment))
                {
                    "akashi-list"
                } else {
                    "kc-web"
                },
            });
        }
    }
    Some(View {
        ship: id,
        slot,
        selection,
        rows,
        stars,
    })
}

#[cfg(target_os = "windows")]
pub(crate) fn start(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        use md5::Digest;
        let Ok(dir) = app.path().app_local_data_dir() else {
            return;
        };
        let path = dir.join("local/equipment-bonus-templates.json");
        let bundle = dir.join("local/cache/kcs2/js/main.js");
        let mut stamp = None;
        let mut pack: Option<Pack> = None;
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(220)).await;
            let state = app.state::<crate::AppState>();
            let screen = *crate::lock_or_recover(&state.navigation.current_screen, "screen");
            if !may_observe(screen) || !state.prefs.equipment_bonus_enabled.load(Ordering::Relaxed)
            {
                invalidate();
                if !may_observe(screen) {
                    SLOT.store(-1, Ordering::SeqCst);
                }
                continue;
            }
            let current = (
                std::fs::metadata(&path).and_then(|m| m.modified()).ok(),
                std::fs::metadata(&bundle).and_then(|m| m.modified()).ok(),
            );
            if stamp != Some(current) {
                stamp = Some(current);
                invalidate();
                pack = std::fs::read(&path)
                    .ok()
                    .filter(|b| b.len() < 80_000_000)
                    .and_then(|b| serde_json::from_slice::<Pack>(&b).ok())
                    .filter(|p| {
                        std::fs::read(&bundle)
                            .ok()
                            .is_some_and(|b| format!("{:x}", md5::Md5::digest(b)) == p.client_md5)
                    });
                if pack.is_none() {
                    log::warn!(
                        "[EquipmentBonus] Missing/incompatible local references; stars hidden"
                    );
                }
            }
            let revision = crate::ship_selector::input_revision();
            let slot = SLOT.load(Ordering::SeqCst);
            if slot < 0 || pack.is_none() {
                invalidate();
                crate::nozaki_timer::refresh_overlay(&app);
                continue;
            }
            let Some(window) = app.get_window("game") else {
                continue;
            };
            let image = tokio::task::spawn_blocking(move || {
                crate::game_window::capture_selector_image(&window)
            })
            .await
            .ok()
            .and_then(Result::ok);
            let game = app.state::<crate::api::models::GameState>();
            let inner = game.inner.read().await;
            let view = if slot >= 0 {
                image
                    .as_ref()
                    .zip(pack.as_ref())
                    .and_then(|(i, p)| recognize(i, p, &inner, slot as usize))
            } else {
                None
            };
            drop(inner);
            {
                let mut t = crate::lock_or_recover(&TRACKER, "equipment_bonus");
                if revision != crate::ship_selector::input_revision()
                    || slot != SLOT.load(Ordering::SeqCst)
                {
                    *t = Tracker::default();
                } else {
                    t.confirmed = view.clone().filter(|v| t.pending.as_ref() == Some(v));
                    t.at = t.confirmed.as_ref().map(|_| Instant::now());
                    t.pending = view;
                    t.revision = revision;
                }
            }
            crate::nozaki_timer::refresh_overlay(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn pack() -> Pack {
        serde_json::from_value(
            serde_json::json!({"schema":2,"client_md5":"","templates":[],"ships":[],"pages":[],"selector":{"items":{},"ships":{},"filters":[],"set_mode":1,"unset_mode":0,"set_types":[]},"equipment":[
        {"id":1,"name":"gun","kind":1,"icon":1,"aa":0,"los":0,"accuracy":0},
        {"id":2,"name":"radar","kind":12,"icon":11,"aa":2,"los":5,"accuracy":8}],"rules":[
        {"ships":[10],"ids":[1],"bonus":{"firePower":2},"remodel":4},
        {"ships":[10],"ids":[1],"bonus":{"firePower":3},"num":1,"requiresSR":1}]}),
        )
        .unwrap()
    }
    #[test]
    fn improvement_ship_and_synergy_conditions() {
        let p = pack();
        assert!(difference(&p, 11, &[], (1, 4)).is_none());
        assert!(difference(&p, 10, &[], (1, 3)).is_none());
        assert_eq!(difference(&p, 10, &[], (1, 4)).unwrap()["firePower"], 2);
        assert_eq!(
            difference(&p, 10, &[(2, 0)], (1, 4)).unwrap()["firePower"],
            5
        );
        assert_eq!(
            difference(&p, 10, &[(1, 4)], (2, 0)).unwrap()["firePower"],
            3
        );
        assert_eq!(
            difference(&p, 10, &[(1, 4), (2, 0)], (1, 4)).unwrap()["firePower"],
            2
        );
        assert!(difference(&p, 10, &[(999, 0)], (1, 4)).is_none());
    }
    #[test]
    fn tier_boundary_ties_and_nonpositive_net_bonus() {
        assert_eq!(tier(10, 10), Tier::Large);
        assert_eq!(tier(8, 10), Tier::Large);
        assert_eq!(tier(7, 10), Tier::Small);
        assert_eq!(tier(1, 1), Tier::Large);
        assert_eq!(tier(0, 0), Tier::Small);
        assert_eq!(tier(-1, -1), Tier::Small);
        assert_eq!(tier(i32::MAX, i32::MAX), Tier::Large);
    }
    #[test]
    fn rankings_use_all_owned_types_levels_and_slot_eligibility_not_visible_page() {
        use crate::api::models::{PlayerSlotItem, ShipInfo};
        let mut p = pack();
        for id in 3..=10 {
            p.equipment.push(Equipment {
                id,
                name: "same truncated name".into(),
                kind: if id == 5 { 12 } else { 1 },
                icon: 1,
                aa: 0,
                los: 0,
                accuracy: 0,
            });
        }
        p.rules = serde_json::from_value(serde_json::json!([
            {"ships":[10],"ids":[1],"bonus":{"firePower":10}},
            {"ships":[10],"ids":[3],"bonus":{"firePower":8}},
            {"ships":[10],"ids":[4],"bonus":{"firePower":7}},
            {"ships":[10],"ids":[4],"remodel":4,"bonus":{"firePower":3}},
            {"ships":[10],"ids":[5],"bonus":{"scout":1}},
            {"ships":[10],"ids":[6],"bonus":{"firePower":100}},
            {"ships":[10],"ids":[7],"bonus":{"firePower":1,"avoid":-2}},
            {"ships":[10],"ids":[9],"bonus":{"firePower":100}},
            {"ships":[10],"ids":[10],"bonus":{"firePower":20}}
        ]))
        .unwrap();
        for e in &p.equipment {
            p.selector.items.insert(
                e.id,
                crate::equipment_selector::Item {
                    kind: e.kind,
                    sort: e.kind,
                    filter: 0,
                    equip: e.kind,
                },
            );
        }
        p.selector.ships.insert(
            10,
            crate::equipment_selector::Eligibility {
                types: vec![1, 12],
                items: vec![1, 2, 3, 4, 5, 7, 8, 9, 10],
                exclusions: vec![vec![], vec![]],
            },
        );
        let mut game = GameStateInner::default();
        game.profile.ships.insert(
            100,
            ShipInfo {
                ship_id: 10,
                name: "test".into(),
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
                slot: vec![-1, 9],
                slot_ex: -1,
                slot_num: 2,
                soku: 10,
                sally_area: 0,
            },
        );
        for id in 1..=9 {
            game.profile.slotitems.insert(
                id,
                PlayerSlotItem {
                    item_id: id,
                    slotitem_id: id,
                    level: 0,
                    alv: None,
                    locked: true,
                },
            );
        }
        let ratings = rank_owned(&p, &game, 100, 0, &[(9, 0)]).unwrap();
        assert_eq!(ratings[&(1, 0)].tier, Tier::Large);
        assert_eq!(ratings[&(3, 0)].tier, Tier::Large);
        assert_eq!(ratings[&(4, 0)].tier, Tier::Small);
        assert_eq!(
            ratings[&(5, 0)].tier,
            Tier::Large,
            "separate radar category"
        );
        assert_eq!(ratings[&(7, 0)].score, -1);
        assert_eq!(ratings[&(7, 0)].tier, Tier::Small);
        assert!(!ratings.contains_key(&(6, 0)), "not equippable");
        assert!(!ratings.contains_key(&(8, 0)), "no positive bonus");
        assert!(
            !ratings.contains_key(&(9, 0)),
            "already in another target slot"
        );
        game.profile.slotitems.get_mut(&4).unwrap().level = 4;
        assert_eq!(
            rank_owned(&p, &game, 100, 0, &[(9, 0)]).unwrap()[&(4, 4)].tier,
            Tier::Large
        );
        // An item outside the displayed rows still determines the maximum.
        game.profile.slotitems.insert(
            9000,
            PlayerSlotItem {
                item_id: 9000,
                slotitem_id: 10,
                level: 0,
                alv: None,
                locked: true,
            },
        );
        let ratings = rank_owned(&p, &game, 100, 0, &[(9, 0)]).unwrap();
        assert_eq!(ratings[&(10, 0)].tier, Tier::Large);
        assert_eq!(ratings[&(1, 0)].tier, Tier::Small);
        assert_eq!(ratings[&(5, 0)].tier, Tier::Large);
    }
    #[test]
    fn slot_beyond_the_real_slot_count_is_rejected() {
        let mut game = GameStateInner::default();
        game.profile.ships.insert(
            1,
            crate::api::models::ShipInfo {
                ship_id: 10,
                name: "three slots".into(),
                stype: 2,
                sort_id: 1,
                lv: 1,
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
                slot: vec![-1; 5],
                slot_ex: 0,
                slot_num: 3,
                soku: 10,
                sally_area: 0,
            },
        );
        let ship = game.profile.ships.get_mut(&1).unwrap();
        assert!(usable_slot(ship, 0) && usable_slot(ship, 2));
        assert!(!usable_slot(ship, 3) && !usable_slot(ship, 4) && !usable_slot(ship, 5));
        // Slot count missing from the response: never guess.
        ship.slot_num = 0;
        assert!(!usable_slot(ship, 0));
        ship.slot_num = -1;
        assert!(!usable_slot(ship, 0));
    }
    #[test]
    fn unknown_rule_fields_fail_closed() {
        assert!(serde_json::from_str::<Rule>(r#"{"newCondition":true}"#).is_err());
    }
    #[test]
    fn missing_images_do_not_produce_a_fleet() {
        assert!(recognize(
            &RgbaImage::new(1200, 720),
            &pack(),
            &GameStateInner::default(),
            0
        )
        .is_none());
    }
    #[test]
    fn slot_context_survives_filter_but_not_cancel_or_navigation() {
        on_click(Screen::Remodel, 650, 365);
        assert_eq!(SLOT.load(Ordering::SeqCst), 2);
        on_click(Screen::RemodelEquipmentSelect, 790, 169);
        assert_eq!(SLOT.load(Ordering::SeqCst), 2);
        on_click(Screen::RemodelEquipmentFilter, 812, 300);
        assert_eq!(SLOT.load(Ordering::SeqCst), 2);
        on_click(Screen::RemodelEquipmentConfirm, 300, 350);
        assert_eq!(SLOT.load(Ordering::SeqCst), -1);
        on_click(Screen::Remodel, 650, 270);
        assert_eq!(SLOT.load(Ordering::SeqCst), 0);
        on_click(Screen::Homeport, 650, 270);
        assert_eq!(SLOT.load(Ordering::SeqCst), -1);
        on_click(Screen::Remodel, 900, 270);
        assert_eq!(SLOT.load(Ordering::SeqCst), -1);
    }
    #[test]
    fn ambiguous_control_images_are_rejected() {
        let mut p = pack();
        for id in [1, 2] {
            p.templates.push(Template {
                group: "selection".into(),
                value: id,
                samples: vec![[600, 210, 80, 70, 60]; 20],
            });
        }
        let img = RgbaImage::from_pixel(1200, 720, image::Rgba([80, 70, 60, 255]));
        assert_eq!(classify_candidates(&img, &p, "selection", 0), vec![1, 2]);
        assert_eq!(classify(&img, &p, "selection", 0), None);
    }
}
#[cfg(test)]
#[path = "equipment_bonus_tests.rs"]
mod image_tests;
