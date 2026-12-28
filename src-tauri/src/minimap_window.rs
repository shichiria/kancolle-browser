//! Placement and adjustment of the minimap, a click-through window over the
//! game. The player can drag and resize it only while adjusting.

use std::path::Path;
use std::sync::atomic::Ordering;

use log::info;
use serde::{Deserialize, Serialize};
use tauri::{Manager, State};

use crate::game_window::{CONTROL_BAR_HEIGHT, GAME_HEIGHT, GAME_WIDTH};
use crate::AppState;

pub(crate) const WINDOW: &str = "minimap";
pub(crate) const WEBVIEW: &str = "minimap-content";

/// Height / width of the sortie map (720 / 1200).
const ASPECT: f64 = 0.6;
const MIN_WIDTH: f64 = 160.0;
const MAX_WIDTH: f64 = 600.0;
/// The enemy fleet with its HP reaches into the default place during a battle,
/// so the map stands between the two fleets until the result.
const BATTLE_X: f64 = 610.0;

/// Place and width in the 1200x720 game canvas, so it follows the zoom.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct MinimapLayout {
    x: f64,
    y: f64,
    width: f64,
}

impl Default for MinimapLayout {
    /// Right of the messages and the experience list, below the buttons.
    /// See docs/SPEC/usability.md for the captures this was measured on.
    fn default() -> Self {
        Self {
            x: 815.0,
            y: 558.0,
            width: 260.0,
        }
    }
}

impl MinimapLayout {
    pub(crate) fn height(self) -> f64 {
        self.width * ASPECT
    }

    /// Keep the whole map inside the game.
    fn clamped(self) -> Self {
        let width = if self.width.is_finite() {
            self.width.clamp(MIN_WIDTH, MAX_WIDTH)
        } else {
            Self::default().width
        };
        let inside = |value: f64, limit: f64, fallback: f64| {
            if value.is_finite() {
                value.clamp(0.0, limit)
            } else {
                fallback.min(limit)
            }
        };
        Self {
            x: inside(self.x, GAME_WIDTH - width, Self::default().x),
            y: inside(self.y, GAME_HEIGHT - width * ASPECT, Self::default().y),
            width,
        }
    }

    /// Where to show it now. A place chosen by the player is never changed.
    fn on_screen(self, in_battle: bool) -> Self {
        if in_battle && self == Self::default() {
            Self {
                x: BATTLE_X,
                ..self
            }
        } else {
            self
        }
    }

    fn moved(self, dx: f64, dy: f64) -> Self {
        Self {
            x: self.x + dx,
            y: self.y + dy,
            ..self
        }
        .clamped()
    }

    /// Up to v0.5.8 the position was in window pixels, control bar included,
    /// and did not follow the zoom.
    fn from_legacy(position: (f64, f64), size: Option<(f64, f64)>) -> Self {
        Self {
            x: position.0,
            y: position.1 - CONTROL_BAR_HEIGHT,
            width: size.map_or(Self::default().width, |(width, _)| width),
        }
        .clamped()
    }
}

pub(crate) fn restore(data_dir: &Path) -> MinimapLayout {
    use crate::settings::{restore_json, MINIMAP_LAYOUT, MINIMAP_POSITION, MINIMAP_SIZE};
    restore_json::<MinimapLayout>(data_dir, MINIMAP_LAYOUT)
        .map(MinimapLayout::clamped)
        .or_else(|| {
            restore_json(data_dir, MINIMAP_POSITION).map(|position| {
                MinimapLayout::from_legacy(position, restore_json(data_dir, MINIMAP_SIZE))
            })
        })
        .unwrap_or_default()
}

fn layout(app: &tauri::AppHandle) -> MinimapLayout {
    *crate::lock_or_recover(
        &app.state::<AppState>().overlay.minimap_layout,
        "minimap_layout",
    )
}

fn apply(app: &tauri::AppHandle, layout: MinimapLayout) -> Result<(), String> {
    *crate::lock_or_recover(
        &app.state::<AppState>().overlay.minimap_layout,
        "minimap_layout",
    ) = layout;
    reposition(app)
}

/// Match the window to the saved layout, the game position and the zoom.
pub(crate) fn reposition(app: &tauri::AppHandle) -> Result<(), String> {
    let window = app.get_window(WINDOW).ok_or("Minimap window not found")?;
    let in_battle = app
        .state::<AppState>()
        .overlay
        .minimap_in_battle
        .load(Ordering::Relaxed);
    let layout = layout(app).on_screen(in_battle && !is_adjusting(app));
    let canvas = crate::overlay::GameCanvas::current(app)?;
    let size = canvas.size(layout.width, layout.height());
    window
        .set_position(canvas.position(layout.x, layout.y))
        .map_err(|error| error.to_string())?;
    window.set_size(size).map_err(|error| error.to_string())?;
    if let Some(webview) = app.get_webview(WEBVIEW) {
        webview.set_size(size).map_err(|error| error.to_string())?;
    }
    Ok(())
}

pub(crate) fn eval(app: &tauri::AppHandle, script: &str) {
    match app.get_webview(WEBVIEW) {
        Some(webview) => {
            if let Err(error) = webview.eval(script) {
                log::warn!("[Minimap] failed to run script: {error}");
            }
        }
        None => log::warn!("[Minimap] webview not found"),
    }
}

pub(crate) fn show(app: &tauri::AppHandle) -> Result<(), String> {
    reposition(app)?;
    app.get_window(WINDOW)
        .ok_or("Minimap window not found")?
        .show()
        .map_err(|error| error.to_string())
}

pub(crate) fn is_adjusting(app: &tauri::AppHandle) -> bool {
    app.state::<AppState>()
        .overlay
        .minimap_adjusting
        .load(Ordering::Relaxed)
}

/// Clear the map and hide the window unless the player is placing it.
pub(crate) fn clear(app: &tauri::AppHandle) {
    eval(app, "window.hideMinimap()");
    if is_adjusting(app) {
        return;
    }
    if let Some(window) = app.get_window(WINDOW) {
        if let Err(error) = window.hide() {
            log::warn!("[Minimap] failed to hide: {error}");
        }
    }
}

/// Enter or leave the mode in which the minimap takes the mouse.
#[tauri::command]
pub(crate) async fn set_minimap_adjusting(
    app: tauri::AppHandle,
    state: State<'_, AppState>,
    game_state: State<'_, crate::api::models::GameState>,
    adjusting: bool,
) -> Result<(), String> {
    let window = app.get_window(WINDOW).ok_or("Minimap window not found")?;
    window
        .set_ignore_cursor_events(!adjusting)
        .map_err(|error| error.to_string())?;
    state
        .overlay
        .minimap_adjusting
        .store(adjusting, Ordering::Relaxed);
    eval(&app, &format!("window.setMinimapAdjusting({adjusting})"));
    let visible = adjusting
        || (state.prefs.minimap_enabled.load(Ordering::Relaxed)
            && game_state
                .inner
                .read()
                .await
                .sortie
                .battle_logger
                .is_in_sortie());
    if visible {
        show(&app)?;
    } else {
        window.hide().map_err(|error| error.to_string())?;
    }
    info!("Minimap adjusting: {adjusting}");
    Ok(())
}

/// Move by a distance in logical screen pixels (dragging in minimap.html).
#[tauri::command]
pub(crate) fn move_minimap(app: tauri::AppHandle, dx: f64, dy: f64) -> Result<(), String> {
    let zoom = crate::overlay::game_zoom(&app);
    apply(&app, layout(&app).moved(dx / zoom, dy / zoom))
}

/// Set the width in logical screen pixels (resize handle in minimap.html).
#[tauri::command]
pub(crate) fn resize_minimap(app: tauri::AppHandle, w: f64) -> Result<(), String> {
    let current = layout(&app);
    let resized = MinimapLayout {
        width: w / crate::overlay::game_zoom(&app),
        ..current
    };
    apply(&app, resized.clamped())
}

#[tauri::command]
pub(crate) fn reset_minimap_layout(app: tauri::AppHandle) -> Result<(), String> {
    apply(&app, MinimapLayout::default())?;
    save_minimap_layout(app)
}

/// Remember the place, once the player lets go of it.
#[tauri::command]
pub(crate) fn save_minimap_layout(app: tauri::AppHandle) -> Result<(), String> {
    crate::settings::persist_json(&app, crate::settings::MINIMAP_LAYOUT, &layout(&app))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Buttons and HP lists read off the recorded 1200x720 captures
    /// (x0, y0, x1, y1).
    const KEEP_CLEAR: &[(&str, f64, f64, f64, f64)] = &[
        ("formation buttons", 580.0, 90.0, 1140.0, 555.0),
        (
            "message asking for the formation",
            410.0,
            590.0,
            805.0,
            650.0,
        ),
        ("result: ships", 60.0, 120.0, 590.0, 690.0),
        ("result: experience", 600.0, 120.0, 800.0, 690.0),
        ("next", 1080.0, 590.0, 1200.0, 720.0),
        ("advance / retreat", 360.0, 330.0, 890.0, 490.0),
    ];
    /// The same during a battle.
    const KEEP_CLEAR_IN_BATTLE: &[(&str, f64, f64, f64, f64)] = &[
        ("own ships", 0.0, 110.0, 325.0, 520.0),
        ("enemy ships", 875.0, 215.0, 1200.0, 620.0),
    ];

    #[test]
    fn default_place_covers_no_button_and_no_number() {
        let map = MinimapLayout::default();
        assert_eq!(map, map.clamped());
        assert_eq!(map.on_screen(true), map.on_screen(true).clamped());
        for (map, areas) in [
            (map.on_screen(false), KEEP_CLEAR),
            (map.on_screen(true), KEEP_CLEAR_IN_BATTLE),
        ] {
            for &(name, x0, y0, x1, y1) in areas {
                let apart = map.x >= x1
                    || map.x + map.width <= x0
                    || map.y >= y1
                    || map.y + map.height() <= y0;
                assert!(apart, "minimap covers {name}");
            }
        }
    }

    #[test]
    fn a_place_chosen_by_the_player_is_kept_on_every_screen() {
        let chosen = MinimapLayout::default().moved(1.0, 0.0);
        assert_eq!(chosen.on_screen(true), chosen);
        assert_eq!(chosen.on_screen(false), chosen);
    }

    #[test]
    fn layout_stays_inside_the_game() {
        for (x, y, width) in [
            (-50.0, -50.0, 10.0),
            (5000.0, 5000.0, 5000.0),
            (1199.0, 0.0, 600.0),
            (f64::NAN, f64::INFINITY, f64::NAN),
        ] {
            let layout = MinimapLayout { x, y, width }.clamped();
            assert!((MIN_WIDTH..=MAX_WIDTH).contains(&layout.width));
            assert!(layout.x >= 0.0 && layout.x + layout.width <= GAME_WIDTH);
            assert!(layout.y >= 0.0 && layout.y + layout.height() <= GAME_HEIGHT);
        }
    }

    #[test]
    fn a_position_chosen_before_the_change_is_kept() {
        let layout = MinimapLayout::from_legacy((100.0, 228.0), Some((400.0, 272.0)));
        assert_eq!((layout.x, layout.y, layout.width), (100.0, 200.0, 400.0));
        let without_size = MinimapLayout::from_legacy((0.0, 28.0), None);
        assert_eq!(without_size.width, MinimapLayout::default().width);
    }
}
