<!-- Updated: 2026-12-13 -->
# Backend (Rust/Tauri)

## Modules

`lib.rs` declares the following modules:

```text
action_log, api, battle_log, ca, commands, cookie, diagnostics,
drive_sync, equipment_bonus, equipment_selector, events, expedition, game_window, improvement, log_io,
migration, mouse_hook, nozaki_timer, overlay, practice_alert, proxy,
quest_progress, senka, sensitive, settings, ship_selector, sortie_quest, ui_event,
window_toggle
```

The `api/` package is split into parsing (`parse.rs`, `dto/`, `models/wire.rs`), mutation (`dispatch.rs`, `port.rs`, `ship.rs`, `fleet.rs`, `battle.rs`, `air_corps.rs`) and presentation helpers (`models/summary.rs`, `screen.rs`, `formation.rs`, `minimap.rs`, `battle_info.rs`).

## Main commands

- Game/window: zoom, mute, screenshot settings, and show/hide/toggle for six auxiliary windows.
- Data: fleets, ships, equipment, air bases, event gauges, expeditions, quests, battle logs and improvements.
- Overlay: minimap, formation hint, battle information, taiha warning, Cond, support timers and notifications.
- Storage: cache clearing, browser reset, cookies, raw API capture and Google Drive sync.
- Debugging: action logs, inferred screen/fleet/quest filters and captured sample summary.

The canonical command list is the `invoke_handler` registration in [lib.rs](../../src-tauri/src/lib.rs).

## API interception

`proxy::KanColleHandler` collects request bodies and calls `api::process_api` for `/kcsapi/*` responses. `parse::parse` converts known endpoints to `ParsedApi`; `dispatch::apply` updates `GameStateInner` and emits frontend events.

Screen state is inferred from API endpoints and observed click coordinates. `ui_event::Screen` includes port, sortie, practice, expedition, composition, remodel, supply, repair, factory, quest, item, furniture and result sub-screens.

On Windows, `ship_selector.rs` independently verifies the composition ship-selector filter/sort/page from captured pixels and joins the exact row order to intercepted COND values. Passive click/wheel invalidation and expiring confirmations prevent stale candidate badges; local version-matched references are required. See [ship-selector-cond](../SPEC/ship-selector-cond.md).

`equipment_bonus.rs` shares passive input invalidation, page-digit recognition and the overlay window with COND. It reads equipment filter/detail/mode/page, while `equipment_selector.rs` reconstructs exact owned-instance rows using client-exported catalog tables and passively tracked unset/assigned inventory. Equipment names are not recognized. Scrapped and modernization-material ships are removed from the profile using the request IDs, and the unset list follows the client's full (`api_unsetslot`, ship3 `api_slot_data`) and per-type (`api_unset_list`, port `api_plane_info.api_unset_slot`) updates. Local conditional bonus rules determine stars; uncertain states fail closed. See [equipment-bonus-stars](../SPEC/equipment-bonus-stars.md).

Equipment stars have two tiers: signed additional-stat totals at least 80% of the highest positive total in the same equippable owned category are large; other positive-stat bonuses are small. Rankings use all owned equipment, independent of picker page/filter. `scripts/offline/akashi-bonus.mjs` imports supported local `REF/akashi-list` HTML tables; `prepare-equipment-bonus.mjs --install` preserves UI references while installing updated rules and source/coverage metadata. Unsupported tables retain explicitly documented kc-web fallback rules; this is not complete latest-data coverage.

`ApiDispatcher` accepts intercepted responses through a FIFO channel. One consumer performs screen inference, parsing, raw API persistence and `dispatch::apply` in order. Raw disk I/O remains outside the state lock, while the single consumer prevents later responses from overtaking it.

## State

```text
AppState
├─ runtime: proxy port and game mute state
├─ prefs: minimap, formation, taiha, battle info, Cond, support timers
├─ overlay: timer/Cond data, notifications, positions and sizes
└─ navigation: current screen, fleet and quest filters

GameStateInner
├─ master: ships, ship types, equipment and missions
├─ profile: owned ships/equipment, fleets and combined flag
├─ sortie: BattleLogger, last PortSummary and retreat state
├─ history: active quests, progress and improvement history
├─ senka: SenkaTracker
├─ formation_memory and event-map gauges
├─ air_bases
└─ optional Drive sync sender
```

## Drive sync

The sync engine uses one background task and an `mpsc` command channel. It polls every five minutes and handles targeted uploads, full sync and shutdown. After a download it reloads quest progress, improvement history, battle logs, senka and formation memory; senka changes are emitted immediately.

## Diagnostics

Action logs and session diagnostics are enabled in regular builds. Sensitive key names come from `src/sensitive-keys.json`. Raw API capture is separately controlled and disabled by default. Windows click samples and screenshots are collected only through their explicit diagnostic paths.

## Tests

The current Rust suite contains 287 passing tests (plus 8 ignored tests that need private local data) covering parsing, ordered API dispatch, proxy listener ownership, mutation, battle sequences, quests, senka, expeditions, screen coordinates, overlays, redaction, settings and persistence.
