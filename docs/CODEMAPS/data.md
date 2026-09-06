<!-- Updated: 2026-09-05 -->
# Data layer

## Bundled data

```text
src-tauri/data/
├─ equipment_upgrades.json
├─ expeditions.json
├─ map_recommendations.json
└─ sortie_quests.json

src/data/
├─ edges.json
├─ eventEquipmentUsage.json
├─ eventFormations.ts
└─ kcWebReference.json
```

## Runtime storage

The base directory is `%LOCALAPPDATA%/com.eo.kancolle-browser` on Windows and `~/Library/Application Support/com.eo.kancolle-browser` on macOS.

```text
<app-data>/
├─ sync/
│  ├─ quest_progress.json
│  ├─ improved_equipment.json
│  ├─ senka_log.json
│  ├─ formation_memory.json
│  ├─ battle_logs/
│  └─ raw_api/
├─ local/
│  ├─ cache/
│  ├─ game-webview/
│  ├─ logs/
│  ├─ action_logs/
│  ├─ action_logs/screenshots/
│  ├─ dmm_cookies.json
│  ├─ raw_api_enabled
│  ├─ game_muted
│  ├─ *_enabled
│  ├─ minimap_position.json
│  ├─ minimap_size.json
│  ├─ screenshot_settings.json
│  ├─ support_timers.json
│  └─ last_exercise_at_ms.json
├─ sync_manifest.json
└─ google_drive_token.json
```

`migration.rs` moves files from the legacy flat layout into `sync/` and `local/`.

## Google Drive sync

The six targets are quest progress, improvement history, battle logs, raw API logs, senka and formation memory. The engine compares manifest hashes/timestamps, resolves concurrent changes by modified time, and polls every five minutes. Downloaded state is reloaded into `GameState` before `drive-data-updated` is emitted.

Deletion propagation is not implemented. Removing a local-only file may cause it to be downloaded again, while a remote-only deletion is not mirrored locally.

## Resource cache and diagnostics

The proxy caches `/kcs2/*` resources under `local/cache/`. Diagnostic session logs are retained for 90 days with a 200-session cap. Raw API files are stored only when explicitly enabled. Sensitive request values are redacted before diagnostic/action-log persistence.
