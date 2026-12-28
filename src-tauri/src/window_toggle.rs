//! One-click open / raise / close of the application's views.
//!
//! A view is what the player wants to look at: one of the single-purpose
//! windows, or one tab of the management window.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use log::info;
use tauri::{Emitter, Manager};

use crate::AppState;

pub const AUXILIARY_WINDOWS: &[&str] = &[
    "management",
    "kantai",
    "quests",
    "improvement",
    "ships",
    "event",
];
const MANAGEMENT: &str = "management";
const MANAGEMENT_TABS: &[&str] = &[
    "homeport", "battle", "equips", "overlay", "options", "debug",
];
const DEFAULT_MANAGEMENT_TAB: &str = "homeport";

/// The click on the control bar itself brings the game to the front. Only a
/// game window that was already in front longer than this can have been hiding
/// the view when the player decided to click.
const COVERED_AFTER: Duration = Duration::from_millis(700);
/// Short enough to notice a window brought forward just before the click.
const FOREGROUND_CHECK_INTERVAL: Duration = Duration::from_millis(200);

static GAME_FOREGROUND_SINCE: Mutex<Option<Instant>> = Mutex::new(None);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rect {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
}

impl Rect {
    fn area(self) -> i64 {
        self.width.max(0) * self.height.max(0)
    }

    fn overlap(self, other: Self) -> i64 {
        let width = (self.x + self.width).min(other.x + other.width) - self.x.max(other.x);
        let height = (self.y + self.height).min(other.y + other.height) - self.y.max(other.y);
        width.max(0) * height.max(0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Open,
    Hide,
}

/// Close only what the player can currently see. Anything hidden, minimized,
/// covered by the game or showing another tab is brought to the front.
fn decide(visible: bool, minimized: bool, showing_view: bool, covered: bool) -> Action {
    if visible && !minimized && showing_view && !covered {
        Action::Hide
    } else {
        Action::Open
    }
}

/// Resolve a view id to its window and, for the management window, its tab.
fn resolve(view: &str) -> Option<(&'static str, Option<&'static str>)> {
    if let Some(&tab) = MANAGEMENT_TABS.iter().find(|&&tab| tab == view) {
        return Some((MANAGEMENT, Some(tab)));
    }
    AUXILIARY_WINDOWS
        .iter()
        .find(|&&label| label == view && label != MANAGEMENT)
        .map(|&label| (label, None))
}

fn window(app: &tauri::AppHandle, label: &str) -> Result<tauri::Window, String> {
    app.get_window(label)
        .ok_or_else(|| format!("Window `{label}` not found"))
}

fn outer_rect(window: &tauri::Window) -> Option<Rect> {
    let position = window.outer_position().ok()?;
    let size = window.outer_size().ok()?;
    Some(Rect {
        x: position.x.into(),
        y: position.y.into(),
        width: size.width.into(),
        height: size.height.into(),
    })
}

fn game_is_foreground(app: &tauri::AppHandle) -> bool {
    let Some(game) = app.get_window("game") else {
        return false;
    };
    #[cfg(target_os = "windows")]
    {
        // The focused control is a WebView2 child, so ask for the top-level
        // foreground window instead of the focused one.
        use windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        game.hwnd()
            .is_ok_and(|hwnd| std::ptr::eq(hwnd.0, unsafe { GetForegroundWindow() }))
    }
    #[cfg(not(target_os = "windows"))]
    {
        game.is_focused().unwrap_or(false)
    }
}

/// Keep `GAME_FOREGROUND_SINCE` current. Focus events do not work for this:
/// they are about the WebViews and are missing when another window is raised.
pub(crate) fn watch_foreground(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(FOREGROUND_CHECK_INTERVAL);
        loop {
            interval.tick().await;
            track_foreground(&app);
        }
    });
}

fn track_foreground(app: &tauri::AppHandle) {
    let foreground = game_is_foreground(app);
    let mut since = crate::lock_or_recover(&GAME_FOREGROUND_SINCE, "game_foreground_since");
    match (foreground, *since) {
        (true, None) => *since = Some(Instant::now()),
        (false, Some(_)) => *since = None,
        _ => {}
    }
}

/// Whether the game window has been hiding most of `window`.
fn covered_by_game(app: &tauri::AppHandle, window: &tauri::Window) -> bool {
    let long_in_front = crate::lock_or_recover(&GAME_FOREGROUND_SINCE, "game_foreground_since")
        .is_some_and(|since| since.elapsed() >= COVERED_AFTER);
    if !long_in_front {
        return false;
    }
    let (Some(view), Some(game)) = (
        outer_rect(window),
        app.get_window("game").as_ref().and_then(outer_rect),
    ) else {
        return false;
    };
    view.overlap(game) * 2 >= view.area()
}

fn management_tab(app: &tauri::AppHandle) -> String {
    crate::lock_or_recover(
        &app.state::<AppState>().navigation.management_tab,
        "management_tab",
    )
    .clone()
}

fn set_management_tab(app: &tauri::AppHandle, tab: &str) {
    let before = std::mem::replace(
        &mut *crate::lock_or_recover(
            &app.state::<AppState>().navigation.management_tab,
            "management_tab",
        ),
        tab.to_string(),
    );
    if before == tab {
        return;
    }
    if let Err(error) = crate::settings::persist_json(app, crate::settings::MANAGEMENT_TAB, &tab) {
        log::warn!("Failed to save the management tab: {error}");
    }
}

/// The tab that was open when the application was closed.
pub(crate) fn restore_management_tab(data_dir: &std::path::Path) -> String {
    crate::settings::restore_json::<String>(data_dir, crate::settings::MANAGEMENT_TAB)
        .filter(|tab| MANAGEMENT_TABS.contains(&tab.as_str()))
        .unwrap_or_else(|| DEFAULT_MANAGEMENT_TAB.to_string())
}

/// Views the player has open, as the ids used by the control bar.
pub(crate) fn open_views(app: &tauri::AppHandle) -> Vec<String> {
    AUXILIARY_WINDOWS
        .iter()
        .filter(|&&label| {
            app.get_window(label).is_some_and(|window| {
                window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false)
            })
        })
        .map(|&label| {
            if label == MANAGEMENT {
                management_tab(app)
            } else {
                label.to_string()
            }
        })
        .collect()
}

/// Open `view`, bring it to the front, or close it if it is in plain sight.
#[tauri::command]
pub(crate) fn toggle_view(app: tauri::AppHandle, view: String) -> Result<(), String> {
    crate::action_log::record("Command", "toggle_view", Some(&view));
    let (label, tab) = resolve(&view).ok_or_else(|| format!("Unknown view `{view}`"))?;
    let window = window(&app, label)?;
    let action = decide(
        window.is_visible().map_err(|error| error.to_string())?,
        window.is_minimized().unwrap_or(false),
        tab.is_none_or(|tab| tab == management_tab(&app)),
        covered_by_game(&app, &window),
    );
    match action {
        Action::Open => {
            if let Some(tab) = tab {
                set_management_tab(&app, tab);
                app.emit(crate::events::MANAGEMENT_TAB_REQUESTED, tab)
                    .map_err(|error| error.to_string())?;
            }
            window.show().map_err(|error| error.to_string())?;
            if window.is_minimized().unwrap_or(false) {
                window.unminimize().map_err(|error| error.to_string())?;
            }
            window.set_focus().map_err(|error| error.to_string())?;
        }
        Action::Hide => window.hide().map_err(|error| error.to_string())?,
    }
    info!("View {view}: {action:?}");
    Ok(())
}

/// The tab to show when the management window starts.
#[tauri::command]
pub(crate) fn get_management_tab(app: tauri::AppHandle) -> String {
    management_tab(&app)
}

/// The management window reports the tab the player switched to.
#[tauri::command]
pub(crate) fn report_management_tab(app: tauri::AppHandle, tab: String) -> Result<(), String> {
    if !MANAGEMENT_TABS.contains(&tab.as_str()) {
        return Err(format!("Unknown management tab `{tab}`"));
    }
    set_management_tab(&app, &tab);
    Ok(())
}

pub fn intercept_close_as_hide(app: &tauri::AppHandle) {
    for &label in AUXILIARY_WINDOWS {
        let Some(win) = app.get_window(label) else {
            continue;
        };
        let handle = app.clone();
        win.on_window_event(move |event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                if let Some(win) = handle.get_window(label) {
                    if let Err(error) = win.hide() {
                        log::warn!("Failed to hide {} window on close: {}", label, error);
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_view_in_plain_sight_is_closed() {
        assert_eq!(decide(true, false, true, false), Action::Hide);
        // Hidden, minimized, on another tab, or behind the game.
        assert_eq!(decide(false, false, true, false), Action::Open);
        assert_eq!(decide(true, true, true, false), Action::Open);
        assert_eq!(decide(true, false, false, false), Action::Open);
        assert_eq!(decide(true, false, true, true), Action::Open);
    }

    #[test]
    fn views_resolve_to_a_window_or_a_management_tab() {
        for label in ["kantai", "quests", "improvement", "ships", "event"] {
            assert_eq!(resolve(label), Some((label, None)));
        }
        for tab in ["homeport", "battle", "equips", "overlay", "options"] {
            assert_eq!(resolve(tab), Some(("management", Some(tab))));
        }
        for unknown in ["", "management", "game", "minimap"] {
            assert_eq!(resolve(unknown), None);
        }
    }

    #[test]
    fn overlap_counts_only_the_shared_area() {
        let game = Rect {
            x: 0,
            y: 0,
            width: 1200,
            height: 748,
        };
        let beside = Rect { x: 1200, ..game };
        assert_eq!(beside.overlap(game), 0);
        let half = Rect { x: 600, ..game };
        assert_eq!(half.overlap(game) * 2, half.area());
        // A window on a monitor to the left has negative coordinates.
        let left = Rect { x: -1300, ..game };
        assert_eq!(left.overlap(game), 0);
    }

    #[test]
    fn the_saved_tab_is_used_only_if_it_still_exists() {
        let dir = std::env::temp_dir().join(format!("kc-management-tab-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("local")).unwrap();
        assert_eq!(restore_management_tab(&dir), "homeport");
        for (saved, expected) in [("battle", "battle"), ("gone", "homeport")] {
            std::fs::write(
                dir.join("local").join(crate::settings::MANAGEMENT_TAB),
                serde_json::to_vec(saved).unwrap(),
            )
            .unwrap();
            assert_eq!(restore_management_tab(&dir), expected);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
