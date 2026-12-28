use serde::{Deserialize, Deserializer, Serialize};
use tauri::Manager;

use crate::api::models::GameStateInner;
use crate::game_window::{CONTROL_BAR_HEIGHT, GAME_HEIGHT, GAME_WIDTH};
use crate::ui_event::{Screen, ShipFilter, ShipPageAction, UiEvent};
use crate::AppState;

const AKASHI_ID: i32 = 182;
const AKASHI_KAI_ID: i32 = 187;
const ASAHI_KAI_ID: i32 = 958;
const NOZAKI_ID: i32 = 996;
const NOZAKI_KAI_ID: i32 = 1002;
const REPAIR_FACILITY_ID: i32 = 86;
const SUPPLY_INTERVAL_MS: i64 = 15 * 60 * 1000;
const REPAIR_INTERVAL_MS: i64 = 20 * 60 * 1000;
const FLEET_COUNT: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct FleetTimerInfo {
    /// Fleet composition only. Equipment changes and remodeling do not reset
    /// either game timer, so neither is included in this signature.
    signature: String,
    ship_name: String,
    effect: String,
    target_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct MechanismTimer {
    deadline_ms: Option<i64>,
    fleets: Vec<Option<FleetTimerInfo>>,
}

impl Default for MechanismTimer {
    fn default() -> Self {
        Self {
            deadline_ms: None,
            fleets: vec![None; FLEET_COUNT],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct SupportTimers {
    nozaki: MechanismTimer,
    repair: MechanismTimer,
}

impl Default for SupportTimers {
    fn default() -> Self {
        Self {
            nozaki: MechanismTimer::default(),
            repair: MechanismTimer::default(),
        }
    }
}

impl SupportTimers {
    fn normalize(&mut self) {
        for mechanism in [&mut self.nozaki, &mut self.repair] {
            mechanism.fleets.resize(FLEET_COUNT, None);
            mechanism.fleets.truncate(FLEET_COUNT);
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
struct LegacyNozakiTimer {
    signature: String,
    deadline_ms: i64,
    ship_name: String,
    recovery: i32,
    target_count: usize,
}

/// The former implementation persisted either one Nozaki timer or a vector of
/// per-fleet timers. Accept both shapes so existing users keep their countdown.
impl<'de> Deserialize<'de> for SupportTimers {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct Current {
            #[serde(default)]
            nozaki: MechanismTimer,
            #[serde(default)]
            repair: MechanismTimer,
        }

        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Persisted {
            Multiple(Vec<Option<LegacyNozakiTimer>>),
            Legacy(Option<LegacyNozakiTimer>),
            Current(Current),
        }

        let mut state = match Persisted::deserialize(deserializer)? {
            Persisted::Multiple(mut timers) => {
                timers.resize(FLEET_COUNT, None);
                timers.truncate(FLEET_COUNT);
                let deadline_ms = timers
                    .iter()
                    .filter_map(|timer| timer.as_ref().map(|timer| timer.deadline_ms))
                    .min();
                let fleets = timers
                    .into_iter()
                    .map(|timer| timer.map(legacy_nozaki_info))
                    .collect();
                Self {
                    nozaki: MechanismTimer {
                        deadline_ms,
                        fleets,
                    },
                    repair: MechanismTimer::default(),
                }
            }
            Persisted::Legacy(timer) => {
                let mut fleets = vec![None; FLEET_COUNT];
                let deadline_ms = timer.as_ref().map(|timer| timer.deadline_ms);
                // The legacy single timer was shown only for the third fleet.
                fleets[2] = timer.map(legacy_nozaki_info);
                Self {
                    nozaki: MechanismTimer {
                        deadline_ms,
                        fleets,
                    },
                    repair: MechanismTimer::default(),
                }
            }
            Persisted::Current(current) => Self {
                nozaki: current.nozaki,
                repair: current.repair,
            },
        };
        state.normalize();
        Ok(state)
    }
}

fn legacy_nozaki_info(timer: LegacyNozakiTimer) -> FleetTimerInfo {
    FleetTimerInfo {
        signature: timer.signature,
        ship_name: timer.ship_name,
        effect: format!("給糧 COND+{}", timer.recovery),
        target_count: timer.target_count,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FleetShipSnapshot {
    instance_id: i32,
    master_id: i32,
    repair_facilities: usize,
    cond: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ShipCandidateSnapshot {
    instance_id: i32,
    sort_id: i32,
    stype: i32,
    lv: i32,
    hp: i32,
    maxhp: i32,
    ndock_time: i64,
    cond: i32,
    sally_area: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShipSortMode {
    ShipOrder,
    New,
    Damage,
    RepairTime,
    Level,
}

impl ShipSortMode {
    fn next(self) -> Self {
        const MODES: [ShipSortMode; 5] = [
            ShipSortMode::ShipOrder,
            ShipSortMode::New,
            ShipSortMode::Damage,
            ShipSortMode::RepairTime,
            ShipSortMode::Level,
        ];
        let index = MODES.iter().position(|mode| *mode == self).unwrap_or(0);
        let next = (index + 1) % MODES.len();
        MODES[next]
    }
}

#[derive(Debug, Clone)]
struct ShipSelectionState {
    filter: ShipFilter,
    operation_only: bool,
    sort: ShipSortMode,
    page: usize,
    excluded_ship_id: Option<i32>,
}

impl Default for ShipSelectionState {
    fn default() -> Self {
        Self {
            filter: ShipFilter::All,
            operation_only: false,
            sort: ShipSortMode::Level,
            page: 0,
            excluded_ship_id: None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ShipSelectionData {
    candidates: Vec<ShipCandidateSnapshot>,
    fleets: Vec<Vec<i32>>,
    state: ShipSelectionState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SyncReason {
    Observe,
    CompositionChange,
    PortRefresh,
}

fn fleet_signature(fleet_id: usize, ships: &[FleetShipSnapshot]) -> String {
    let ship_ids = ships
        .iter()
        .map(|ship| ship.instance_id.to_string())
        .collect::<Vec<_>>()
        .join(",");
    format!("{fleet_id}:{ship_ids}")
}

fn detect_nozaki(fleet_id: usize, ships: &[FleetShipSnapshot]) -> Option<FleetTimerInfo> {
    if ships.len() < 2 {
        return None;
    }

    let provider = ships
        .iter()
        .take(2)
        .find(|ship| matches!(ship.master_id, NOZAKI_ID | NOZAKI_KAI_ID))?;
    let (ship_name, recovery) = match provider.master_id {
        NOZAKI_ID => ("野埼", 2),
        NOZAKI_KAI_ID => ("野埼改", 3),
        _ => unreachable!(),
    };

    Some(FleetTimerInfo {
        signature: fleet_signature(fleet_id, ships),
        ship_name: ship_name.to_string(),
        effect: format!("給糧 COND+{recovery}"),
        target_count: ships.len() - 1,
    })
}

fn is_workship(master_id: i32) -> bool {
    matches!(master_id, AKASHI_ID | AKASHI_KAI_ID | ASAHI_KAI_ID)
}

fn detect_repair(fleet_id: usize, ships: &[FleetShipSnapshot]) -> Option<FleetTimerInfo> {
    let provider = ships.first()?;
    if !is_workship(provider.master_id) {
        return None;
    }

    let (ship_name, base_range) = match provider.master_id {
        AKASHI_ID => ("明石", 2),
        AKASHI_KAI_ID => ("明石改", 2),
        ASAHI_KAI_ID => ("朝日改", 0),
        _ => unreachable!(),
    };
    let mut repair_range = base_range + provider.repair_facilities;

    // When Akashi and Asahi Kai occupy the first two positions, facilities on
    // the second workship also extend the repair range. Two of the same ship do
    // not receive this pairing bonus.
    if let Some(partner) = ships.get(1) {
        let is_pair = is_workship(partner.master_id)
            && (provider.master_id == ASAHI_KAI_ID) != (partner.master_id == ASAHI_KAI_ID);
        if is_pair {
            repair_range += partner.repair_facilities;
        }
    }
    let target_count = repair_range.min(ships.len());
    if target_count == 0 {
        return None;
    }

    Some(FleetTimerInfo {
        signature: fleet_signature(fleet_id, ships),
        ship_name: ship_name.to_string(),
        effect: format!("泊地修理 上位{target_count}隻"),
        target_count,
    })
}

fn signatures_changed(
    previous: &[Option<FleetTimerInfo>],
    next: &[Option<FleetTimerInfo>],
) -> bool {
    (0..FLEET_COUNT).any(|index| {
        previous
            .get(index)
            .and_then(Option::as_ref)
            .map(|info| info.signature.as_str())
            != next
                .get(index)
                .and_then(Option::as_ref)
                .map(|info| info.signature.as_str())
    })
}

fn reconcile_mechanism(
    previous: &MechanismTimer,
    mut fleets: Vec<Option<FleetTimerInfo>>,
    observed_at: i64,
    interval_ms: i64,
    reason: SyncReason,
) -> MechanismTimer {
    fleets.resize(FLEET_COUNT, None);
    fleets.truncate(FLEET_COUNT);
    let has_eligible_fleet = fleets.iter().any(Option::is_some);
    let changed = signatures_changed(&previous.fleets, &fleets);
    let mut deadline_ms = previous.deadline_ms;

    if has_eligible_fleet {
        match reason {
            SyncReason::CompositionChange if changed => {
                deadline_ms = Some(observed_at + interval_ms);
            }
            SyncReason::PortRefresh
                if deadline_ms.map_or(true, |deadline| observed_at >= deadline) =>
            {
                deadline_ms = Some(observed_at + interval_ms);
            }
            SyncReason::Observe if deadline_ms.is_none() => {
                deadline_ms = Some(observed_at + interval_ms);
            }
            _ => {}
        }
    }

    MechanismTimer {
        deadline_ms,
        fleets,
    }
}

fn snapshot_fleets(game_state: &GameStateInner) -> Vec<Vec<FleetShipSnapshot>> {
    (0..FLEET_COUNT)
        .map(|index| {
            game_state
                .profile
                .fleets
                .get(index)
                .map(|ship_ids| {
                    ship_ids
                        .iter()
                        .map(|instance_id| {
                            let ship = game_state.profile.ships.get(instance_id);
                            let repair_facilities = ship
                                .into_iter()
                                .flat_map(|ship| ship.slot.iter())
                                .filter_map(|slot_id| game_state.profile.slotitems.get(slot_id))
                                .filter(|item| item.slotitem_id == REPAIR_FACILITY_ID)
                                .count();
                            FleetShipSnapshot {
                                instance_id: *instance_id,
                                master_id: ship.map(|ship| ship.ship_id).unwrap_or(0),
                                repair_facilities,
                                cond: ship.map(|ship| ship.cond).unwrap_or(0),
                            }
                        })
                        .collect()
                })
                .unwrap_or_default()
        })
        .collect()
}

fn snapshot_candidates(game_state: &GameStateInner) -> Vec<ShipCandidateSnapshot> {
    game_state
        .profile
        .ships
        .iter()
        .map(|(instance_id, ship)| ShipCandidateSnapshot {
            instance_id: *instance_id,
            sort_id: ship.sort_id,
            stype: ship.stype,
            lv: ship.lv,
            hp: ship.hp,
            maxhp: ship.maxhp,
            ndock_time: ship.ndock_time,
            cond: ship.cond,
            sally_area: ship.sally_area,
        })
        .collect()
}

fn category_for_stype(stype: i32) -> ShipFilter {
    match stype {
        8..=10 => ShipFilter::Battleship,
        7 | 11 | 18 => ShipFilter::Carrier,
        5 | 6 => ShipFilter::HeavyCruiser,
        3 | 4 | 21 => ShipFilter::LightCruiser,
        2 => ShipFilter::Destroyer,
        1 => ShipFilter::CoastDefense,
        13 | 14 => ShipFilter::Submarine,
        _ => ShipFilter::Auxiliary,
    }
}

fn matches_filter(ship: &ShipCandidateSnapshot, filter: ShipFilter) -> bool {
    filter == ShipFilter::All || category_for_stype(ship.stype) == filter
}

fn compare_damage(
    left: &ShipCandidateSnapshot,
    right: &ShipCandidateSnapshot,
) -> std::cmp::Ordering {
    let left_max = i64::from(left.maxhp.max(1));
    let right_max = i64::from(right.maxhp.max(1));
    (i64::from(left.hp) * right_max).cmp(&(i64::from(right.hp) * left_max))
}

fn filtered_candidates(data: &ShipSelectionData) -> Vec<&ShipCandidateSnapshot> {
    let mut ships = data
        .candidates
        .iter()
        .filter(|ship| Some(ship.instance_id) != data.state.excluded_ship_id)
        .filter(|ship| matches_filter(ship, data.state.filter))
        .filter(|ship| !data.state.operation_only || ship.sally_area > 0)
        .collect::<Vec<_>>();

    ships.sort_by(|left, right| {
        let primary = match data.state.sort {
            ShipSortMode::ShipOrder => left.sort_id.cmp(&right.sort_id),
            ShipSortMode::New => right.instance_id.cmp(&left.instance_id),
            ShipSortMode::Damage => {
                compare_damage(left, right).then_with(|| right.ndock_time.cmp(&left.ndock_time))
            }
            ShipSortMode::RepairTime => right
                .ndock_time
                .cmp(&left.ndock_time)
                .then_with(|| compare_damage(left, right)),
            ShipSortMode::Level => right.lv.cmp(&left.lv),
        };
        primary
            .then_with(|| left.sort_id.cmp(&right.sort_id))
            .then_with(|| left.instance_id.cmp(&right.instance_id))
    });
    ships
}

#[cfg_attr(not(test), allow(dead_code))]
fn candidate_conditions(data: &ShipSelectionData) -> Vec<i32> {
    filtered_candidates(data)
        .into_iter()
        .skip(data.state.page * 10)
        .take(10)
        .map(|ship| ship.cond)
        .collect()
}

fn reset_ship_selection(data: &mut ShipSelectionData, fleet: Option<u32>, slot: u32) {
    let excluded_ship_id = fleet
        .and_then(|fleet| fleet.checked_sub(1))
        .and_then(|fleet| data.fleets.get(fleet as usize))
        .and_then(|ships| ships.get(slot.saturating_sub(1) as usize))
        .copied();
    data.state = ShipSelectionState {
        excluded_ship_id,
        ..ShipSelectionState::default()
    };
}

fn update_page(data: &mut ShipSelectionData, action: ShipPageAction) {
    let item_count = filtered_candidates(data).len();
    let last_page = item_count.saturating_sub(1) / 10;
    data.state.page = match action {
        ShipPageAction::First => 0,
        ShipPageAction::Previous => data.state.page.saturating_sub(1),
        ShipPageAction::Next => (data.state.page + 1).min(last_page),
        ShipPageAction::Last => last_page,
        ShipPageAction::Number(slot) => {
            let first_visible = if last_page < 5 {
                0
            } else {
                data.state.page.saturating_sub(2).min(last_page - 4)
            };
            (first_visible + slot as usize).min(last_page)
        }
    };
}

/// Track the controls which change the visible rows of the composition ship
/// picker. Returns true when the overlay should be redrawn.
pub(crate) fn update_ship_selection(app: &tauri::AppHandle, event: &UiEvent) -> bool {
    let app_state = app.state::<AppState>();
    let mut data = crate::lock_or_recover(&app_state.overlay.ship_selection, "ship_selection");
    match event {
        UiEvent::FleetChangeStart { slot } => {
            let fleet =
                *crate::lock_or_recover(&app_state.navigation.current_fleet, "current_fleet");
            reset_ship_selection(&mut data, fleet, *slot);
            true
        }
        UiEvent::ShipFilterChange { filter } => {
            if *filter == ShipFilter::Operation {
                data.state.operation_only = !data.state.operation_only;
            } else {
                data.state.filter = *filter;
            }
            data.state.page = 0;
            true
        }
        UiEvent::ShipSort => {
            data.state.sort = data.state.sort.next();
            data.state.page = 0;
            true
        }
        UiEvent::ShipListPage { action } => {
            update_page(&mut data, *action);
            true
        }
        _ => false,
    }
}

/// Reconcile the shared Nozaki (15-minute) and anchorage-repair (20-minute)
/// countdowns after an observed game-state update.
pub(crate) fn sync(app: &tauri::AppHandle, game_state: &GameStateInner, reason: SyncReason) {
    crate::ship_selector::invalidate(app);
    let fleets = snapshot_fleets(game_state);
    let candidates = snapshot_candidates(game_state);
    let fleet_ship_ids = game_state.profile.fleets.clone();
    let fleet_conds = fleets
        .iter()
        .map(|ships| ships.iter().map(|ship| ship.cond).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let nozaki = fleets
        .iter()
        .enumerate()
        .map(|(index, ships)| detect_nozaki(index + 1, ships))
        .collect::<Vec<_>>();
    let repair = fleets
        .iter()
        .enumerate()
        .map(|(index, ships)| detect_repair(index + 1, ships))
        .collect::<Vec<_>>();

    let observed_at = chrono::Utc::now().timestamp_millis();
    let app_state = app.state::<AppState>();
    *crate::lock_or_recover(&app_state.overlay.fleet_conds, "fleet_conds") = fleet_conds;
    {
        let mut data = crate::lock_or_recover(&app_state.overlay.ship_selection, "ship_selection");
        data.candidates = candidates;
        data.fleets = fleet_ship_ids;
    }
    let mut guard = crate::lock_or_recover(&app_state.overlay.support_timers, "support_timers");
    let previous = guard.clone();
    let next = SupportTimers {
        nozaki: reconcile_mechanism(
            &previous.nozaki,
            nozaki,
            observed_at,
            SUPPLY_INTERVAL_MS,
            reason,
        ),
        repair: reconcile_mechanism(
            &previous.repair,
            repair,
            observed_at,
            REPAIR_INTERVAL_MS,
            reason,
        ),
    };
    *guard = next.clone();
    drop(guard);

    if previous != next {
        if let Err(error) =
            crate::settings::persist_json(app, crate::settings::SUPPORT_TIMERS, &next)
        {
            log::warn!("[SupportTimer] failed to persist timers: {}", error);
        }
    }
    refresh_overlay(app);
}

fn should_show(
    screen: Screen,
    fleet: Option<u32>,
    fleet_item_count: usize,
    candidate_count: usize,
) -> bool {
    (screen == Screen::FleetComposition
        && fleet.is_some_and(|fleet| (1..=FLEET_COUNT as u32).contains(&fleet))
        && fleet_item_count > 0)
        || (screen == Screen::ShipSelection && candidate_count > 0)
}

#[derive(Serialize)]
struct OverlayTimer {
    kind: &'static str,
    deadline_ms: i64,
    ship_name: String,
    effect: String,
    target_count: usize,
}

fn overlay_timers(state: &SupportTimers, fleet_index: usize) -> Vec<OverlayTimer> {
    let mut timers = Vec::with_capacity(2);
    if let (Some(deadline_ms), Some(info)) = (
        state.nozaki.deadline_ms,
        state.nozaki.fleets.get(fleet_index).cloned().flatten(),
    ) {
        timers.push(OverlayTimer {
            kind: "supply",
            deadline_ms,
            ship_name: info.ship_name,
            effect: info.effect,
            target_count: info.target_count,
        });
    }
    if let (Some(deadline_ms), Some(info)) = (
        state.repair.deadline_ms,
        state.repair.fleets.get(fleet_index).cloned().flatten(),
    ) {
        timers.push(OverlayTimer {
            kind: "repair",
            deadline_ms,
            ship_name: info.ship_name,
            effect: info.effect,
            target_count: info.target_count,
        });
    }
    timers
}

/// Apply current screen/fleet visibility to the click-through game overlay.
pub(crate) fn refresh_overlay(app: &tauri::AppHandle) {
    let app_state = app.state::<AppState>();
    let inferred_screen =
        *crate::lock_or_recover(&app_state.navigation.current_screen, "current_screen");
    if crate::equipment_bonus::may_observe(inferred_screen) {
        let stars = if app_state
            .prefs
            .equipment_bonus_enabled
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            crate::equipment_bonus::stars()
        } else {
            vec![]
        };
        if stars.is_empty() {
            hide_overlay(app);
        } else if let Err(error) = show_overlay(app, &[], &[], &[], false, &stars) {
            log::warn!("[EquipmentBonus] failed to show: {error}");
        }
        return;
    }
    let candidate_conditions =
        crate::lock_or_recover(&app_state.overlay.selector, "selector").conditions();
    let verified_fleet =
        crate::lock_or_recover(&app_state.overlay.selector, "selector").fleet_view();
    let mut screen =
        crate::ship_selector::overlay_screen(inferred_screen, !candidate_conditions.is_empty());
    if candidate_conditions.is_empty()
        && verified_fleet.is_some()
        && crate::ship_selector::may_observe(inferred_screen)
    {
        screen = Screen::FleetComposition;
    }
    let fleet = verified_fleet
        .as_ref()
        .map(|v| v.fleet)
        .or(*crate::lock_or_recover(
            &app_state.navigation.current_fleet,
            "current_fleet",
        ));
    let state = crate::lock_or_recover(&app_state.overlay.support_timers, "support_timers").clone();
    let timers = (screen == Screen::FleetComposition)
        .then_some(fleet)
        .flatten()
        .and_then(|fleet| fleet.checked_sub(1))
        .map(|index| overlay_timers(&state, index as usize))
        .unwrap_or_default();
    let mut conditions = (screen == Screen::FleetComposition)
        .then_some(fleet)
        .flatten()
        .and_then(|fleet| fleet.checked_sub(1))
        .and_then(|index| {
            crate::lock_or_recover(&app_state.overlay.fleet_conds, "fleet_conds")
                .get(index as usize)
                .cloned()
        })
        .unwrap_or_default();
    if screen == Screen::FleetComposition {
        if let Some(ref view) = verified_fleet {
            conditions = view.rows.iter().map(|row| row.cond).collect();
        } else if crate::lock_or_recover(&app_state.overlay.fleet_conds, "fleet_conds")
            .get(2)
            .is_some_and(|ships| ships.len() > 6)
        {
            // Seven-ship mode permits wheel-based fleet changes too. Do not
            // fall back to the old tab/origin guess while visual state is unknown.
            conditions.clear();
        }
    }

    let visible_timers = if app_state
        .prefs
        .support_timer_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        timers.as_slice()
    } else {
        &[]
    };
    let visible_conditions = if app_state
        .prefs
        .fleet_cond_enabled
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        conditions.as_slice()
    } else {
        &[]
    };
    // Never use the legacy coordinate-only candidate estimate for row labels.
    let visible_candidate_conditions = if screen == Screen::ShipSelection
        && app_state
            .prefs
            .fleet_cond_enabled
            .load(std::sync::atomic::Ordering::Relaxed)
    {
        candidate_conditions.as_slice()
    } else {
        &[]
    };

    if should_show(
        screen,
        fleet,
        visible_timers.len() + visible_conditions.len(),
        visible_candidate_conditions.len(),
    ) {
        if let Err(error) = show_overlay(
            app,
            visible_timers,
            visible_conditions,
            visible_candidate_conditions,
            verified_fleet.is_some() && !visible_conditions.is_empty(),
            &[],
        ) {
            log::warn!("[SupportTimer] failed to show overlay: {}", error);
        }
    } else {
        hide_overlay(app);
    }
}

/// Re-read fleet data whenever navigation enters the composition screen. The
/// delayed pass covers the game's screen animation and restores an overlay
/// that was hidden while the user was at the homeport.
pub(crate) fn refresh_after_navigation(app: &tauri::AppHandle) {
    refresh_overlay(app);
    let screen = *crate::lock_or_recover(
        &app.state::<AppState>().navigation.current_screen,
        "current_screen",
    );
    if !matches!(screen, Screen::FleetComposition | Screen::ShipSelection) {
        return;
    }

    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(tokio::time::Duration::from_millis(150)).await;
        let game_state = app.state::<crate::api::models::GameState>();
        let state = game_state.inner.read().await;
        sync(&app, &state, SyncReason::Observe);
    });
}

fn position_overlay(app: &tauri::AppHandle) -> Result<(), String> {
    let game_window = app.get_window("game").ok_or("Game window not found")?;
    let inner_pos = game_window.inner_position().map_err(|e| e.to_string())?;
    let scale = game_window.scale_factor().unwrap_or(1.0);
    let zoom = *crate::lock_or_recover(&app.state::<AppState>().overlay.game_zoom, "game_zoom");

    let dx = 0;
    let dy = (CONTROL_BAR_HEIGHT * zoom * scale).round() as i32;
    #[cfg(target_os = "macos")]
    let (dx, dy) = (dx + (6.0 * scale) as i32, dy + (30.0 * scale) as i32);
    let width = (GAME_WIDTH * zoom * scale).round().max(1.0) as u32;
    let height = (GAME_HEIGHT * zoom * scale).round().max(1.0) as u32;

    for (window_label, webview_label) in [
        ("nozaki-timer", "nozaki-timer-content"),
        ("fleet-status", "fleet-status-content"),
    ] {
        let window = app
            .get_window(window_label)
            .ok_or("Overlay window not found")?;
        window
            .set_position(tauri::PhysicalPosition::new(
                inner_pos.x + dx,
                inner_pos.y + dy,
            ))
            .map_err(|e| e.to_string())?;
        window
            .set_size(tauri::PhysicalSize::new(width, height))
            .map_err(|e| e.to_string())?;
        if let Some(webview) = app.get_webview(webview_label) {
            webview
                .set_size(tauri::PhysicalSize::new(width, height))
                .map_err(|e| e.to_string())?;
            webview.set_zoom(zoom).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn show_overlay(
    app: &tauri::AppHandle,
    timers: &[OverlayTimer],
    conditions: &[i32],
    candidate_conditions: &[i32],
    verified_fleet: bool,
    bonus_stars: &[crate::equipment_bonus::Star],
) -> Result<(), String> {
    position_overlay(app)?;
    show_timer_layer(app, timers)?;
    let candidate_revision = crate::ship_selector::input_revision();
    if !candidate_conditions.is_empty()
        && crate::lock_or_recover(&app.state::<AppState>().overlay.selector, "selector")
            .conditions()
            != candidate_conditions
    {
        hide_visual_overlay(app);
        return Ok(());
    }
    if verified_fleet
        && crate::lock_or_recover(&app.state::<AppState>().overlay.selector, "selector")
            .fleet_view()
            .map(|view| view.rows.iter().map(|row| row.cond).collect::<Vec<_>>())
            .as_deref()
            != Some(conditions)
    {
        hide_visual_overlay(app);
        return Ok(());
    }
    if !bonus_stars.is_empty() && crate::equipment_bonus::stars() != bonus_stars {
        hide_visual_overlay(app);
        return Ok(());
    }
    crate::ship_selector::mark_visible(
        !candidate_conditions.is_empty() || verified_fleet || !bonus_stars.is_empty(),
    );
    let webview = app
        .get_webview("fleet-status-content")
        .ok_or("Support timer webview not found")?;
    let data = serde_json::to_string(&[] as &[OverlayTimer]).map_err(|e| e.to_string())?;
    let conds = serde_json::to_string(conditions).map_err(|e| e.to_string())?;
    let candidate_conds = serde_json::to_string(candidate_conditions).map_err(|e| e.to_string())?;
    let stars = serde_json::to_string(bonus_stars).map_err(|e| e.to_string())?;
    webview
        .eval(format!(
            "window.showFleetStatus({data}, {conds}, {candidate_conds}, {verified_fleet}); window.showEquipmentBonusStars && window.showEquipmentBonusStars({stars})"
        ))
        .map_err(|e| e.to_string())?;
    let window = app
        .get_window("fleet-status")
        .ok_or("Support timer window not found")?;
    window.show().map_err(|e| e.to_string())?;
    #[cfg(target_os = "windows")]
    {
        // The input hook hides HWND directly, without changing Tao's cached
        // visible flag. A subsequent Tauri show() alone may therefore be a no-op.
        // Reassert native visibility without activating the overlay.
        let hwnd = window.hwnd().map_err(|e| e.to_string())?.0;
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindowAsync(
                hwnd,
                windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE,
            );
        }
    }
    if (!candidate_conditions.is_empty() || verified_fleet || !bonus_stars.is_empty())
        && candidate_revision != crate::ship_selector::input_revision()
    {
        hide_visual_overlay(app);
        return Ok(());
    }
    app.state::<AppState>()
        .overlay
        .support_timer_visible
        .store(true, std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

// Timer visibility is independent of short-lived recognition revisions.
fn show_timer_layer(app: &tauri::AppHandle, timers: &[OverlayTimer]) -> Result<(), String> {
    let window = app
        .get_window("nozaki-timer")
        .ok_or("Timer window not found")?;
    if timers.is_empty() {
        window.hide().map_err(|e| e.to_string())?;
    } else {
        let data = serde_json::to_string(timers).map_err(|e| e.to_string())?;
        app.get_webview("nozaki-timer-content")
            .ok_or("Timer webview not found")?
            .eval(format!("window.showFleetStatus({data}, [], [], false)"))
            .map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
    }
    app.state::<AppState>()
        .overlay
        .support_timer_visible
        .store(!timers.is_empty(), std::sync::atomic::Ordering::Relaxed);
    Ok(())
}

fn hide_visual_overlay(app: &tauri::AppHandle) {
    crate::ship_selector::mark_visible(false);
    if let Some(window) = app.get_window("fleet-status") {
        let _ = window.hide();
    }
}

fn hide_overlay(app: &tauri::AppHandle) {
    hide_visual_overlay(app);
    if let Some(window) = app.get_window("nozaki-timer") {
        let _ = window.hide();
    }
    app.state::<AppState>()
        .overlay
        .support_timer_visible
        .store(false, std::sync::atomic::Ordering::Relaxed);
}

pub(crate) fn reposition_overlay(app: &tauri::AppHandle) {
    if !app
        .state::<AppState>()
        .overlay
        .support_timer_visible
        .load(std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }
    if let Err(error) = position_overlay(app) {
        log::warn!("[SupportTimer] failed to reposition overlay: {}", error);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ship(instance_id: i32, master_id: i32) -> FleetShipSnapshot {
        FleetShipSnapshot {
            instance_id,
            master_id,
            repair_facilities: 0,
            cond: 49,
        }
    }

    fn ship_with_facilities(
        instance_id: i32,
        master_id: i32,
        repair_facilities: usize,
    ) -> FleetShipSnapshot {
        FleetShipSnapshot {
            instance_id,
            master_id,
            repair_facilities,
            cond: 49,
        }
    }

    fn candidate(
        instance_id: i32,
        sort_id: i32,
        stype: i32,
        lv: i32,
        hp: i32,
        maxhp: i32,
        ndock_time: i64,
        cond: i32,
        sally_area: i32,
    ) -> ShipCandidateSnapshot {
        ShipCandidateSnapshot {
            instance_id,
            sort_id,
            stype,
            lv,
            hp,
            maxhp,
            ndock_time,
            cond,
            sally_area,
        }
    }

    #[test]
    fn candidate_sort_cycle_matches_the_game_controls() {
        let mut data = ShipSelectionData {
            candidates: vec![
                candidate(100, 30, 2, 99, 30, 30, 0, 40, 0),
                candidate(101, 10, 2, 99, 10, 30, 2_000, 50, 2),
                candidate(102, 20, 11, 120, 20, 40, 1_000, 60, 1),
            ],
            ..ShipSelectionData::default()
        };

        let ids = |data: &ShipSelectionData| {
            filtered_candidates(data)
                .into_iter()
                .map(|ship| ship.instance_id)
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(&data), vec![102, 101, 100]);

        data.state.sort = data.state.sort.next();
        assert_eq!(data.state.sort, ShipSortMode::ShipOrder);
        assert_eq!(ids(&data), vec![101, 102, 100]);
        data.state.sort = data.state.sort.next();
        assert_eq!(data.state.sort, ShipSortMode::New);
        assert_eq!(ids(&data), vec![102, 101, 100]);
        data.state.sort = data.state.sort.next().next();
        assert_eq!(data.state.sort, ShipSortMode::RepairTime);
        assert_eq!(ids(&data), vec![101, 102, 100]);
    }

    #[test]
    fn candidate_filters_exclusion_and_pages_keep_rows_aligned() {
        let mut data = ShipSelectionData {
            candidates: (0..61)
                .map(|index| {
                    candidate(
                        100 + index,
                        index,
                        if index == 60 { 11 } else { 2 },
                        100 - index,
                        30,
                        30,
                        0,
                        index,
                        if index % 2 == 0 { 1 } else { 0 },
                    )
                })
                .collect(),
            ..ShipSelectionData::default()
        };
        data.state.filter = ShipFilter::Destroyer;
        data.state.operation_only = true;
        data.state.excluded_ship_id = Some(100);
        assert_eq!(filtered_candidates(&data).len(), 29);

        data.state.operation_only = false;
        data.state.excluded_ship_id = None;
        data.state.page = 4;
        update_page(&mut data, ShipPageAction::Number(0));
        assert_eq!(data.state.page, 1);
        assert_eq!(candidate_conditions(&data).len(), 10);
        update_page(&mut data, ShipPageAction::Last);
        assert_eq!(data.state.page, 5);
        assert_eq!(candidate_conditions(&data).len(), 10);
    }

    #[test]
    fn nozaki_works_as_flagship_or_second_ship() {
        assert_eq!(
            detect_nozaki(1, &[ship(10, NOZAKI_ID), ship(20, 1), ship(30, 2)])
                .map(|value| value.effect),
            Some("給糧 COND+2".to_string())
        );
        assert_eq!(
            detect_nozaki(2, &[ship(20, 1), ship(10, NOZAKI_KAI_ID), ship(30, 2)])
                .map(|value| value.effect),
            Some("給糧 COND+3".to_string())
        );
        assert!(detect_nozaki(3, &[ship(20, 1), ship(30, 2), ship(10, NOZAKI_ID)]).is_none());
        assert!(detect_nozaki(4, &[ship(10, NOZAKI_ID)]).is_none());
    }

    #[test]
    fn akashi_repair_range_is_two_plus_repair_facilities() {
        let info = detect_repair(
            1,
            &[
                ship_with_facilities(10, AKASHI_KAI_ID, 2),
                ship(20, 1),
                ship(30, 2),
                ship(40, 3),
                ship(50, 4),
            ],
        )
        .unwrap();
        assert_eq!(info.target_count, 4);
        assert_eq!(info.effect, "泊地修理 上位4隻");
        assert!(detect_repair(2, &[ship(10, NOZAKI_ID), ship(20, 1)]).is_none());
    }

    #[test]
    fn akashi_and_asahi_pair_adds_second_ship_facilities() {
        let info = detect_repair(
            1,
            &[
                ship_with_facilities(10, AKASHI_KAI_ID, 1),
                ship_with_facilities(20, ASAHI_KAI_ID, 2),
                ship(30, 2),
                ship(40, 3),
                ship(50, 4),
            ],
        )
        .unwrap();
        assert_eq!(info.target_count, 5);
    }

    #[test]
    fn common_timer_resets_for_manual_composition_change() {
        let first = vec![
            detect_nozaki(1, &[ship(10, NOZAKI_ID), ship(20, 1)]),
            detect_nozaki(2, &[ship(30, NOZAKI_ID), ship(40, 1)]),
            None,
            None,
        ];
        let started = reconcile_mechanism(
            &MechanismTimer::default(),
            first.clone(),
            1_000,
            SUPPLY_INTERVAL_MS,
            SyncReason::CompositionChange,
        );
        assert_eq!(started.deadline_ms, Some(1_000 + SUPPLY_INTERVAL_MS));

        let changed = vec![
            detect_nozaki(1, &[ship(10, NOZAKI_ID), ship(21, 1)]),
            first[1].clone(),
            None,
            None,
        ];
        let reset = reconcile_mechanism(
            &started,
            changed,
            2_000,
            SUPPLY_INTERVAL_MS,
            SyncReason::CompositionChange,
        );
        assert_eq!(reset.deadline_ms, Some(2_000 + SUPPLY_INTERVAL_MS));
        assert_ne!(reset.deadline_ms, started.deadline_ms);
    }

    #[test]
    fn remodel_and_equipment_observations_do_not_reset_timer() {
        let base = vec![
            detect_nozaki(1, &[ship(10, NOZAKI_ID), ship(20, 1)]),
            None,
            None,
            None,
        ];
        let started = reconcile_mechanism(
            &MechanismTimer::default(),
            base,
            1_000,
            SUPPLY_INTERVAL_MS,
            SyncReason::Observe,
        );
        let remodeled = vec![
            detect_nozaki(1, &[ship(10, NOZAKI_KAI_ID), ship(20, 1)]),
            None,
            None,
            None,
        ];
        let unchanged = reconcile_mechanism(
            &started,
            remodeled,
            2_000,
            SUPPLY_INTERVAL_MS,
            SyncReason::Observe,
        );
        assert_eq!(unchanged.deadline_ms, started.deadline_ms);
        assert_eq!(unchanged.fleets[0].as_ref().unwrap().effect, "給糧 COND+3");
    }

    #[test]
    fn composition_reentry_observation_keeps_running_deadline() {
        let fleets = vec![
            detect_nozaki(1, &[ship(10, NOZAKI_ID), ship(20, 1)]),
            None,
            None,
            None,
        ];
        let started = reconcile_mechanism(
            &MechanismTimer::default(),
            fleets.clone(),
            1_000,
            SUPPLY_INTERVAL_MS,
            SyncReason::Observe,
        );
        let reentered = reconcile_mechanism(
            &started,
            fleets,
            60_000,
            SUPPLY_INTERVAL_MS,
            SyncReason::Observe,
        );

        assert_eq!(reentered.deadline_ms, started.deadline_ms);
    }

    #[test]
    fn due_port_refresh_starts_the_next_period() {
        let fleets = vec![
            detect_repair(1, &[ship(10, AKASHI_ID), ship(20, 1)]),
            None,
            None,
            None,
        ];
        let started = reconcile_mechanism(
            &MechanismTimer::default(),
            fleets.clone(),
            1_000,
            REPAIR_INTERVAL_MS,
            SyncReason::Observe,
        );
        let early = reconcile_mechanism(
            &started,
            fleets.clone(),
            2_000,
            REPAIR_INTERVAL_MS,
            SyncReason::PortRefresh,
        );
        assert_eq!(early.deadline_ms, started.deadline_ms);

        let refreshed_at = started.deadline_ms.unwrap() + 5_000;
        let next = reconcile_mechanism(
            &started,
            fleets,
            refreshed_at,
            REPAIR_INTERVAL_MS,
            SyncReason::PortRefresh,
        );
        assert_eq!(next.deadline_ms, Some(refreshed_at + REPAIR_INTERVAL_MS));
    }

    #[test]
    fn fleet_status_is_visible_for_composition_ships() {
        assert!(should_show(Screen::FleetComposition, Some(1), 6, 0));
        assert!(should_show(Screen::FleetComposition, Some(4), 1, 0));
        assert!(!should_show(Screen::FleetComposition, Some(5), 1, 0));
        assert!(!should_show(Screen::ShipSelection, Some(3), 0, 0));
        assert!(!should_show(Screen::ShipSelection, Some(3), 1, 0));
        assert!(!should_show(Screen::FleetComposition, Some(3), 0, 0));
    }

    #[test]
    fn legacy_timer_is_migrated_to_third_fleet() {
        let json = r#"{"signature":"3:10,20:996","deadline_ms":901000,"ship_name":"野埼","recovery":2,"target_count":1}"#;
        let restored: SupportTimers = serde_json::from_str(json).unwrap();
        assert_eq!(restored.nozaki.deadline_ms, Some(901000));
        assert_eq!(
            restored.nozaki.fleets[2].as_ref().unwrap().effect,
            "給糧 COND+2"
        );
        assert!(restored.nozaki.fleets[0].is_none());
    }
}
