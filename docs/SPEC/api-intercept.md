# API 傍受・ディスパッチ・コマンド

最終照合: 2026-12-28 / v0.6.0

ゲームの `/kcsapi/*` 通信はローカルプロキシで読み取り、`api::process_api` → `ApiDispatcher` → `parse::parse` → `dispatch::apply` の順に処理する。本書はプロキシの仕様、エンドポイントごとの処理表、DTO の場所、Tauri コマンド全件をまとめる。経路の時系列は [data-flow.md](./data-flow.md)。

## 1. プロキシ（`src-tauri/src/proxy/mod.rs`）

| 項目 | 内容 |
|---|---|
| 実装 | hudsucker の `HttpHandler` を `KanColleHandler` が実装 |
| 待ち受け | `127.0.0.1:19080`（`start_proxy` 内 `PREFERRED_PORT`）。使用中なら OS 割り当て |
| CA | `{data_dir}/ca.key.pem`, `ca.cert.pem`。無ければ生成（CN `KanColle Browser CA`、O `KanColle Browser`）。旧保存先 `data_local_dir()/kancolle-browser` からの移行あり |
| MITM 対象 | ホストが `.kancolle-server.com` で終わる / `kancolle-server.com` / IP アドレス（`should_intercept`） |
| API 判定 | URI のパスに `/kcsapi/` を含む |
| リクエスト本文 | `handle_request` が読み取り `RequestDataMap`（キー: クライアントの `SocketAddr`）に保存 |
| レスポンス復号 | gzip のみ展開 → `svdata=` 除去（`handle_api_response`） |
| フロントへの通知 | `kancolle-api` イベント、ペイロードは `ApiEvent { endpoint }` のみ |
| リソースキャッシュ | `/kcs2/` を含む 200 応答を `{data_dir}/local/cache/kcs2/...` に保存（gzip / brotli は展開）。既存ファイルは上書きしない |

WebView からプロキシへの接続方法は OS で異なる。

| OS | 方法 | 場所 |
|---|---|---|
| Windows | WebView2 起動引数 `--proxy-server=http://127.0.0.1:{port}` と `--proxy-bypass-list=*.dmm.com;*.dmm-corp.com;*.dmm.co.jp;*.dmmgames.com;*.dmmapis.com` | `game_window/windows.rs::configure_webview` |
| macOS | `WebviewBuilder::proxy_url` + `data_store_identifier` | `game_window/macos.rs::configure_webview` |

## 2. 入口とキュー（`src-tauri/src/api/mod.rs`）

- `process_api(app, endpoint, json_str, request_body)` は `ApiWorkItem` をキューへ積むだけ。debug ビルドでは action log に `API` を1行残す。
- `ApiDispatcher::start` が単一の受信タスクを起動する。1件ごとの処理は `screen::update_from_api` → `parse::parse` → raw 保存 → `dispatch::apply` → `equipment_selector::observe_api`。
- `notify_sync(state, paths)` は Drive 同期エンジンへの変更通知。

## 3. ディスパッチ表

`parse::parse` がエンドポイント文字列の完全一致で `ParsedApi` に変換し、`dispatch::apply` が処理する。型付きのパースは `parse_typed`（`ApiResponse<T>` として読み、`api_data` が無ければ指定の既定値、失敗すれば `Other`）。

### 3.1 状態を更新するもの

| エンドポイント (`/kcsapi/` 以下) | ParsedApi | 入力 | 処理 | emit |
|---|---|---|---|---|
| `api_start2/getData` | `Start2` | res | `port::process_start2`（master 5種を置換） | — |
| `api_port/port` | `Port` | res | `port::process_port` | `sortie-complete`（出撃中のみ）、`port-data`、`senka-updated` |
| `api_get_member/slot_item` | `SlotItem` | res | `profile.slotitems` を置換 | — |
| `api_get_member/require_info` | `SlotItem` | res の `api_slot_item` | 同上 | — |
| `api_get_member/questlist` | `QuestList` | res | `quest::process_questlist`（`api_state` 2/3 を追加、1 を削除） | `quest-list-updated` |
| `api_req_quest/start` | `QuestStart` | req `api_quest_id` | `active_quests` に追加 | `quest-started` |
| `api_req_quest/stop` | `QuestStop` | req | `active_quests` / `active_quest_details` から削除 | `quest-list-updated`、`quest-stopped` |
| `api_req_quest/clearitemget` | `QuestClear` | req + res `api_bounus` | 同上 + 戦果ボーナス加算（`extract_senka_from_clearitemget`: `api_type == 18` を `senka::senka_item_bonus` で換算） | 同上 + `senka-updated` |
| `api_req_hensei/change` | `HenseiChange` | req | `fleet::process_hensei_change`（`api_ship_id` -2: 旗艦以外解除 / -1: 位置の艦を外す / 正: 配置・入れ替え） | `fleet-updated` |
| `api_req_hensei/preset_select` | `HenseiPresetSelect` | res | `fleet::process_hensei_preset_select`（他艦隊から引き抜き） | `fleet-updated` |
| `api_get_member/ship3`、`api_get_member/ship_deck` | `Ship3` | res `api_ship_data` / `api_deck_data` | `ship::process_ship3` | `fleet-updated` |
| `api_req_kaisou/slot_deprive` | `SlotDeprive` | res `api_ship_data.api_set_ship` / `api_unset_ship` | `ship::process_slot_deprive` | `fleet-updated` |
| `api_req_kaisou/slot_exchange_index` | `SlotExchange` | res `api_ship_data` | `ship::process_slot_exchange` | `fleet-updated` |
| `api_req_kaisou/powerup` | `Powerup` | req `api_id_items` / `api_slot_dest_flag` + res | `ship::remove_consumed_ships` → `ship::process_powerup` | `fleet-updated` |
| `api_req_hokyu/charge` | `Charge` | res `api_ship[]` | `ship::process_charge`（燃料・弾薬） | `fleet-updated` |
| `api_req_kousyou/getship` | `GetShip` | res `api_ship` / `api_slotitem` | `ship::process_getship` | `fleet-updated` |
| `api_req_kousyou/destroyship` | `DestroyShip` | req `api_ship_id`（カンマ区切り）/ `api_slot_dest_flag` | `ship::remove_consumed_ships`（艦・装備・全艦隊から除去） | `fleet-updated` |
| `api_req_kousyou/destroyitem2` | `DestroyItem2` | req `api_slotitem_ids` | `profile.slotitems` から削除 | — |
| `api_req_kousyou/createitem` | `CreateItem` | res | `api_create_flag == 1` なら `api_get_items[].api_slotitem` を追加 | — |
| `api_req_kousyou/remodel_slot` | `RemodelSlot` | req `api_slot_id` / `api_id` + res | 成功時: `apply_remodel_slot_inventory`（消費装備の削除と★更新）、改修履歴に追加・保存・同期通知 | `improvement-updated` |
| `api_get_member/material` | `MemberMaterial` | res | `last_port_summary` の資源8種を更新 | `port-data` |
| `api_get_member/ndock` | `MemberNDock` | res | `last_port_summary.ndock` を更新 | `port-data` |
| `api_get_member/deck` | `MemberDeck` | res | `profile.fleets` を更新 | `fleet-updated` |
| `api_get_member/mapinfo` | `MapInfoData` | res | `mapinfo_gauges`、`event_map_statuses`、`air_bases`（`air_corps::parse_air_bases`） | `event-map-updated`、`air-base-updated` |
| `api_req_map/select_eventmap_rank` | `EventMapRankSelected` | req + res `api_maphp` | `event_map_statuses` の該当海域を置換 | `event-map-updated` |
| `api_get_member/base_air_corps` | `BaseAirCorps` | res | `air_corps::parse_base_air_corps` | `air-base-updated` |
| `api_req_air_corps/set_plane` | `AirCorpsSetPlane` | req + res | `air_corps::apply_set_plane` | `air-base-updated` |
| `api_req_air_corps/set_action` | `AirCorpsSetAction` | req | `air_corps::apply_set_action` | `air-base-updated` |
| `api_req_air_corps/supply` | `AirCorpsSupply` | req + res | `air_corps::apply_supply` | `air-base-updated` |
| `api_req_air_corps/change_name` | `AirCorpsChangeName` | req | `air_corps::apply_change_name` | `air-base-updated` |
| `api_req_air_corps/change_deployment_base` | `AirCorpsChangeDeployment` | req + res | `air_corps::apply_change_deployment` | `air-base-updated` |
| `api_port/airCorpsCondRecoveryWithTimer` | `AirCorpsCondRecovery` | req + res | `air_corps::apply_supply` を流用 | `air-base-updated` |
| `api_req_practice/battle_result` | `ExerciseResult` | res | `battle::process_exercise_result`（演習時刻記録、戦果、任務進捗） | `senka-updated`、`quest-progress-updated` |
| `api_req_ranking/mxltvkpyuklh` | `Ranking` | res | `senka::decrypt_ranking`（提督名は `last_port_summary` から）→ `senka.confirm_ranking` | `senka-updated` |
| `api_req_mission/result` | `MissionResult` | res | ログ出力のみ（状態は変えない） | — |

基地航空隊の詳細は [air-corps.md](./air-corps.md)、戦果は [senka.md](./senka.md)、任務進捗は [quest-progress.md](./quest-progress.md)。

### 3.2 ログのみ（`ParsedApi::LogOnly`）

状態は後続の API で更新されるため何もしない。

`api_req_kaisou/slotset`、`api_req_kaisou/slotset_ex`、`api_req_kaisou/unsetslot_all`、`api_req_kaisou/preset_slot_select`、`api_req_kaisou/remodeling`、`api_req_kousyou/createship`、`api_req_kousyou/createship_speedchange`、`api_req_mission/start`、`api_req_practice/battle`、`api_req_practice/midnight_battle`

### 3.3 戦闘系（`ParsedApi::Battle`）

`battle::is_battle_endpoint` が次の接頭辞に一致するものを `serde_json::Value` のまま `battle::process_battle` に渡す（3.1 の `api_req_map/select_eventmap_rank` は先に完全一致するので対象外）。

`/kcsapi/api_req_map/`、`/kcsapi/api_req_sortie/`、`/kcsapi/api_req_battle_midnight/`、`/kcsapi/api_req_combined_battle/`

| 区分 | エンドポイント | 処理 |
|---|---|---|
| 出撃開始 | `api_req_map/start` | `on_sortie_start`、ミニマップ、陣形ヒント |
| 進撃 | `api_req_map/next` | 大破進撃警告、`on_map_next`、陣形ヒント、1-6 ゴール戦果 |
| 昼戦 | `api_req_sortie/{battle, airbattle, ld_airbattle, ld_shooting, night_to_day}`、`api_req_combined_battle/{battle, battle_water, each_battle, each_battle_water, ec_battle, ld_airbattle, ld_shooting}` | `on_battle`、基地航空隊損耗、陣形記憶、戦闘情報オーバーレイ |
| 夜戦 | `api_req_battle_midnight/{battle, sp_midnight}`、`api_req_combined_battle/{midnight_battle, sp_midnight, ec_midnight_battle, ec_night_to_day}` | `on_midnight_battle`、夜戦開始型は戦闘情報オーバーレイ |
| 退避確定 | `api_req_sortie/goback_port`、`api_req_combined_battle/goback_port` | `pending_escape_ship_ids` → `escaped_ship_ids` |
| 戦闘結果 | `api_req_sortie/battleresult`、`api_req_combined_battle/battleresult` | `on_battle_result`、退避候補（`battle/escape.rs::ship_ids`）、HP 反映、任務進捗、イベントゲージ暫定値、戦果 |
| その他 | 上記以外の接頭辞一致 | ログのみ（`Unhandled battle endpoint`） |

戦闘データの解析と出撃記録は [battle-log.md](./battle-log.md)、大破警告・陣形ヒント・戦闘情報・ミニマップは [overlay.md](./overlay.md)。

大破進撃警告の判定（`api_req_map/next`）: `taiha_alert_enabled` が ON、対象は出撃艦隊（連合艦隊は第1・第2艦隊）、`0 < hp/maxhp <= 0.25`、ダメコン（装備アイコン種別 14）未装備。連合艦隊の第2艦隊旗艦（`is_taiha_warning_exempt`）と退避済みの艦（`escaped_ship_ids`）は除外。

### 3.4 どれにも当たらないもの

`ParsedApi::Other` として何もしない（`Unhandled API endpoint` を info ログ）。raw 保存と `kancolle-api` の emit、画面推定は行われる。

### 3.5 画面推定（`api/screen.rs::from_api`）

ディスパッチとは別に、エンドポイントから現在の画面（`ui_event::Screen`）を推定して `AppState.navigation.current_screen` を更新する。変化時に `screen-changed`、必要に応じて `fleet-view-changed` / `quest-filters-changed` を emit し、`nozaki_timer::refresh_after_navigation` を呼ぶ。対応表と画面の定義は [kantai-window.md](./kantai-window.md) を参照。

## 4. DTO とモデルの場所

| 場所 | 内容 |
|---|---|
| `api/models/wire.rs` | `ApiResponse<T>`（`api_result` / `api_result_msg` / `api_data: Option<T>`）、`ApiStart2` と master 各型、`ApiPort`、`AdmiralBasic`、`PlayerShip`、`Fleet`、`RepairDock`、`Material`、`PlayerSlotItemApi` |
| `api/models/mod.rs` | 状態の型（`GameState`、`GameStateInner`、`MasterData`、`UserProfile`、`SortieState`、`UserHistory`、`ShipInfo`、`PlayerSlotItem`、`EventMapStatus` ほか） |
| `api/models/summary.rs` | フロントへ送る型（`PortSummary`、`FleetSummary`、`ShipSummary`、`SpecialEquip`、`ExpeditionInfo`、`DockSummary`、`ActiveQuestDetail`、`ShipListItem` / `ShipListResponse`、`EquipListItem` / `EquipListResponse`、`OwnedFormationItem` / `OwnedFormationInventory`） |
| `api/models/air_base.rs` | 基地航空隊の表示用（`AirBase`、`AirBasePlane`、`AirBaseDistance`、`AirBaseAttackWave`） |
| `api/dto/member.rs` | `ApiShip3Response`、`ApiSlotDepriveResponse`、`ApiExerciseResultResponse`、`ApiQuestListResponse`、`ApiHenseiPresetSelectResponse`、`ApiChargeResponse`、`ApiRemodelSlotResponse`、`ApiPowerupResponse`、`ApiSlotExchangeResponse`、`ApiGetShipResponse`、`ApiCreateItemResponse`、`ApiMissionResultResponse`、リクエスト `DestroyShipReq` / `PowerupReq` / `DestroyItem2Req` |
| `api/dto/request.rs` | `HenseiChangeReq`、`RemodelSlotReq`、`QuestReq` |
| `api/dto/battle.rs` | `ApiBattleResponse`、`ApiKouku`、`ApiKoukuStage1`、`ApiHougeki`、`ApiRaigeki`、`ApiMapNextResponse`、`ApiBattleResultResponse`、`ApiGetShip`、`ApiEnemyInfo` |
| `api/dto/air_corps.rs` | 基地航空隊のリクエスト・レスポンス、`BattleAirBaseAttacks` |
| `api/dto/ranking.rs` | `ApiRankingResponse`、`ApiRankingEntry`（難読化されたキー名のまま） |

方針: 使うフィールドだけ型付けし、ほぼ全フィールドに `#[serde(default)]` を付ける。ステータス系（`api_karyoku` など）と `api_slot`、`api_experience` は形が一定でないため `serde_json::Value` で受け、`ship::extract_stat_value` / `extract_slot_ids` で取り出す。リクエストボディは `serde_urlencoded` で読む。

## 5. 補助ロジック（`api/ship.rs`）

- `build_ship_info`: `PlayerShip` + master から `ShipInfo` を作る。master に無い艦は名前 `Unknown({id})`。
- `collect_ship_marks`: ダメコン名、遠征用の特殊装備（アイコン種別 25 ドラム缶 / 20 大発系）、先制対潜可否をまとめて求める。先制対潜の条件は [../KNOWLEDGE/oasw.md](../KNOWLEDGE/oasw.md)。
- `resolve_command_facility`: 旗艦の司令部施設が発動条件を満たすとき `command_facility_name` を設定する。

| 装備 ID | 条件（コード上） |
|---|---|
| 107 | `combined_flag > 0` かつ第1艦隊 |
| 413 | 非連合、旗艦が駆逐または軽巡、随伴がすべて駆逐または重雷装巡 |
| 272 | 第3艦隊かつ7隻 |

## 6. Tauri コマンド一覧

`lib.rs` の `invoke_handler` に登録されている 78 件。

### 6.1 `commands.rs`（35）

| コマンド | 引数 | 戻り値・動作 |
|---|---|---|
| `get_proxy_port` | — | `u16`（未起動時 0） |
| `get_expeditions` | — | `Vec<ExpeditionDef>` |
| `check_expedition_cmd` | `fleet_index`, `expedition_id` | `ExpeditionCheckResult` |
| `get_sortie_quests` | — | `Vec<SortieQuestDef>` |
| `get_active_quest_ids` | — | `Vec<ActiveQuestDetail>` |
| `check_sortie_quest_cmd` | `fleet_index`, `quest_id` | `SortieQuestCheckResult` |
| `get_map_recommendations` | — | `Vec<MapRecommendationDef>` |
| `check_map_recommendation_cmd` | `fleet_index`, `area` | `MapRecommendationCheckResult` |
| `get_battle_logs` | `limit?`(50), `offset?`(0), `date_from?`, `date_to?` | `{ records, total }`。日付2つがそろえば期間検索 |
| `get_event_map_statuses` | — | `Vec<EventMapStatus>` |
| `get_improvement_list` | — | `ImprovementListResponse` |
| `get_ship_list` | — | `ShipListResponse`（Lv 降順、同 Lv は艦 ID 昇順） |
| `get_equipment_list` | — | `EquipListResponse`（master ID ごとに集計） |
| `get_owned_formation_inventory` | — | `OwnedFormationInventory`（装備を1個ずつ。`hq_level` は母港未受信時 120） |
| `resolve_event_formation_data` | `source_url` | `https://kc.noro6.net/s/...` のリダイレクト先（`noro6.github.io/kc-web/`）から `data` を取り出す。それ以外の URL は拒否 |
| `clear_improved_history` / `clear_battle_logs` / `clear_raw_api` / `clear_quest_progress` | — | 各データの消去 |
| `set_raw_api_enabled` / `get_raw_api_enabled` | `enabled` / — | raw API 保存の切替・取得 |
| `get_quest_progress` | — | `Vec<QuestProgressSummary>` |
| `update_quest_progress` | `quest_id`, `area?`, `count?` | `bool`（変化時 `quest-progress-updated`） |
| `drive_login` / `drive_logout` / `get_drive_status` / `drive_force_sync` | — | Drive 同期（[drive-sync.md](./drive-sync.md)） |
| `get_action_log` | `limit?`(100) | メモリ上の action log |
| `get_current_screen` / `get_current_fleet` / `get_quest_filters` | — | 画面追跡の現在値 |
| `get_screen_sample_summary` | — | 画面サンプルの件数と保存先 |
| `get_air_bases` | — | `Vec<AirBase>` |
| `log_frontend_event` | `level`, `message`, `source?` | フロントのログ1件を保存 |
| `log_frontend_events` | `entries` | 同、まとめて（最大 64 件） |

### 6.2 `commands/cache.rs`（5）

`reset_browser_data`、`get_cached_resource`、`get_map_layout`、`clear_resource_cache`、`clear_browser_cache`

### 6.3 `window_toggle.rs`（2）・`control_bar.rs`（1）

| コマンド | 引数 | 戻り値・動作 |
|---|---|---|
| `toggle_view` | `view` | 画面を開く・前に出す・閉じる（[windows.md](windows.md) 7 節） |
| `get_management_tab` | — | 前回開いていた管理ウィンドウのタブ |
| `report_management_tab` | `tab` | 管理ウィンドウが表示中のタブを知らせる |
| `get_control_bar_state` | — | `ControlBarState`: 開いている画面、重ね表示の ON/OFF、出撃中か、大破艦、遠征、演習の締切 |

### 6.4 `game_window/`（10）

`open_game_window`、`close_game_window`、`set_game_zoom`（`zoom`）、`toggle_game_mute`（`muted`）、`get_game_mute`、`screenshot::take_game_screenshot`、`screenshot::get_screenshot_settings`、`screenshot::get_default_screenshot_settings`、`screenshot::set_screenshot_settings`、`screenshot::choose_screenshot_directory`

### 6.5 `overlay.rs`（15）・`minimap_window.rs`（5）

`dismiss_overlay`、`set_*_enabled` / `get_*_enabled` × `minimap` / `formation_hint` / `taiha_alert` / `battle_info` / `fleet_cond` / `equipment_bonus` / `support_timer`。

`set_minimap_adjusting`、`move_minimap`、`resize_minimap`、`reset_minimap_layout`、`save_minimap_layout`（[overlay.md](overlay.md) 1.4 節）。

### 6.6 `ca.rs`（2）・`cookie.rs`（2）

`ca::is_ca_installed`、`ca::install_ca_cert`、`cookie::save_game_cookies`、`cookie::clear_cookies`

## 7. 既知の制約

- API レスポンスの復号は gzip だけに対応する。brotli で届いた API レスポンスは展開されない（リソースキャッシュ側は brotli に対応）。
- リクエストとレスポンスの対応はクライアントアドレス単位で1件しか持たない。同一接続で複数リクエストが並行する通信方式では取り違える。
- `ParsedApi::Battle` のパース失敗時は JSON の先頭 200 文字をエラーログに出す。
- 演習の戦闘 API（`api_req_practice/battle`、`midnight_battle`）は処理していない。戦闘情報オーバーレイを演習に対応させる場合は `ParsedApi::Battle` に回し `battle::process_battle` に分岐を足す（`parse.rs` のコメント）。
