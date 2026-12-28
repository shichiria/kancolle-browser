# データフロー

最終照合: 2026-12-28 / v0.6.0

ゲームの API レスポンスが画面に出るまでの経路は「プロキシ → FIFO キュー → パース → GameState 更新 → Tauri イベント → React」の一本道である。フロントエンドからの取得（invoke）と、ディスクへの保存はこの経路から枝分かれする。

エンドポイントごとの処理内容は [api-intercept.md](./api-intercept.md)、状態の中身は [architecture.md](./architecture.md) の 6 章。

## 1. 経路の全体

```
game-content (WebView)
   │ ① リクエスト
   ▼
proxy::KanColleHandler
   handle_request   /kcsapi/ ならボディを読み取り request_data に保存
   handle_response  /kcsapi/ → handle_api_response
                    それ以外 → maybe_cache_resource (/kcs2/ のみ local/cache へ)
   │ ② api::process_api(endpoint, json, request_body)   … キューに積むだけ
   │ ③ emit "kancolle-api" { endpoint }
   ▼
api::ApiDispatcher（単一コンシューマ, tauri::async_runtime::spawn）
   ④ screen::update_from_api      画面推定の更新（AppState.navigation）
   ⑤ parse::parse                 ParsedApi へ変換（ロック外）
   ⑥ allocate_raw_api_filename    短い write lock（I/O なし）
   ⑦ save_raw_api_to_disk         ロック外で raw 保存（有効時のみ）
   ⑧ write lock 取得
        raw 保存できていれば同期エンジンへ UploadChanged
        equipment_selector::assigned（更新前の装備割当）
        dispatch::apply            状態更新・保存・emit・オーバーレイ操作
        equipment_selector::observe_api / distrust
   ▼
Tauri イベント ──▶ React（App.tsx ほか）──▶ 必要に応じて invoke で詳細取得
```

## 2. プロキシ段

- 起動は `proxy::start_proxy`。`127.0.0.1:19080` を試し、使えなければ OS 割り当てポート（`bind_proxy_listener`）。確保したリスナーをそのまま hudsucker に渡す（再バインドしない）。
- MITM 対象の判定は `should_intercept`（[architecture.md](./architecture.md) 9 章）。
- リクエストとレスポンスの対応付けは `RequestDataMap`（`HashMap<SocketAddr, (uri, body)>`）。`handle_request` でクライアントアドレスをキーに保存し、`handle_response` で取り出して削除する。対応が見つからないときは空の URI として扱い、キャッシュ側の分岐に入る（`/kcs2/` を含まないので何もしない）。
- `handle_api_response`:
  1. URI から `/kcsapi/` 以降を切り出し、クエリ文字列を落としてエンドポイント名にする。
  2. ボディを読み切る。`content-encoding` に `gzip` を含めば `decompress_gzip`（失敗時は元のバイト列のまま続行）。
  3. 先頭の `svdata=` を除去。
  4. `api::process_api` を呼び、`kancolle-api` を emit。
  5. 元のバイト列（圧縮されたまま）でレスポンスを組み立て直してゲームへ返す。
- `maybe_cache_resource`: ステータス 200 かつパスに `/kcs2/` を含み、キャッシュ先にまだファイルが無いものだけ保存する。gzip / brotli は展開して保存。書き込みは `tokio::spawn` で応答を待たせない。既にあるファイルは上書きしない。

## 3. 順序保証（ApiDispatcher）

`api::process_api` は `ApiWorkItem { endpoint, json, request_body }` を `mpsc::unbounded_channel` に送るだけで戻る。受信側は1タスクで、1件ずつ ④〜⑧ を終えてから次を取り出す。raw 保存が遅くても後続のレスポンスが先に状態へ反映されることはない。

ロックの取り方:

| 区間 | ロック | していること |
|---|---|---|
| ⑤ パース | なし | JSON → `ParsedApi` |
| ⑥ | `GameStateInner` write（短時間） | raw ファイル名と連番の確保のみ |
| ⑦ | なし | raw ファイル書き込み |
| ⑧ | `GameStateInner` write | 状態更新。この中で同期的なファイル保存（改修履歴・陣形記憶・任務進捗・戦闘ログ）と emit、オーバーレイ WebView への eval も行う |

画面推定（④）だけは `AppState.navigation` の `std::sync::Mutex` を使い、`GameState` のロックとは独立している。

## 4. GameState 更新の型

| 型 | 例 |
|---|---|
| 全置換 | `api_start2/getData`（master）、`api_port/port`（`profile.ships` / `fleets`）、`slot_item` / `require_info`（`profile.slotitems`） |
| 差分 | `ship3` / `ship_deck` / `slot_deprive` / `slot_exchange_index` / `powerup` / `getship`（該当艦だけ入れ替え）、`hensei/change`、`destroyship` / `destroyitem2`、`createitem`、`remodel_slot` |
| キャッシュの書き換え | `material` / `ndock` / 戦闘結果の HP は `sortie.last_port_summary` を直接書き換えて `port-data` を再送 |
| ロガー委譲 | 出撃系は `battle_log::BattleLogger`（`on_sortie_start` / `on_map_next` / `on_battle` / `on_midnight_battle` / `on_battle_result` / `on_port`）。詳細は [battle-log.md](./battle-log.md) |

`fleet::emit_fleet_update` は編成・装備系の差分 API の共通出口で、`profile` から `FleetSummary` を作り直して `fleet-updated` を送る。艦隊名と遠征情報はレスポンスに含まれないため `last_port_summary` の値を引き継ぐ。その後 `nozaki_timer::sync` を呼ぶ。

## 5. イベント（Rust → フロントエンド）

イベント名の正は `src-tauri/src/events.rs`、フロントエンド側は `src/constants.ts::EVENTS`。両者の一致は `events.rs` のテスト `frontend_event_registry_stays_in_sync` が確認する。

| イベント | ペイロード | 発行箇所 | 主な購読側 |
|---|---|---|---|
| `proxy-ready` | `u16` | `lib.rs` setup | `App.tsx` |
| `kancolle-api` | `{ endpoint }` | `proxy::handle_api_response`（全 API） | `App.tsx`, `DebugTab` |
| `port-data` | `PortSummary` | `port::process_port`、`dispatch`（material / ndock）、`battle`（battleresult） | `App.tsx` |
| `fleet-updated` | `Vec<FleetSummary>` | `fleet::emit_fleet_update` | `App.tsx` |
| `sortie-update` | `SortieRecordSummary` | `battle::process_battle`（start / next / battleresult） | `App.tsx`, `EventTab` |
| `sortie-complete` | `SortieRecordSummary` | `port::process_port`（出撃中だった場合） | `App.tsx`, `EventTab` |
| `quest-list-updated` | `Vec<ActiveQuestDetail>` | `quest::process_questlist`、`dispatch`（stop / clearitemget） | `App.tsx` |
| `quest-started` / `quest-stopped` | `i32` | `dispatch` | `SortieQuestChecker` |
| `quest-progress-updated` | `Vec<QuestProgressSummary>` | `battle`（battleresult）、`battle/exercise.rs`、`commands::update_quest_progress` / `clear_quest_progress` | `App.tsx` |
| `quest-filters-changed` | `{ period, category }` | `api/screen.rs`、`mouse_hook.rs` | `DebugTab` |
| `senka-updated` | `SenkaSummary` | `port`、`battle`、`battle/exercise.rs`、`dispatch`（clearitemget / ranking）、`drive_sync/engine.rs` | `App.tsx` |
| `improvement-updated` | `()` | `dispatch`（remodel_slot 成功） | `ImprovementTab` |
| `air-base-updated` | `Vec<AirBase>` | `air_corps::emit_air_base_update` | `KantaiView` |
| `event-map-updated` | `Vec<EventMapStatus>` | `dispatch`（mapinfo / select_eventmap_rank）、`battle`（暫定ゲージ） | `EventTab` |
| `management-tab-requested` | タブ名 `String` | `window_toggle::toggle_view` | `useManagementTab` |
| `overlay-settings-changed` | `()` | `control_bar::notify_overlay_settings` | `OverlaySettingsTab` |
| `screen-changed` | 画面名 `String` | `api/screen.rs`、`mouse_hook.rs` | `DebugTab` |
| `fleet-view-changed` | `Option<u32>` | `api/screen.rs`、`mouse_hook.rs` | `KantaiView`, `DebugTab` |
| `drive-sync-status` | `SyncStatus` | `drive_sync/engine.rs` | `App.tsx` |
| `drive-data-updated` | `()` | `drive_sync/engine.rs` | `App.tsx` |
| `click-event` | クリック情報 | `mouse_hook.rs` | `DebugTab` |
| `click-screenshot` | スクリーンショット情報 | `mouse_hook.rs`（debug ビルドのみ。定数も `#[cfg(debug_assertions)]`） | `DebugTab` |

`events.rs` に無い名前で発行されているものが1つある: `battle::process_battle` の `api_req_map/start` が文字列リテラル `"sortie-start"`（`{ in_sortie: true }`）を emit する。`src/` と `public/` にこの名前の購読は無い。

オーバーレイ系（`game-overlay`、`formation-hint` など）は Tauri イベントではなく、Rust から WebView へ `eval` で関数を呼ぶ（`window.showTaihaWarning(...)`、`window.updateMinimap(...)`、`window.hideMinimap()` など）。詳細は [overlay.md](./overlay.md)。

## 6. 代表的な流れ

### 6.1 母港（`api_port/port`）

`port::process_port` の順序:

1. 出撃中なら `battle_logger.on_port()` で確定 → `battle_logs/{id}.json` を同期通知 → `sortie-complete` → ミニマップと戦闘情報オーバーレイを隠す。
2. `quest_progress::check_resets`。
3. `profile.ships` / `fleets` / `combined_flag` を置換 → `nozaki_timer::sync(PortRefresh)`。
4. `FleetSummary`（ダメコン・司令部施設・特殊装備・先制対潜・遠征）と `DockSummary` を組み立て、`PortSummary` を `sortie.last_port_summary` に保持して `port-data`。
5. `api_basic.api_experience` から提督経験値を取り `senka.update_experience` → `senka-updated`（変化またはチェックポイント通過時は同期通知）。

### 6.2 出撃

| API | 状態更新 | emit / 表示 |
|---|---|---|
| `api_req_map/start` | 退避記録クリア、基地航空隊の攻撃履歴クリア、`on_sortie_start` | `air-base-updated`（クリアした場合）、`sortie-start`、`sortie-update`、ミニマップ、陣形ヒント |
| `api_req_map/next` | `pending_escape_ship_ids` クリア、`on_map_next`、1-6 ゴール（`api_event_id == 9`）で EO 戦果加算 | 大破進撃警告、陣形ヒント（警告表示時は出さない）、`sortie-update`、ミニマップ、`senka-updated` |
| 昼戦 | `on_battle`、基地航空隊の損耗反映、陣形記憶の保存 | `air-base-updated`、陣形ヒントを隠す、戦闘情報オーバーレイ |
| 夜戦 | `on_midnight_battle` | 夜戦開始型（`sp_midnight` / `ec_night_to_day`）のみ戦闘情報オーバーレイ |
| `goback_port` | `pending_escape_ship_ids` を `escaped_ship_ids` へ確定 | なし |
| `battleresult` | `on_battle_result`、退避候補の記録、艦 HP 反映、任務進捗、イベントゲージ暫定値、戦果 | `port-data`、`quest-progress-updated`、`event-map-updated`、`senka-updated`、`sortie-update`、ミニマップ |
| `api_port/port` | 6.1 | `sortie-complete`、`port-data` |

### 6.3 編成・装備の変更

`hensei/change` はレスポンスに `api_data` が無く、リクエストボディ（`api_id` / `api_ship_idx` / `api_ship_id`）だけで `profile.fleets` を更新する。装備変更（`slotset` など）はログのみで、続いて届く `ship3` / `ship_deck` で艦データを更新する。いずれも最後は `fleet-updated`。

## 7. フロントエンドからの取得（invoke）

イベントは「変わった」ことと要約を運び、一覧系は invoke で都度取得する。コマンド全件は [api-intercept.md](./api-intercept.md) 6 章。

| 種類 | 例 | ロック |
|---|---|---|
| 読み取り | `get_ship_list`、`get_equipment_list`、`get_battle_logs`、`get_air_bases`、`get_event_map_statuses`、`get_improvement_list` | `GameStateInner` read |
| 読み取りだが write | `get_quest_progress`（欠けた進捗の移行と保存を行うため） | write |
| 判定 | `check_expedition_cmd`、`check_sortie_quest_cmd`、`check_map_recommendation_cmd`（`fleet_index` は 0 始まり） | read |
| 静的データ | `get_expeditions`、`get_sortie_quests`、`get_map_recommendations` | なし |
| 更新 | `update_quest_progress`、`clear_*`、`set_raw_api_enabled` | write |
| 実行時状態 | `get_proxy_port`、`get_current_screen`、`get_current_fleet`、`get_quest_filters` | `AppState` の Mutex |

## 8. 保存と同期

| データ | ファイル | 書き込む契機 | 同期通知 |
|---|---|---|---|
| 出撃記録 | `sync/battle_logs/{id}.json` | `BattleLogger`（[battle-log.md](./battle-log.md)） | 母港帰投時 |
| 任務進捗 | `sync/quest_progress.json` | 戦闘結果・演習結果・手動更新・リセット | 戦闘結果・演習結果で変化時 |
| 改修履歴 | `sync/improved_equipment.json` | `remodel_slot` 成功 | あり |
| 戦果 | `sync/senka_log.json` | `SenkaTracker` | 変化時 |
| 陣形記憶 | `sync/formation_memory.json` | 昼戦 API | あり |
| raw API | `sync/raw_api/*.json` | 全 API（有効時） | 保存成功ごと |
| 設定 | `local/*` | 各設定コマンド | 対象外 |
| Cookie | `local/dmm_cookies.json` | `dmm.com` を含む URL への遷移の3秒後、ゲームウィンドウを閉じるとき、アプリ終了時 | 対象外 |

同期通知は `api::notify_sync`（`sync_notifier` があれば `SyncCommand::UploadChanged` を `try_send`。チャネルが詰まっていれば捨てる）。同期エンジン側の動作・競合解決・リモート反映後の再読込は [drive-sync.md](./drive-sync.md)。
