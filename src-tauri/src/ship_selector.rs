//! Passive, fail-closed COND overlay for the composition ship picker.
//! No game script injection or synthesized input. References are generated only
//! from the separately isolated offline client and pinned to its cached bundle.
use image::RgbaImage;
use md5::Digest;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};
use tauri::Manager;

#[derive(Clone, Debug, Deserialize)]
struct Template {
    group: String,
    value: u16,
    samples: Vec<[u16; 5]>,
}
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct PageTemplate {
    page: usize,
    mask: Vec<usize>,
}
#[derive(Clone, Debug, Deserialize)]
pub(crate) struct References {
    schema: u32,
    client_md5: String,
    templates: Vec<Template>,
    pages: Vec<PageTemplate>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Selection {
    pub filters: [bool; 8],
    pub sort: u16,
    pub tag: u16,
    /// Zero based; read from the selected page numeral, never counted clicks.
    pub page: usize,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row {
    pub id: i32,
    pub cond: i32,
}
#[derive(Default)]
pub(crate) struct Tracker {
    pending: Option<(Selection, Vec<Row>)>,
    confirmed: Option<(Selection, Vec<Row>)>,
    confirmed_at: Option<std::time::Instant>,
    confirmed_revision: u64,
    fleet_pending: Option<FleetView>,
    fleet_confirmed: Option<FleetView>,
    fleet_confirmed_at: Option<std::time::Instant>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FleetView {
    pub fleet: u32,
    pub origin: usize,
    pub rows: Vec<Row>,
}
impl Tracker {
    fn observe_fleet(&mut self, value: Option<FleetView>) {
        self.fleet_confirmed = value
            .clone()
            .filter(|v| self.fleet_pending.as_ref() == Some(v));
        self.fleet_confirmed_at = self
            .fleet_confirmed
            .as_ref()
            .map(|_| std::time::Instant::now());
        self.fleet_pending = value;
    }
    pub(crate) fn fleet_view(&self) -> Option<FleetView> {
        if self.confirmed_revision != input_revision()
            || !self
                .fleet_confirmed_at
                .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(900))
        {
            return None;
        }
        self.fleet_confirmed.clone()
    }
    fn observe(&mut self, value: Option<(Selection, Vec<Row>)>) {
        self.confirmed = value.clone().filter(|v| self.pending.as_ref() == Some(v));
        self.confirmed_at = self.confirmed.as_ref().map(|_| std::time::Instant::now());
        self.pending = value;
    }
    pub(crate) fn conditions(&self) -> Vec<i32> {
        if self.confirmed_revision != INPUT_REVISION.load(AtomicOrdering::SeqCst) {
            return vec![];
        }
        if !self
            .confirmed_at
            .is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(900))
        {
            return vec![];
        }
        self.confirmed
            .as_ref()
            .map(|(_, rows)| rows.iter().map(|r| r.cond).collect())
            .unwrap_or_default()
    }
}
static INPUT_REVISION: AtomicU64 = AtomicU64::new(0);
/// Navigation is only a coarse composition-family hint. A row click can leave
/// the legacy tracker in ShipChangeConfirm after the real picker has reopened.
pub(crate) fn may_observe(screen: crate::ui_event::Screen) -> bool {
    matches!(
        screen,
        crate::ui_event::Screen::FleetComposition
            | crate::ui_event::Screen::ShipSelection
            | crate::ui_event::Screen::ShipChangeConfirm
    )
}

pub(crate) fn overlay_screen(
    inferred: crate::ui_event::Screen,
    has_verified_candidates: bool,
) -> crate::ui_event::Screen {
    if has_verified_candidates && may_observe(inferred) {
        crate::ui_event::Screen::ShipSelection
    } else {
        inferred
    }
}

pub(crate) fn input_revision() -> u64 {
    INPUT_REVISION.load(AtomicOrdering::SeqCst)
}
#[cfg(target_os = "windows")]
static OVERLAY_HWND: std::sync::atomic::AtomicPtr<std::ffi::c_void> =
    std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
static CANDIDATES_VISIBLE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
pub(crate) fn mark_visible(visible: bool) {
    CANDIDATES_VISIBLE.store(visible, AtomicOrdering::SeqCst);
}
pub(crate) fn signal_input() {
    INPUT_REVISION.fetch_add(1, AtomicOrdering::SeqCst);
    // Hide only volatile row labels before forwarding input; the timer has its own HWND.
    // No screenshot/IPC/lock is allowed inside WH_MOUSE_LL.
    #[cfg(target_os = "windows")]
    if CANDIDATES_VISIBLE.swap(false, AtomicOrdering::SeqCst) {
        let hwnd = OVERLAY_HWND.load(AtomicOrdering::SeqCst);
        if !hwnd.is_null() {
            unsafe {
                windows_sys::Win32::UI::WindowsAndMessaging::ShowWindowAsync(
                    hwnd,
                    windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
                );
            }
        }
    }
}
pub(crate) fn invalidate(app: &tauri::AppHandle) {
    signal_input();
    crate::equipment_bonus::invalidate();
    let state = app.state::<crate::AppState>();
    *crate::lock_or_recover(&state.overlay.selector, "selector") = Tracker::default();
    if let Some(view) = app.get_webview("fleet-status-content") {
        let _ = view.eval("window.clearVisualConditions ? window.clearVisualConditions() : (window.clearCandidateConditions && window.clearCandidateConditions())");
    }
}

fn score(image: &RgbaImage, template: &Template) -> Option<f64> {
    if template.samples.len() < 15 {
        return None;
    }
    let mut sum = 0u64;
    for &[x, y, r, g, b] in &template.samples {
        if x >= 1200 || y >= 720 || r > 255 || g > 255 || b > 255 {
            return None;
        }
        let pixel = image.get_pixel(x.into(), y.into());
        for (a, b) in pixel.0[..3].iter().zip([r, g, b]) {
            sum += u64::from((*a as u16).abs_diff(b));
        }
    }
    Some(sum as f64 / (template.samples.len() * 3) as f64)
}
fn classify(image: &RgbaImage, refs: &References, group: &str) -> Option<u16> {
    let mut scores = HashMap::<u16, f64>::new();
    for t in refs.templates.iter().filter(|t| t.group == group) {
        let error = score(image, t)?;
        scores
            .entry(t.value)
            .and_modify(|s| *s = s.min(error))
            .or_insert(error);
    }
    let mut ranked = scores.into_iter().collect::<Vec<_>>();
    ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
    let best = ranked.first()?;
    // Reject unknown/dimmed/hovering variants and close runner-up states.
    (best.1 <= 8.0 && ranked.get(1).is_none_or(|next| next.1 - best.1 >= 2.0)).then_some(best.0)
}
fn cyan(pixel: &image::Rgba<u8>) -> bool {
    i16::from(pixel[1]) - i16::from(pixel[0]) > 45
        && i16::from(pixel[2]) - i16::from(pixel[0]) > 45
        && pixel[1].abs_diff(pixel[2]) < 45
}
fn read_page(image: &RgbaImage, refs: &References) -> Option<usize> {
    read_numbered_page(image, &refs.pages, 737, 658)
}
pub(crate) fn read_numbered_page(
    image: &RgbaImage,
    pages: &[PageTemplate],
    left: usize,
    top: usize,
) -> Option<usize> {
    if left.checked_add(53 * 4 + 48)? > image.width() as usize
        || top.checked_add(40)? > image.height() as usize
    {
        return None;
    }
    let mut found = vec![];
    for slot in 0..5 {
        let mut actual = [false; 1920];
        for y in 0..40 {
            for x in 0..48 {
                actual[y * 48 + x] =
                    cyan(image.get_pixel((left + 53 * slot + x) as u32, (top + y) as u32));
            }
        }
        let count = actual.iter().filter(|p| **p).count();
        if count < 12 {
            continue;
        }
        let mut scores = pages
            .iter()
            .filter_map(|t| {
                if t.mask.is_empty() || t.mask.iter().any(|i| *i >= 1920) {
                    return None;
                }
                let intersection = t.mask.iter().filter(|i| actual[**i]).count();
                let error = 1.0 - 2.0 * intersection as f64 / (count + t.mask.len()) as f64;
                Some((t.page, error))
            })
            .collect::<Vec<_>>();
        scores.sort_by(|a, b| a.1.total_cmp(&b.1));
        let best = scores.first()?;
        if best.0 == 0 || best.1 > 0.18 || scores.get(1).is_some_and(|n| n.1 - best.1 < 0.07) {
            return None;
        }
        found.push(best.0 - 1);
    }
    (found.len() == 1).then(|| found[0])
}
pub(crate) fn recognize(image: &RgbaImage, refs: &References) -> Option<Selection> {
    if image.dimensions() != (1200, 720) || refs.schema != 1 {
        return None;
    }
    classify(image, refs, "guard")?;
    let mut filters = [false; 8];
    for (i, f) in filters.iter_mut().enumerate() {
        *f = classify(image, refs, &format!("filter{i}"))? == 1;
    }
    let sort = classify(image, refs, "sort")?;
    let tag = classify(image, refs, "tag")?;
    if !(1..=6).contains(&sort) || !(1..=3).contains(&tag) {
        return None;
    }
    Some(Selection {
        filters,
        sort,
        tag,
        page: read_page(image, refs)?,
    })
}

/// Read the actual active fleet tab and slot-number emblems. Wheel events can
/// change both fleet and origin, so neither is inferred by counting input.
fn recognize_fleet(
    image: &RgbaImage,
    refs: &References,
    fleets: &[Vec<i32>],
    ships: &HashMap<i32, crate::api::models::ShipInfo>,
) -> Option<FleetView> {
    if image.dimensions() != (1200, 720) || refs.schema != 1 {
        return None;
    }
    let fleet = u32::from(classify(image, refs, "fleet-selected")?);
    if !(1..=4).contains(&fleet) {
        return None;
    }
    let ids = fleets.get(fleet as usize - 1)?;
    let origin = match classify(image, refs, "fleet-slot0")? {
        1 => 0,
        3 if fleet == 3 && ids.len() == 7 => 2,
        _ => return None,
    };
    let rows = fleet_rows(fleet, origin, ids, ships)?;
    let numbers = (0..rows.len())
        .map(|slot| classify(image, refs, &format!("fleet-slot{slot}")))
        .collect::<Vec<_>>();
    if !fleet_numbers_match(origin, &numbers) {
        return None;
    }
    Some(FleetView {
        fleet,
        origin,
        rows,
    })
}

fn fleet_numbers_match(origin: usize, numbers: &[Option<u16>]) -> bool {
    let mut matched = 0;
    for (slot, number) in numbers.iter().enumerate() {
        match number {
            Some(number) if usize::from(*number) == origin + slot + 1 => matched += 1,
            // PREV overlaps the upper-right emblem; damage smoke from the left
            // card can cover right-column emblems. Do not guess their numbers.
            None if slot % 2 == 1 => {}
            // Every left-column anchor must match, and any readable right
            // number that contradicts the expected layout rejects the frame.
            _ => return false,
        }
    }
    !numbers.is_empty() && matched >= numbers.len().min(3)
}

fn fleet_rows(
    fleet: u32,
    origin: usize,
    ids: &[i32],
    ships: &HashMap<i32, crate::api::models::ShipInfo>,
) -> Option<Vec<Row>> {
    if ids.is_empty()
        || ids.len() > 7
        || (ids.len() > 6 && fleet != 3)
        || (origin != 0 && !(fleet == 3 && ids.len() == 7 && origin == 2))
    {
        return None;
    }
    ids.iter()
        .skip(origin)
        .take(6)
        .map(|id| {
            let ship = ships.get(id)?;
            (0..=100).contains(&ship.cond).then_some(Row {
                id: *id,
                cond: ship.cond,
            })
        })
        .collect()
}
fn category(stype: i32) -> Option<usize> {
    Some(match stype {
        8 | 9 | 10 | 12 => 0,
        7 | 11 | 18 => 1,
        5 | 6 => 2,
        3 | 4 | 21 => 3,
        2 => 4,
        1 => 5,
        13 | 14 => 6,
        15 | 16 | 17 | 19 | 20 | 22 => 7,
        _ => return None,
    })
}
pub(crate) fn rows(
    ships: &HashMap<i32, crate::api::models::ShipInfo>,
    selection: &Selection,
) -> Option<Vec<Row>> {
    let mut ships = ships
        .iter()
        .filter(|(_, s)| category(s.stype).is_some_and(|i| selection.filters[i]))
        .filter(|(_, s)| match selection.tag {
            1 => true,
            2 => s.sally_area > 0,
            3 => s.sally_area == 0,
            _ => false,
        })
        .collect::<Vec<_>>();
    // ShipUtil.sort (6.2.5.1). The candidate collection includes the current ship.
    ships.sort_by(|(aid, a), (bid, b)| {
        let tie = || a.sort_id.cmp(&b.sort_id).then_with(|| aid.cmp(bid));
        match selection.sort {
            1 => b.lv.cmp(&a.lv).then_with(tie),
            2 => a
                .sort_id
                .cmp(&b.sort_id)
                .then_with(|| b.lv.cmp(&a.lv))
                .then_with(|| aid.cmp(bid)),
            3 => bid.cmp(aid),
            4 => (a.hp as f64 / a.maxhp as f64)
                .partial_cmp(&(b.hp as f64 / b.maxhp as f64))
                .unwrap_or(Ordering::Equal)
                .then_with(tie),
            5 => b.ndock_time.cmp(&a.ndock_time).then_with(tie),
            6 => b.cond.cmp(&a.cond).then_with(tie),
            _ => Ordering::Equal,
        }
    });
    if !(1..=6).contains(&selection.sort)
        || ships
            .iter()
            .any(|(_, s)| s.sort_id <= 0 || s.maxhp <= 0 || !(0..=100).contains(&s.cond))
    {
        return None;
    }
    let start = selection.page.checked_mul(10)?;
    if start >= ships.len() {
        return None;
    }
    Some(
        ships
            .into_iter()
            .skip(start)
            .take(10)
            .map(|(id, s)| Row {
                id: *id,
                cond: s.cond,
            })
            .collect(),
    )
}

#[cfg(target_os = "windows")]
pub(crate) fn start(app: tauri::AppHandle) {
    OVERLAY_HWND.store(
        app.get_window("fleet-status")
            .and_then(|w| w.hwnd().ok())
            .map(|h| h.0)
            .unwrap_or(std::ptr::null_mut()),
        AtomicOrdering::SeqCst,
    );
    static GENERATION: AtomicU64 = AtomicU64::new(0);
    let generation = GENERATION.fetch_add(1, AtomicOrdering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        let Ok(dir) = app.path().app_local_data_dir() else {
            return;
        };
        let pack_path = dir.join("local/selector-templates.json");
        let mut loaded = None;
        let mut checked = None;
        let mut previous_input = INPUT_REVISION.load(AtomicOrdering::SeqCst);
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(180)).await;
            if GENERATION.load(AtomicOrdering::SeqCst) != generation {
                break;
            }
            let Some(window) = app.get_window("game") else {
                break;
            };
            let state = app.state::<crate::AppState>();
            let screen =
                *crate::lock_or_recover(&state.navigation.current_screen, "current_screen");
            let enabled = state.prefs.fleet_cond_enabled.load(AtomicOrdering::Relaxed);
            if !enabled || !may_observe(screen) {
                *crate::lock_or_recover(&state.overlay.selector, "selector") = Tracker::default();
                continue;
            }
            let input = INPUT_REVISION.load(AtomicOrdering::SeqCst);
            if input != previous_input {
                invalidate(&app);
                previous_input = INPUT_REVISION.load(AtomicOrdering::SeqCst);
                continue;
            }
            let bundle = dir.join("local/cache/kcs2/js/main.js");
            let stamp = (
                std::fs::metadata(&pack_path)
                    .ok()
                    .and_then(|m| m.modified().ok()),
                std::fs::metadata(&bundle)
                    .ok()
                    .and_then(|m| m.modified().ok()),
            );
            if checked != Some(stamp) {
                checked = Some(stamp);
                *crate::lock_or_recover(&state.overlay.selector, "selector") = Tracker::default();
                loaded = std::fs::read(&pack_path)
                    .ok()
                    .filter(|v| v.len() < 8_000_000)
                    .and_then(|v| serde_json::from_slice::<References>(&v).ok())
                    .filter(|r| {
                        std::fs::read(&bundle)
                            .ok()
                            .is_some_and(|b| format!("{:x}", md5::Md5::digest(b)) == r.client_md5)
                    });
                if loaded.is_none() {
                    log::warn!("[ShipSelector] Missing/incompatible local image references; candidate COND hidden");
                }
            }
            let Some(ref refs) = loaded else {
                invalidate(&app);
                previous_input = INPUT_REVISION.load(AtomicOrdering::SeqCst);
                continue;
            };
            // PrintWindow reads only this HWND and excludes separate overlay windows.
            let capture = tokio::task::spawn_blocking(move || {
                crate::game_window::capture_selector_image(&window)
            })
            .await;
            let image = capture.ok().and_then(Result::ok);
            let selection = image.as_ref().and_then(|img| recognize(img, refs));
            let game = app.state::<crate::api::models::GameState>();
            let inner = game.inner.read().await;
            let value = selection.and_then(|s| rows(&inner.profile.ships, &s).map(|r| (s, r)));
            let fleet_value = if value.is_none() {
                image.as_ref().and_then(|img| {
                    recognize_fleet(img, refs, &inner.profile.fleets, &inner.profile.ships)
                })
            } else {
                None
            };
            let mut tracker = crate::lock_or_recover(&state.overlay.selector, "selector");
            if input != INPUT_REVISION.load(AtomicOrdering::SeqCst) {
                *tracker = Tracker::default();
            } else {
                tracker.observe(value);
                tracker.observe_fleet(fleet_value);
                tracker.confirmed_revision = input;
            }
            drop(tracker);
            drop(inner);
            crate::nozaki_timer::refresh_overlay(&app);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fleet_occlusion_requires_independent_matching_anchors() {
        assert!(fleet_numbers_match(
            2,
            &[Some(3), None, Some(5), Some(6), Some(7)]
        ));
        assert!(fleet_numbers_match(
            0,
            &[Some(1), Some(2), Some(3), Some(4), Some(5), None]
        ));
        assert!(!fleet_numbers_match(
            0,
            &[Some(1), Some(2), None, Some(4), Some(5), None]
        ));
        assert!(!fleet_numbers_match(
            2,
            &[Some(3), Some(2), Some(5), Some(6), Some(7)]
        ));
        assert!(!fleet_numbers_match(0, &[Some(1), None, Some(3), None]));
        assert!(!fleet_numbers_match(0, &[Some(1), None]));
        assert!(fleet_numbers_match(0, &[Some(1)]));
        assert!(!fleet_numbers_match(0, &[]));
        assert!(!fleet_numbers_match(0, &[None; 6]));
    }
    #[test]
    #[ignore = "requires private Windows screenshots with PREV arrow and damage smoke"]
    fn live_fleet_arrow_and_smoke_frames() {
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join("com.eo.kancolle-browser/local");
        let refs: References =
            serde_json::from_slice(&std::fs::read(dir.join("selector-templates.json")).unwrap())
                .unwrap();
        // Synthetic IDs/COND isolate image gating from private API data.
        let ships = (1..=7).map(|id| (id, ship(id, 1, id * 10))).collect();
        let fleets = vec![
            vec![1, 2, 3, 4, 5, 6],
            vec![1, 2, 3, 4, 5, 6],
            vec![1, 2, 3, 4, 5, 6, 7],
            vec![1, 2, 3, 4, 5, 6],
        ];
        for (file, fleet, origin) in [
            (
                "20260906_215808_694_FleetComposition_action_x324_y189.png",
                3,
                2,
            ),
            (
                "20260906_215820_694_FleetComposition_action_x246_y189.png",
                4,
                0,
            ),
            (
                "20260906_215824_019_FleetComposition_action_x338_y181.png",
                2,
                0,
            ),
            (
                "20260906_215828_297_FleetComposition_action_x289_y190.png",
                4,
                0,
            ),
            (
                "20260906_215835_463_FleetComposition_action_x338_y181.png",
                3,
                0,
            ),
        ] {
            let image = image::open(dir.join("action_logs/screenshots/known").join(file))
                .unwrap()
                .to_rgba8();
            let found = recognize_fleet(&image, &refs, &fleets, &ships)
                .unwrap_or_else(|| panic!("fleet not recognized: {file}"));
            assert_eq!((found.fleet, found.origin), (fleet, origin), "{file}");
            assert_eq!(
                found.rows,
                fleet_rows(fleet, origin, &fleets[fleet as usize - 1], &ships).unwrap()
            );
            let mut dimmed = image.clone();
            for pixel in dimmed.pixels_mut() {
                for channel in &mut pixel.0[..3] {
                    *channel /= 2;
                }
            }
            assert!(
                recognize_fleet(&dimmed, &refs, &fleets, &ships).is_none(),
                "dimmed {file}"
            );
            // A confidently conflicting number is not treated as occlusion.
            let mut conflicting = image.clone();
            let wrong = refs
                .templates
                .iter()
                .find(|t| t.group == "fleet-slot3" && t.value == 7)
                .unwrap();
            for &[x, y, r, g, b] in &wrong.samples {
                conflicting.put_pixel(
                    x.into(),
                    y.into(),
                    image::Rgba([r as u8, g as u8, b as u8, 255]),
                );
            }
            assert_eq!(classify(&conflicting, &refs, "fleet-slot3"), Some(7));
            assert!(
                recognize_fleet(&conflicting, &refs, &fleets, &ships).is_none(),
                "conflict {file}"
            );
        }
    }
    #[test]
    fn seven_ship_scroll_maps_slots_without_shifting_cond_identity() {
        let ships = (1..=7)
            .map(|id| (id, ship(id, 1, 10 * id)))
            .collect::<HashMap<_, _>>();
        let ids = (1..=7).collect::<Vec<_>>();
        let top = fleet_rows(3, 0, &ids, &ships).unwrap();
        let bottom = fleet_rows(3, 2, &ids, &ships).unwrap();
        assert_eq!(
            top.iter().map(|r| r.cond).collect::<Vec<_>>(),
            [10, 20, 30, 40, 50, 60]
        );
        assert_eq!(
            bottom.iter().map(|r| r.cond).collect::<Vec<_>>(),
            [30, 40, 50, 60, 70]
        );
        assert_eq!(bottom[4].id, 7);
        assert!(fleet_rows(1, 2, &ids, &ships).is_none());
        assert!(fleet_rows(3, 1, &ids, &ships).is_none());
        assert!(fleet_rows(3, 2, &ids[..6], &ships).is_none());
        let mut tracker = Tracker::default();
        tracker.confirmed_revision = input_revision();
        let a = Some(FleetView {
            fleet: 3,
            origin: 0,
            rows: top,
        });
        tracker.observe_fleet(a.clone());
        assert!(tracker.fleet_view().is_none());
        tracker.observe_fleet(a);
        assert!(tracker.fleet_view().is_some());
        let b = Some(FleetView {
            fleet: 3,
            origin: 2,
            rows: bottom,
        });
        tracker.observe_fleet(b.clone());
        assert!(tracker.fleet_view().is_none());
        tracker.observe_fleet(b);
        assert_eq!(tracker.fleet_view().unwrap().rows[4].cond, 70);
        tracker.observe_fleet(None);
        assert!(tracker.fleet_view().is_none());
    }

    #[test]
    #[ignore = "requires private original-component fleet image fixtures"]
    fn offline_fleet_scroll_reference_frames() {
        use base64::Engine;
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../.offline-client/selector-templates.json");
        let bytes = std::fs::read(path).unwrap();
        let refs: References = serde_json::from_slice(&bytes).unwrap();
        let pack: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        let frames = pack["fleetFrames"].as_array().unwrap();
        assert_eq!(frames.len(), 5);
        let ships = (1..=7)
            .map(|id| (id, ship(id, 1, 10 * id)))
            .collect::<HashMap<_, _>>();
        let fleets = vec![
            vec![1, 2, 3, 4, 5, 6],
            vec![1, 2, 3, 4, 5, 6],
            vec![1, 2, 3, 4, 5, 6, 7],
            vec![1, 2, 3, 4, 5, 6],
        ];
        for frame in frames {
            let png = frame["png"].as_str().unwrap().split_once(',').unwrap().1;
            let image = image::load_from_memory(
                &base64::engine::general_purpose::STANDARD
                    .decode(png)
                    .unwrap(),
            )
            .unwrap()
            .to_rgba8();
            let found =
                recognize_fleet(&image, &refs, &fleets, &ships).expect("fleet image must match");
            assert_eq!(found.fleet, frame["fleet"].as_u64().unwrap() as u32);
            assert_eq!(found.origin, frame["origin"].as_u64().unwrap() as usize);
            assert_eq!(
                serde_json::to_value(found.rows.iter().map(|row| row.id).collect::<Vec<_>>())
                    .unwrap(),
                frame["slotNumbers"]
            );
            assert_eq!(
                found.rows.iter().map(|row| row.cond).collect::<Vec<_>>(),
                found.rows.iter().map(|row| row.id * 10).collect::<Vec<_>>()
            );
            let mut dimmed = image.clone();
            for pixel in dimmed.pixels_mut() {
                for channel in &mut pixel.0[..3] {
                    *channel /= 2;
                }
            }
            assert!(recognize_fleet(&dimmed, &refs, &fleets, &ships).is_none());
        }
        eprintln!("PASS: 5 original-component fleet states including third-fleet slots 3-7");
    }
    #[test]
    fn stale_confirmation_navigation_does_not_block_visual_recovery() {
        use crate::ui_event::Screen;
        for inferred in [
            Screen::FleetComposition,
            Screen::ShipSelection,
            Screen::ShipChangeConfirm,
        ] {
            assert!(may_observe(inferred));
            assert_eq!(overlay_screen(inferred, true), Screen::ShipSelection);
            assert_eq!(overlay_screen(inferred, false), inferred);
        }
        for other in [
            Screen::Homeport,
            Screen::RepairShipSelect,
            Screen::SortieInProgress,
        ] {
            assert!(!may_observe(other));
            assert_eq!(overlay_screen(other, true), other);
        }
    }

    #[test]
    #[ignore = "requires private Windows diagnostic screenshot and local references"]
    fn live_capture_with_stale_confirmation_navigation() {
        let dir = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .join("com.eo.kancolle-browser/local");
        let refs: References =
            serde_json::from_slice(&std::fs::read(dir.join("selector-templates.json")).unwrap())
                .unwrap();
        let image = image::open(dir.join("action_logs/screenshots/known/20260906_203012_659_ShipChangeConfirm_action_x358_y539.png"))
            .unwrap().to_rgba8();
        let observed = recognize(&image, &refs).expect("actual picker must be recognized");
        assert_eq!(
            observed,
            Selection {
                filters: [false, false, false, false, false, true, false, false],
                sort: 1,
                tag: 1,
                page: 0,
            }
        );
        let inferred = crate::ui_event::Screen::ShipChangeConfirm;
        assert!(may_observe(inferred));
        assert_eq!(
            overlay_screen(inferred, true),
            crate::ui_event::Screen::ShipSelection
        );
    }
    fn ship(id: i32, level: i32, cond: i32) -> crate::api::models::ShipInfo {
        crate::api::models::ShipInfo {
            ship_id: id,
            name: String::new(),
            stype: 2,
            sort_id: 1,
            lv: level,
            hp: 10,
            maxhp: 10,
            cond,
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
            locked: false,
            slot: vec![],
            slot_ex: 0,
            slot_num: 0,
            soku: 10,
            sally_area: 0,
        }
    }
    fn selection() -> Selection {
        Selection {
            filters: [true; 8],
            sort: 1,
            tag: 1,
            page: 0,
        }
    }
    #[test]
    fn ordering_matches_ties_and_cond_mode() {
        let ships = HashMap::from([
            (2, ship(2, 100, 49)),
            (1, ship(1, 100, 85)),
            (3, ship(3, 150, 20)),
        ]);
        assert_eq!(
            rows(&ships, &selection())
                .unwrap()
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            [3, 1, 2]
        );
        let mut s = selection();
        s.sort = 6;
        assert_eq!(
            rows(&ships, &s)
                .unwrap()
                .iter()
                .map(|r| r.id)
                .collect::<Vec<_>>(),
            [1, 2, 3]
        );
    }
    #[test]
    fn filters_pages_and_short_last_page() {
        let mut ships = (1..=12)
            .map(|i| (i, ship(i, 100 - i, 49)))
            .collect::<HashMap<_, _>>();
        ships.get_mut(&12).unwrap().stype = 12; // super battleship is not auxiliary
        let mut s = selection();
        s.page = 1;
        assert_eq!(rows(&ships, &s).unwrap().len(), 2);
        s.page = 2;
        assert!(rows(&ships, &s).is_none());
        s.page = 0;
        s.filters = [false; 8];
        s.filters[0] = true;
        assert_eq!(rows(&ships, &s).unwrap()[0].id, 12);
        s.tag = 2;
        assert!(rows(&ships, &s).is_none());
    }
    #[test]
    fn duplicate_names_and_levels_keep_owned_cond_identity_across_all_sorts_and_pages() {
        // Identical rendered names, masters and levels cannot identify these ships.
        let mut ships = (1..=23)
            .map(|id| {
                let mut value = ship(100, 99, id * 3);
                value.name = "同名の艦娘改二".into();
                value.hp = id;
                value.maxhp = 30;
                value.ndock_time = i64::from(id * 1000);
                value.sally_area = id % 2;
                (id, value)
            })
            .collect::<HashMap<_, _>>();
        for sort in 1..=6 {
            let mut expected = (1..=23).collect::<Vec<_>>();
            if matches!(sort, 3 | 5 | 6) {
                expected.reverse();
            }
            for page in 0..3 {
                let mut s = selection();
                s.sort = sort;
                s.page = page;
                let found = rows(&ships, &s).unwrap();
                assert_eq!(
                    found.iter().map(|r| r.id).collect::<Vec<_>>(),
                    expected
                        .iter()
                        .skip(page * 10)
                        .take(10)
                        .copied()
                        .collect::<Vec<_>>()
                );
                assert!(found.iter().all(|r| r.cond == r.id * 3));
            }
        }
        let mut s = selection();
        s.tag = 2;
        s.page = 1;
        assert_eq!(
            rows(&ships, &s).unwrap(),
            vec![Row { id: 21, cond: 63 }, Row { id: 23, cond: 69 }]
        );
        s.tag = 3;
        assert_eq!(rows(&ships, &s).unwrap(), vec![Row { id: 22, cond: 66 }]);
        s.page = 0;
        s.tag = 1;
        s.sort = 6;
        ships.get_mut(&1).unwrap().cond = 100;
        assert_eq!(rows(&ships, &s).unwrap()[0], Row { id: 1, cond: 100 });
    }
    #[test]
    fn uncertain_or_changed_frame_clears_old_rows() {
        let mut tracker = Tracker::default();
        let a = Some((selection(), vec![Row { id: 1, cond: 85 }]));
        tracker.observe(a.clone());
        assert!(tracker.conditions().is_empty());
        tracker.observe(a);
        assert_eq!(tracker.conditions(), [85]);
        tracker.observe(Some((selection(), vec![Row { id: 2, cond: 20 }])));
        assert!(tracker.conditions().is_empty());
        tracker.observe(None);
        assert!(tracker.conditions().is_empty());
    }
    #[test]
    fn expired_or_input_invalidated_confirmation_is_hidden() {
        let mut tracker = Tracker::default();
        let value = Some((selection(), vec![Row { id: 1, cond: 85 }]));
        tracker.observe(value.clone());
        tracker.observe(value);
        tracker.confirmed_revision = input_revision();
        assert_eq!(tracker.conditions(), [85]);
        tracker.confirmed_revision = input_revision().wrapping_add(1);
        assert!(tracker.conditions().is_empty());
        tracker.confirmed_revision = input_revision();
        tracker.confirmed_at =
            Some(std::time::Instant::now() - std::time::Duration::from_millis(901));
        assert!(tracker.conditions().is_empty());
    }
    #[test]
    fn dark_unknown_and_invalid_references_are_rejected() {
        let refs = References {
            schema: 1,
            client_md5: String::new(),
            templates: vec![],
            pages: vec![],
        };
        assert!(recognize(&RgbaImage::new(1200, 720), &refs).is_none());
        assert!(recognize(&RgbaImage::new(600, 360), &refs).is_none());
    }
    /// Personalized copyrighted fixtures remain outside Git. Generate via the
    /// offline harness, then run this explicit integration test.
    #[test]
    #[ignore = "requires private offline client captures"]
    fn offline_selector_reference_frames() {
        use base64::Engine;
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../.offline-client");
        let refs: References =
            serde_json::from_slice(&std::fs::read(dir.join("selector-templates.json")).unwrap())
                .unwrap();
        let data: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("data.json")).unwrap()).unwrap();
        let masters = data["latest"]["api_start2/getData"]["body"]["api_data"]["api_mst_ship"]
            .as_array()
            .unwrap();
        let mut ships = HashMap::new();
        for v in data["snapshot"]["port"]["api_ship"].as_array().unwrap() {
            let id = v["api_id"].as_i64().unwrap() as i32;
            let master = masters
                .iter()
                .find(|m| m["api_id"] == v["api_ship_id"])
                .unwrap();
            let mut s = ship(
                id,
                v["api_lv"].as_i64().unwrap() as i32,
                v["api_cond"].as_i64().unwrap() as i32,
            );
            s.stype = master["api_stype"].as_i64().unwrap() as i32;
            s.sort_id = master["api_sort_id"].as_i64().unwrap() as i32;
            s.hp = v["api_nowhp"].as_i64().unwrap() as i32;
            s.maxhp = v["api_maxhp"].as_i64().unwrap() as i32;
            s.ndock_time = v["api_ndock_time"].as_i64().unwrap();
            s.sally_area = v["api_sally_area"].as_i64().unwrap_or(0) as i32;
            ships.insert(id, s);
        }
        let mut count = 0;
        let mut replay = vec![];
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            let name = path.file_name().unwrap().to_string_lossy();
            if !name.starts_with("ui-") || !name.ends_with(".json") {
                continue;
            }
            let v: serde_json::Value =
                serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
            let Some(png) = v["selectorFrame"]["png"].as_str() else {
                continue;
            };
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(png.split_once(',').unwrap().1)
                .unwrap();
            let img = image::load_from_memory(&bytes).unwrap().to_rgba8();
            let found = recognize(&img, &refs);
            let truth = &v["selectorFrame"]["truth"];
            if truth.is_null() {
                assert!(found.is_none(), "false positive {name}");
                continue;
            }
            if found.is_none() {
                for group in [
                    "guard", "filter0", "filter1", "filter2", "filter3", "filter4", "filter5",
                    "filter6", "filter7", "sort", "tag",
                ] {
                    eprintln!(
                        "{name} {group}: {:?} {:?}",
                        classify(&img, &refs, group),
                        refs.templates
                            .iter()
                            .filter(|t| t.group == group)
                            .map(|t| (t.value, score(&img, t)))
                            .collect::<Vec<_>>()
                    );
                }
                eprintln!("page: {:?}, truth: {truth}", read_page(&img, &refs));
            }
            let found = found.expect("could not identify reference frame");
            assert_eq!(
                serde_json::to_value(&found).unwrap(),
                serde_json::json!({"filters":truth["filters"],"sort":truth["sort"],"tag":truth["tag"],"page":truth["page"]}),
                "{name}"
            );
            let predicted = rows(&ships, &found).unwrap();
            assert_eq!(
                serde_json::to_value(predicted.iter().map(|r| r.id).collect::<Vec<_>>()).unwrap(),
                truth["ids"],
                "row IDs {name}"
            );
            // Native zoom/DPI normalization must never produce a different state.
            for scale in [0.5, 0.67, 0.75, 1.25, 1.5, 2.0] {
                let scaled = image::imageops::resize(
                    &img,
                    (1200.0 * scale) as u32,
                    (720.0 * scale) as u32,
                    image::imageops::FilterType::Triangle,
                );
                let normalized = image::imageops::resize(
                    &scaled,
                    1200,
                    720,
                    image::imageops::FilterType::Triangle,
                );
                if let Some(observed) = recognize(&normalized, &refs) {
                    assert_eq!(observed, found, "wrong state at scale {scale}");
                }
            }
            let mut dimmed = img.clone();
            for p in dimmed.pixels_mut() {
                for c in &mut p.0[..3] {
                    *c /= 2;
                }
            }
            assert!(
                recognize(&dimmed, &refs).is_none(),
                "dimmed dialog must be rejected"
            );
            replay.push(serde_json::json!({"file":name,"png":png,"selection":found,"ids":predicted.iter().map(|r|r.id).collect::<Vec<_>>(),"conditions":predicted.iter().map(|r|r.cond).collect::<Vec<_>>()}));
            count += 1;
        }
        assert!(
            count >= 3,
            "need at least 3 real-client selector states, got {count}"
        );
        std::fs::write(
            dir.join("selector-replay.json"),
            serde_json::to_vec(&replay).unwrap(),
        )
        .unwrap();
        eprintln!("PASS: {count} original-client frames, visual state and owned ship IDs");
    }
}
