<!-- Updated: 2026-09-05 -->
# Architecture

## Overview

KanColle Browser is a Tauri v2 desktop application with a Rust backend and a React/TypeScript frontend. It observes KanColle API traffic, maintains fleet and battle state, and displays that state in separate management and overlay windows.

## Data flow

```text
Game WebView (Windows: WebView2 / macOS: WKWebView)
  │
  │ local MITM proxy
  ▼
ideamans-hudsucker (127.0.0.1:19080, dynamic fallback)
  ├─ /kcsapi/* ─► api::process_api ─► GameState
  │                                      │ Tauri events/commands
  │                                      ▼
  │                                React windows
  └─ /kcs2/* ───► local resource cache
```

Windows passes `--proxy-server` to WebView2 and bypasses DMM-owned domains. macOS assigns the proxy through WKWebView's `proxy_url`. Both platforms use the proxy for KanColle API capture.

Each intercepted response is parsed synchronously and then processed in a spawned async task. Raw API output is written outside the `GameState` lock. Multiple responses are not currently fed through a shared sequencing queue; see [code-review.md](../code-review.md).

## Repository map

```text
src-tauri/src/
├─ lib.rs                  Tauri setup, managed state, command registration
├─ api/                    API parsing, dispatch, state mutation, summaries
├─ game_window/            game WebView, browser identity, screenshots
├─ proxy/                  MITM proxy, CA, cache and response interception
├─ battle_log/             sortie records and raw API storage
├─ quest_progress/         quest counters, reset and migration logic
├─ sortie_quest/           quest definitions and formation checks
├─ senka/                  ranking-point tracking
├─ drive_sync/             OAuth and bidirectional Google Drive sync
├─ ui_event/               screen model and coordinate-to-event mapping
├─ mouse_hook.rs           Windows click observation and screen tracking
├─ overlay.rs              minimap, alerts and overlay preferences
├─ nozaki_timer.rs         Cond and support timer overlay state
├─ practice_alert.rs       exercise refresh warning
├─ diagnostics.rs          session diagnostics and redaction
├─ action_log.rs           structured action history
├─ settings.rs             local preference persistence
└─ window_toggle.rs        auxiliary React window visibility

src/
├─ App.tsx                 shared React entry and window-mode dispatch
├─ diagnostics.ts          frontend error/console forwarding
├─ components/             feature-oriented React components
├─ types/                  IPC and view model types
├─ utils/                  formatting, colors, maps and formation inventory
└─ data/                   event and map reference data
```

## Window model

The game window is created by Rust. Six auxiliary React windows share the same frontend bundle: `management`, `kantai`, `quests`, `improvement`, `ships`, and `event`. Transparent click-through windows display the minimap, formation hint, battle information, notifications, Cond values, and support timers.

## Persistence model

There is no database. Synced JSON data lives under `sync/`; device-local preferences, diagnostics, cookies, WebView data and caches live under `local/`. `GameState` uses `Arc<RwLock<GameStateInner>>`, while small UI/runtime values use atomics or recoverable mutexes.
