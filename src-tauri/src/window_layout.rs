//! Remembers where the player put each window and which ones were open, so a
//! restart does not mean arranging everything again.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::Manager;

use crate::window_toggle::AUXILIARY_WINDOWS;

const GAME: &str = "game";
/// Part of the title bar that must stay reachable with the mouse.
const GRAB_WIDTH: i64 = 120;
const GRAB_HEIGHT: i64 = 32;
const AUTOSAVE_INTERVAL: std::time::Duration = std::time::Duration::from_secs(15);

/// Outer position in physical pixels, which is how the monitors are laid out,
/// and inner size in logical ones, which survives a move between monitors of
/// different scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct Placement {
    x: i32,
    y: i32,
    width: f64,
    height: f64,
    maximized: bool,
    open: bool,
}

type Layout = BTreeMap<String, Placement>;

static SAVED: Mutex<Layout> = Mutex::new(BTreeMap::new());
static REOPENED: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy)]
struct Area {
    x: i64,
    y: i64,
    width: i64,
    height: i64,
    scale: f64,
}

/// A window is restored only if its title bar can still be grabbed. Monitors
/// may have been unplugged or rearranged since the position was saved.
fn reachable(placement: &Placement, monitors: &[Area]) -> bool {
    let (x, y) = (i64::from(placement.x), i64::from(placement.y));
    monitors.iter().any(|monitor| {
        let width = (placement.width * monitor.scale) as i64;
        let visible = (x + width).min(monitor.x + monitor.width) - x.max(monitor.x);
        visible >= GRAB_WIDTH.min(width)
            && y >= monitor.y
            && y + GRAB_HEIGHT <= monitor.y + monitor.height
    })
}

fn monitors(app: &tauri::AppHandle) -> Vec<Area> {
    app.available_monitors()
        .unwrap_or_default()
        .iter()
        .map(|monitor| Area {
            x: monitor.position().x.into(),
            y: monitor.position().y.into(),
            width: monitor.size().width.into(),
            height: monitor.size().height.into(),
            scale: monitor.scale_factor(),
        })
        .collect()
}

/// The placement to remember. A minimized or maximized window reports a
/// geometry that is not the one to return to, so the last normal one is kept.
fn merge(previous: Option<Placement>, current: Placement, minimized: bool) -> Placement {
    match previous {
        Some(previous) if minimized || current.maximized => Placement {
            maximized: if minimized {
                previous.maximized
            } else {
                current.maximized
            },
            open: current.open,
            ..previous
        },
        _ => current,
    }
}

fn read(window: &tauri::Window) -> Option<(Placement, bool)> {
    let position = window.outer_position().ok()?;
    let scale = window.scale_factor().ok()?;
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    Some((
        Placement {
            x: position.x,
            y: position.y,
            width: size.width,
            height: size.height,
            maximized: window.is_maximized().unwrap_or(false),
            open: window.is_visible().unwrap_or(false),
        },
        window.is_minimized().unwrap_or(false),
    ))
}

fn restore_window(window: &tauri::Window, placement: &Placement, with_size: bool) {
    // Move first: the size depends on the scale of the monitor it lands on.
    if let Err(error) = window.set_position(tauri::PhysicalPosition::new(placement.x, placement.y))
    {
        log::warn!("Failed to restore position of {}: {error}", window.label());
    }
    if with_size {
        let size = tauri::LogicalSize::new(placement.width, placement.height);
        if let Err(error) = window.set_size(size) {
            log::warn!("Failed to restore size of {}: {error}", window.label());
        }
    }
}

/// Load the saved layout and place the auxiliary windows, still hidden.
pub(crate) fn restore_auxiliary(app: &tauri::AppHandle, data_dir: &Path) {
    let layout: Layout =
        crate::settings::restore_json(data_dir, crate::settings::WINDOW_LAYOUT).unwrap_or_default();
    let monitors = monitors(app);
    for &label in AUXILIARY_WINDOWS {
        if let (Some(window), Some(placement)) = (app.get_window(label), layout.get(label)) {
            if reachable(placement, &monitors) {
                restore_window(&window, placement, true);
            }
        }
    }
    *crate::lock_or_recover(&SAVED, "window_layout") = layout;
}

/// The game window derives its size from the zoom; only its place is restored.
pub(crate) fn restore_game(app: &tauri::AppHandle, window: &tauri::Window) {
    let placement = crate::lock_or_recover(&SAVED, "window_layout")
        .get(GAME)
        .copied();
    if let Some(placement) = placement {
        if reachable(&placement, &monitors(app)) {
            restore_window(window, &placement, false);
        }
    }
}

/// Reopen what was open when the application last closed.
pub(crate) fn reopen(app: &tauri::AppHandle) {
    let layout = crate::lock_or_recover(&SAVED, "window_layout").clone();
    for &label in AUXILIARY_WINDOWS {
        let Some(placement) = layout.get(label).filter(|placement| placement.open) else {
            continue;
        };
        let Some(window) = app.get_window(label) else {
            continue;
        };
        if placement.maximized {
            let _ = window.maximize();
        }
        if let Err(error) = window.show() {
            log::warn!("Failed to reopen {label}: {error}");
        }
    }
    REOPENED.store(true, Ordering::Release);
}

/// Save periodically so that a crash or a forced exit loses little.
pub(crate) fn start_autosave(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(AUTOSAVE_INTERVAL);
        loop {
            interval.tick().await;
            save(&app);
        }
    });
}

/// Write the layout if anything moved, opened or closed.
pub(crate) fn save(app: &tauri::AppHandle) {
    // Until they are reopened, saving would forget which windows were open.
    if !REOPENED.load(Ordering::Acquire) {
        return;
    }
    // Reading a window waits for the main thread. Finish that before taking the
    // lock, or closing the game during an autosave would wait forever.
    let current: Vec<_> = AUXILIARY_WINDOWS
        .iter()
        .copied()
        .chain([GAME])
        .filter_map(|label| Some((label, app.get_window(label).as_ref().and_then(read)?)))
        .collect();

    let mut saved = crate::lock_or_recover(&SAVED, "window_layout");
    let mut layout = saved.clone();
    for (label, (placement, minimized)) in current {
        let merged = merge(layout.get(label).copied(), placement, minimized);
        layout.insert(label.to_string(), merged);
    }
    if *saved == layout {
        return;
    }
    match crate::settings::persist_json(app, crate::settings::WINDOW_LAYOUT, &layout) {
        Ok(()) => *saved = layout,
        Err(error) => log::warn!("Failed to save window layout: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FULL_HD: Area = Area {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
    };

    fn at(x: i32, y: i32) -> Placement {
        Placement {
            x,
            y,
            width: 800.0,
            height: 600.0,
            maximized: false,
            open: true,
        }
    }

    #[test]
    fn windows_with_a_reachable_title_bar_are_restored() {
        for placement in [at(0, 0), at(-8, 0), at(1800, 1048), at(-680, 500)] {
            assert!(reachable(&placement, &[FULL_HD]), "{placement:?}");
        }
        let left = Area {
            x: -1920,
            ..FULL_HD
        };
        assert!(reachable(&at(-1500, 100), &[FULL_HD, left]));
    }

    #[test]
    fn a_scaled_monitor_shows_more_of_the_same_window() {
        // 800 logical pixels are 1200 on a 150% monitor, so 120 stay visible.
        let scaled = Area {
            scale: 1.5,
            ..FULL_HD
        };
        assert!(reachable(&at(-1080, 0), &[scaled]));
        assert!(!reachable(&at(-1081, 0), &[scaled]));
        assert!(!reachable(&at(-1080, 0), &[FULL_HD]));
    }

    #[test]
    fn windows_off_every_monitor_are_not_restored() {
        // Off the right, off the left, title bar above, title bar below, the
        // coordinates Windows gives a minimized window, and no monitor at all.
        for placement in [
            at(1920, 0),
            at(1801, 0),
            at(-681, 0),
            at(0, -1),
            at(0, 1049),
            at(-32000, -32000),
        ] {
            assert!(!reachable(&placement, &[FULL_HD]), "{placement:?}");
        }
        assert!(!reachable(&at(-1500, 100), &[FULL_HD]));
        assert!(!reachable(&at(0, 0), &[]));
    }

    #[test]
    fn minimized_and_maximized_windows_keep_their_normal_geometry() {
        let normal = at(100, 200);
        let minimized = merge(Some(normal), at(-32000, -32000), true);
        assert_eq!(minimized, normal);

        let full = Placement {
            x: -8,
            y: -8,
            width: 1920.0,
            height: 1040.0,
            maximized: true,
            open: false,
        };
        let maximized = merge(Some(normal), full, false);
        assert_eq!((maximized.x, maximized.width), (100, 800.0));
        assert!(maximized.maximized);
        assert!(!maximized.open);

        assert_eq!(merge(Some(maximized), at(5, 6), false), at(5, 6));
    }

    #[test]
    fn layout_survives_a_round_trip() {
        let layout = Layout::from([("quests".to_string(), at(-10, 20))]);
        let json = serde_json::to_vec(&layout).unwrap();
        assert_eq!(serde_json::from_slice::<Layout>(&json).unwrap(), layout);
    }
}
