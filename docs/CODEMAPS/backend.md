# バックエンド地図（`src-tauri/src`）

最終照合: 2026-12-28 / v0.6.0

「主な公開項目」は関数・型。**太字**は Tauri コマンド。登録一覧は `lib.rs` の `generate_handler!`。

## ルート

| ファイル | 責務 | 主な公開項目 |
|---|---|---|
| `main.rs` | 実行ファイルの入口 | `lib.rs` の `run` を呼ぶ |
| `lib.rs` | 起動手順、共有状態 `AppState`、コマンド登録 | `run` |
| `action_log.rs` | 操作・イベントの JSON Lines 記録 | `init` `record` `log` `flush` `get_recent` |
| `ca.rs` | プロキシ用 CA の信頼ストア登録 | **`is_ca_installed`** **`install_ca_cert`** |
| `commands.rs` | データ参照・記録操作・Drive などのコマンド | **`get_expeditions`** **`check_expedition_cmd`** **`get_sortie_quests`** **`get_active_quest_ids`** **`check_sortie_quest_cmd`** **`get_map_recommendations`** **`check_map_recommendation_cmd`** **`get_improvement_list`** **`get_ship_list`** **`get_equipment_list`** **`get_owned_formation_inventory`** **`resolve_event_formation_data`** **`get_battle_logs`** **`get_event_map_statuses`** **`get_air_bases`** **`get_quest_progress`** **`update_quest_progress`** **`clear_quest_progress`** **`clear_improved_history`** **`clear_battle_logs`** **`clear_raw_api`** **`set_raw_api_enabled`** **`get_raw_api_enabled`** **`drive_login`** **`drive_logout`** **`get_drive_status`** **`drive_force_sync`** **`get_action_log`** **`get_current_screen`** **`get_current_fleet`** **`get_quest_filters`** **`get_screen_sample_summary`** **`get_proxy_port`** **`log_frontend_event`** **`log_frontend_events`** |
| `control_bar.rs` | コントロールバーに出す状態 | **`get_control_bar_state`** `notify_overlay_settings` |
| `commands/cache.rs` | ゲームキャッシュの読み出し・消去、ブラウザデータ初期化 | **`get_cached_resource`** **`get_map_layout`** **`clear_resource_cache`** **`clear_browser_cache`** **`reset_browser_data`** |
| `cookie.rs` | DMM Cookie の保存と復元 | **`save_game_cookies`** **`clear_cookies`** `restore_cookies_native` `collect_dmm_cookies` |
| `diagnostics.rs` | 起動ごとの診断ログ | `init` `attach` `frontend_event` `redact_sensitive` `shutdown` |
| `equipment_bonus.rs` | 装備ボーナスの星表示（ローカルの版固定データで照合） | `start` `stars` `on_click` `may_observe` `invalidate` |
| `equipment_bonus_tests.rs` | 上のテスト | — |
| `equipment_selector.rs` | 装備選択画面の一覧を所持装備から再構成 | `observe_api` `list` `rows` `assigned` `distrust` |
| `events.rs` | Tauri イベント名の定数 | 定数のみ |
| `game_init.js` | ゲーム WebView に注入する初期化スクリプト | — |
| `log_io.rs` | ログファイルの書き込み・世代整理・定期 flush | `open_append` `write_line` `flush_all` `cleanup_files` `start_periodic_flush` |
| `map_layout.rs` | キャッシュしたゲーム資材からマップ配置を組む | `resource_key` `build_layout` `spots_only` |
| `migration.rs` | 旧データ配置を `sync/` `local/` へ移す | `migrate_data_dir` |
| `minimap_window.rs` | ミニマップの位置・大きさ・調整 | **`set_minimap_adjusting`** **`move_minimap`** **`resize_minimap`** **`reset_minimap_layout`** **`save_minimap_layout`** `restore` `reposition` `show` `clear` |
| `mouse_hook.rs` | ゲーム窓のクリックを受動的に監視（Windows） | `install` `uninstall` `consume_clicks` `screen_sample_summary` |
| `nozaki_timer.rs` | 給糧艦タイマーと艦隊状態オーバーレイ | `sync` `update_ship_selection` `refresh_overlay` `reposition_overlay` |
| `overlay.rs` | キャンバス座標の変換、大破進撃警告、重ね表示の ON/OFF | **`dismiss_overlay`** **`set_*_enabled`** **`get_*_enabled`** `GameCanvas` `show_taiha_dialog` `reposition_*` |
| `practice_alert.rs` | 演習の締切までの分数 | `minutes_remaining` `record_exercise` |
| `sensitive.rs` | ログで伏せるキーの判定（`src/sensitive-keys.json` と共有） | `is_sensitive_key` |
| `settings.rs` | 画面設定の小さな永続化 | `persist_flag` `restore_flag` `persist_json` `restore_json` |
| `ship_selector.rs` | 編成の艦選択画面に重ねる cond 表示 | `start` `recognize` `rows` `invalidate` `signal_input` |
| `window_layout.rs` | 窓の位置・大きさ・開閉の保存と復元 | `restore_auxiliary` `restore_game` `reopen` `save` `start_autosave` |
| `window_toggle.rs` | バーからの画面の開閉 | **`toggle_view`** **`get_management_tab`** **`report_management_tab`** `open_views` `watch_foreground` `intercept_close_as_hide` |

## `api/` — 傍受した API の解析と状態更新

| ファイル | 責務 | 主な公開項目 |
|---|---|---|
| `mod.rs` | 受信順を守る FIFO の入口 | `process_api` `ApiDispatcher` |
| `parse.rs` | エンドポイントごとの解析 | `parse` `ParsedApi` |
| `dispatch.rs` | 解析結果を状態へ適用 | `apply` |
| `port.rs` | マスターと母港の処理 | `process_start2` `process_port` |
| `ship.rs` | 艦の更新・消費、装備マーク、先制対潜判定 | `build_ship_info` `process_ship3` `process_charge` `remove_consumed_ships` `collect_ship_marks` |
| `fleet.rs` | 編成変更と艦隊イベント | `process_hensei_change` `process_hensei_preset_select` `emit_fleet_update` `parse_expedition` `apply_expeditions` |
| `quest.rs` | 任務一覧から受託中を更新 | `process_questlist` |
| `battle.rs` | 出撃・戦闘の処理 | `is_battle_endpoint` `process_battle` |
| `battle/escape.rs` | 退避艦の特定 | `ship_ids` |
| `battle/exercise.rs` | 演習結果 | `process_exercise_result` |
| `battle/taiha.rs` | 進撃すると沈むおそれのある艦の判定と知らせ | `ships_at_risk` `load_damage_control` `use_up_damage_control` `publish` |
| `battle/tests.rs` | 戦闘処理のテスト | — |
| `air_corps.rs` | 基地航空隊 | `parse_base_air_corps` `apply_set_plane` `apply_supply` `apply_battle_attack` |
| `battle_info.rs` | 戦闘情報（交戦形態・制空）と大破の予告 | `show_battle_info_overlay` `hide_battle_info_overlay` `refresh_taiha_notice` |
| `formation.rs` | 陣形の記憶と陣形ヒント | `load_memory` `remember_selection` `show_formation_hint` `hide_formation_hint` |
| `minimap.rs` | ミニマップへの送信 | `update_minimap_overlay` `send_minimap_data` |
| `screen.rs` | API から現在画面を推定 | `update_from_api` `has_fleet_tabs` |
| `tests.rs` | 解析と状態更新のテスト | — |
| `dto/mod.rs` | DTO のモジュール宣言 | — |
| `dto/{member,request}.rs` | 会員系の応答と、リクエストの型 | `Api*Response` `*Req` |
| `dto/{battle,air_corps,ranking}.rs` | 戦闘・基地航空隊・ランキングの型 | `ApiBattleResponse` ほか |
| `models/mod.rs` | 状態の型 | `GameState` `GameStateInner` `ShipInfo` |
| `models/wire.rs` | API の生の型 | `ApiResponse` `ApiStart2` `ApiPort` |
| `models/summary.rs` | フロントへ渡す型 | `PortSummary` `FleetSummary` `ShipListResponse` |
| `models/air_base.rs` | 基地航空隊の型 | `AirBase` |

## `battle_log/` — 出撃記録（[設計](../SPEC/battle-log.md)）

| ファイル | 責務 | 主な公開項目 |
|---|---|---|
| `mod.rs` | 型と出撃の開始・移動・帰投 | `BattleLogger` `SortieRecord` `on_sortie_start` `on_map_next` `on_port` |
| `parser.rs` | 昼戦・夜戦・結果の解析と HP 計算 | `on_battle` `on_midnight_battle` `on_battle_result` |
| `friendly_hp.rs` | 味方の HP とダメコンの消費 | `FriendlyHp` |
| `parser/tests.rs` | HP 計算のテスト。実記録との照合 2 件は `--ignored` | — |
| `storage.rs` | JSON の保存・読み込み・中断記録の修復 | `save_to_disk` `get_records_by_date_range` `reload_from_disk` |
| `raw.rs` | API 全ログの書き出し | `save_to_disk` |

## `proxy/` `game_window/`

| ファイル | 責務 | 主な公開項目 |
|---|---|---|
| `proxy/mod.rs` | ローカル MITM プロキシ、API の抽出、資材キャッシュ | `start_proxy` `ca_pem_path` |
| `game_window/mod.rs` | ゲームウィンドウの生成・拡大率・消音 | — |
| `game_window/tests.rs` | 上のテスト | — |
| `game_window/platform.rs` | OS 別実装の切り替え | `implementation::*` |
| `game_window/windows.rs` | WebView2 固有の処理 | `configure_webview` `capture_game_image` `set_muted` |
| `game_window/macos.rs` | WKWebView 固有の処理 | `configure_webview` `set_muted` |
| `game_window/screenshot.rs` | 撮影と保存先の設定 | **`take_game_screenshot`** **`get_screenshot_settings`** **`set_screenshot_settings`** **`get_default_screenshot_settings`** **`choose_screenshot_directory`** |
| `game_window/webview_diagnostics.rs` | DMM と子フレームの読み取り専用診断 | `install` |

## 機能モジュール

| ファイル | 責務 | 主な公開項目 |
|---|---|---|
| `drive_sync/mod.rs` | 同期の型とマニフェスト | `SyncCommand` `load_manifest` `save_manifest` |
| `drive_sync/auth.rs` | Google OAuth | `authenticate` `try_restore_auth` `logout` |
| `drive_sync/engine.rs` | 同期ループ | `start_sync_engine` |
| `drive_sync/files.rs` | Drive のファイル操作 | `upload_file` `download_file` `list_files` `delete_file` |
| `expedition/mod.rs` | 遠征条件の定義と判定 | `get_all_expeditions` `check_expedition` |
| `improvement/mod.rs` | 改修一覧と改修履歴 | `build_improvement_list` `load_improved_history` |
| `quest_progress/mod.rs` | 任務進捗の加算 | `on_battle_result` `on_exercise_result` `manual_update` `get_active_progress` |
| `quest_progress/storage.rs` | 進捗の保存と定期リセット | `load_progress` `save_progress` `check_resets` |
| `senka/mod.rs` | 戦果の記録と集計 | `SenkaTracker` `decrypt_ranking`（再公開） |
| `senka/support.rs` | 月・更新時刻・締切、ファイル読み書き | `current_ranking_month` `ranking_data_cutoff` |
| `senka/ranking.rs` | ランキング復号 | `decrypt_ranking` |
| `senka/tests.rs` | 戦果のテスト | — |
| `sortie_quest/mod.rs` | 出撃任務と海域おすすめの編成判定 | `get_all_sortie_quests` `check_sortie_quest` `check_map_recommendation` |
| `sortie_quest/tests.rs` | 上のテスト | — |
| `ui_event/mod.rs` | クリック座標と画面から UI イベントを判定 | `detect_event` `Screen` `UiEvent` |
| `ui_event/tests.rs` | 上のテスト | — |

`overlay.rs` `window_toggle.rs` `game_window/mod.rs` `lib.rs` のコマンド名は `generate_handler!` を参照。
