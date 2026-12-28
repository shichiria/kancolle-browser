# データの地図

最終照合: 2026-12-28 / v0.6.0

## 1. リポジトリ同梱データ

| ファイル | 中身 | 使う場所 | 生成・更新 |
|---|---|---|---|
| `src-tauri/data/expeditions.json` | 遠征定義 61件 | `expedition/mod.rs`（埋め込み） | 手編集 |
| `src-tauri/data/sortie_quests.json` | 任務定義 329件 | `sortie_quest/mod.rs`（埋め込み） | `scripts/update_sortie_conditions.py`、`update_from_wiki.py`、`add_recommended.py`、`fix_recommended_areas.py` と手編集。再実行は巻き戻しに注意（[sortie-quest.md](../SPEC/sortie-quest.md)） |
| `src-tauri/data/map_recommendations.json` | 36海域45ルート | 同上 | 手編集 |
| `src-tauri/data/equipment_upgrades.json` | 改修レシピ 381件 | `improvement/mod.rs`（埋め込み） | `npm run sync:improvements`（[improvement.md](../SPEC/improvement.md)） |
| `src/data/kcWebReference.json` | kc-web の装備・艦・敵・装備ボーナス | `utils/ownedFormation.ts`、監査スクリプト | `scripts/sync-kcweb-reference.mjs`（`REF/kc-web` とネットワークが必要） |
| `src/data/eventFormations.ts` | イベント編成リンク | `EventTab.tsx` | 手編集 |
| `src/data/eventEquipmentUsage.json` | イベント使用装備と枠数 | `ImprovementTab.tsx` | `scripts/sync-event-equipment-knowledge.mjs`（索引の Markdown も上書き） |
| `src/data/edges.json` | 海域のセル辺とラベル | `utils/map.ts` | 生成スクリプトなし |
| `public/edges.json` | 上と同一内容 | `public/minimap.html` | 生成スクリプトなし。更新は両方そろえる |

## 2. 実行時の保存ファイル

データディレクトリは Tauri の `app_local_data_dir`（Windows は `%LOCALAPPDATA%\com.eo.kancolle-browser`）。起動直後は `lib.rs` が `data_local_dir` + 識別子で同じ場所を先に求める。旧配置は `migration.rs` が `sync/` と `local/` へ移す。OS 差は [platform.md](../SPEC/platform.md)。

### `sync/`（Drive 同期対象）

| パス | 中身 |
|---|---|
| `quest_progress.json` | 任務進捗 |
| `improved_equipment.json` | 改修履歴 |
| `senka_log.json` | 戦果ログ |
| `formation_memory.json` | 陣形の記憶 |
| `battle_logs/<id>.json` | 出撃記録 |
| `raw_api/` | 生 API ダンプ（有効時のみ） |

対象の定義は `drive_sync/mod.rs` の `SYNC_TARGETS`。同期の動きは [drive-sync.md](../SPEC/drive-sync.md)。

### データディレクトリ直下（同期しない）

| パス | 中身 |
|---|---|
| `google_drive_token.json` | Drive の OAuth トークン（機密） |
| `sync_manifest.json` | 同期状態 |
| `ca.key.pem` / `ca.cert.pem` | プロキシの CA（機密）。旧 `%LOCALAPPDATA%\kancolle-browser` から引き継ぐ |
| `EBWebView/` | 管理側 WebView のプロファイル（`localStorage` を含む） |

### `local/`（同期しない）

| パス | 中身 |
|---|---|
| `game_muted`、`formation_hint_enabled`、`taiha_alert_enabled`、`minimap_enabled`、`battle_info_enabled`、`fleet_cond_enabled`、`equipment_bonus_enabled`、`support_timer_enabled` | 設定フラグ（`1`/`0`。`settings.rs`。変更するまで作られない） |
| `raw_api_enabled` | 生 API 保存の設定 |
| `minimap_layout.json` | ミニマップの位置と幅（キャンバス座標）。旧 `minimap_position.json`・`minimap_size.json` は 1 度だけ読む |
| `management_tab.json` | 管理ウィンドウで最後に開いていたタブ |
| `window_layout.json` | 窓 7 枚の位置・大きさ・開閉 |
| `screenshot_settings.json` | スクリーンショット設定 |
| `last_exercise_at_ms.json` | 直近の演習時刻 |
| `support_timers.json` | 支援タイマー（旧 `nozaki_supply_timer.json` も読む） |
| `dmm_cookies.json` | DMM の Cookie（機密） |
| `selector-templates.json`、`equipment-bonus-templates.json` | 画面認識の参照。`scripts/offline/` で生成（[client-ui.md](../SPEC/client-ui.md)） |
| `cache/kcs2/…` | ゲーム素材のキャッシュ |
| `game-webview/` | ゲーム用 WebView のプロファイル |
| `logs/session_*.log` | 診断ログ（[diagnostics.md](../SPEC/diagnostics.md)） |
| `action_logs/actions_YYYYMMDD.jsonl` | 操作ログ（90日・200ファイル） |
| `action_logs/screenshots/` | 画面判定の標本 |

データディレクトリ外: スクリーンショットの既定保存先は実行ファイルと同じ場所の `screenshot/`（設定で変更可）。
