# システム構成 (Architecture)

最終照合: 2026-12-28 / v0.6.0

KanColle Browser は、艦これを専用ウィンドウで表示し、ゲームサーバーとの HTTPS 通信をローカルの MITM プロキシで読み取って、艦隊・戦闘・任務・戦果などを別ウィンドウに表示する Tauri v2 アプリである。ゲームへの入力は一切合成しない（読み取りのみ）。

- バージョン: `0.5.8`（`src-tauri/Cargo.toml` / `src-tauri/tauri.conf.json` / `package.json` の3か所で同じ値）
- identifier: `com.eo.kancolle-browser`
- 対応 OS: Windows / macOS（それ以外は `game_window/platform.rs` の `compile_error!` でビルド不可）

## 1. 全体像

```
[game ウィンドウ]
  game-content (WebView: DMM → 艦これ) ──HTTP(S)──▶ proxy (127.0.0.1:19080, hudsucker)
  game-overlay (透過 WebView)                          │  *.kancolle-server.com だけ MITM
                                                       │  /kcsapi/* → api::process_api()
                                                       │  /kcs2/*   → local/cache へ保存
                                                       ▼
                                          ApiDispatcher (FIFO, 単一コンシューマ)
                                            parse → raw 保存 → GameState 更新 → emit
                                                       │
            Tauri event (port-data ほか) ◀────────────┤
[management / kantai / quests / improvement / ships / event ウィンドウ]  (同一 React バンドル)
            invoke (Tauri コマンド 93 件) ──▶ commands.rs ほか ──▶ GameState / AppState
```

詳細な流れは [data-flow.md](./data-flow.md)、プロキシとディスパッチ表・コマンド一覧は [api-intercept.md](./api-intercept.md)。

## 2. 技術スタック

| 層 | 採用 | 備考 |
|---|---|---|
| デスクトップ枠 | Tauri 2（features: `tray-icon`, `macos-proxy`, `macos-private-api`, `unstable`） | `unstable` は1ウィンドウ複数 WebView（`Window::add_child`）に必要 |
| バックエンド | Rust 2021 edition、tokio | lib 名 `kancolle_browser_lib` |
| プロキシ | `ideamans-hudsucker` 0.25（hudsucker フォーク、`rcgen-ca`, `rustls-client`） | |
| フロントエンド | React 19 / TypeScript 5.8 / Vite 7 | dev サーバーは `localhost:1420` 固定（`vite.config.ts` の `strictPort`） |
| テスト | `cargo test`、Vitest 4 | [test-strategy.md](./test-strategy.md) |

依存クレート・パッケージの用途一覧は [../CODEMAPS/dependencies.md](../CODEMAPS/dependencies.md)。

## 3. ウィンドウと WebView

### 3.1 静的ウィンドウ（`tauri.conf.json` の `app.windows`）

すべて `visible: false` で作成され、同じ React バンドルを読み込む。表示内容は `src/App.tsx` が `getCurrentWindow().label` で切り替える。閉じるボタンは `window_toggle::intercept_close_as_hide` が横取りして非表示にする（破棄しない）。

| label | タイトル | 既定サイズ (最小) | 内容 |
|---|---|---|---|
| `management` | KanColle Browser | 1400x900 (800x600) | 管理 UI 全体（タブ） |
| `kantai` | KanColle Browser - 艦隊 | 600x900 (400x600) | 艦隊・基地航空隊 |
| `quests` | KanColle Browser - 任務 | 800x800 (400x400) | 任務 |
| `improvement` | KanColle Browser - 改修 | 1100x800 (600x400) | 改修 |
| `ships` | KanColle Browser - 艦娘 | 1200x800 (600x400) | 艦娘一覧 |
| `event` | KanColle Browser - イベント | 1100x760 (700x500) | イベント編成 |

一覧の正は `window_toggle::AUXILIARY_WINDOWS`。ゲームウィンドウ上部のコントロールバー（`game_init.js`）が `toggle_view` を呼んで開閉する。位置・大きさ・開閉は `window_layout.rs` が保存して次の起動で戻す。詳しくは [windows.md](./windows.md)。各画面の中身は [frontend.md](./frontend.md)、[kantai-window.md](./kantai-window.md)。

### 3.2 実行時に作るウィンドウ（`game_window::open_game_window`）

| ウィンドウ label | WebView label | ページ | サイズ | 性質 |
|---|---|---|---|---|
| `game` | `game-content` | `about:blank` → `https://play.games.dmm.com/game/kancolle` | 1200 x (720+28)（macOS は +28 のタイトルバー分） | ゲーム本体。プロキシ接続、`game_init.js` を初期化スクリプトとして注入 |
| `game` | `game-overlay` | `overlay.html` | 初期 1x1（必要時に拡大） | 透過。大破進撃警告 |
| `formation-hint` | `formation-hint-content` | `formation-hint.html` | 200x170 | 以下 5 枚とも: 枠なし・透過・非表示で作成・クリック透過・タスクバー非表示。Windows では `game` がオーナー、macOS では常に最前面 |
| `battle-info` | `battle-info-content` | `battle-info.html` | 520x140 | |
| `minimap` | `minimap-content` | `minimap.html` | 260x156 | 位置の調整中だけマウスを受け取る |
| `nozaki-timer` | `nozaki-timer-content` | `nozaki-timer.html` | 1200x720 | フォーカス不可 |
| `fleet-status` | `fleet-status-content` | `nozaki-timer.html` | 1200x720 | フォーカス不可 |
| `game-popup-{連番}` | （同名の WebviewWindow） | ゲームが `window.open` した https URL | 1000x800 | DMM ポイント購入など。`point.dmm.com` の完了 URL で自動的に閉じる |

- ゲーム領域の定数は `game_window::GAME_WIDTH`=1200、`GAME_HEIGHT`=720、`CONTROL_BAR_HEIGHT`=28。ズームは `set_game_zoom` がページズームとウィンドウサイズを同時に変える（`game_window_inner_size`、最小 0.5）。
- `game` ウィンドウを閉じるとアプリ全体が終了する（`register_window_events` の `CloseRequested` → `app.exit(0)`）。
- オーバーレイ群の表示条件・位置計算は [overlay.md](./overlay.md)。

### 3.3 capability（`src-tauri/capabilities/`）

| ファイル | 対象 | 権限 |
|---|---|---|
| `default.json` | windows: `management`, `kantai`, `quests`, `improvement`, `ships`, `event` | `core:default`, `core:event:default`, `opener:default` |
| `game-controls.json` | windows: `game-content`, `game-overlay` | `core:default`, `core:event:default` |

`game-controls.json` は `windows` キーに WebView の label を書いている（ウィンドウの label は `game`）。この指定が実際に効いているかは未確認（アプリを起動していないため）。

## 4. Rust モジュール構成

全モジュールの責務と公開関数は [../CODEMAPS/backend.md](../CODEMAPS/backend.md)。ここでは層だけを示す。

| 層 | モジュール |
|---|---|
| 起動・状態 | `lib.rs`（`run`, `AppState`）、`main.rs`、`migration.rs`、`settings.rs` |
| 通信傍受 | `proxy/`、`ca.rs`、`cookie.rs` |
| API 処理 | `api/`（`mod.rs` ディスパッチャ、`parse.rs`、`dispatch.rs`、`port.rs`、`ship.rs`、`fleet.rs`、`quest.rs`、`battle.rs`、`air_corps.rs`、`screen.rs`、`models/`、`dto/`） |
| ドメイン | `battle_log/`、`quest_progress/`、`sortie_quest/`、`expedition/`、`senka/`、`improvement/`、`map_layout.rs` |
| ウィンドウ・表示 | `game_window/`、`window_toggle.rs`、`overlay.rs`、`api/formation.rs`、`api/battle_info.rs`、`api/minimap.rs`、`nozaki_timer.rs`、`practice_alert.rs` |
| 画面認識（受動） | `mouse_hook.rs`、`ui_event/`、`ship_selector.rs`、`equipment_selector.rs`、`equipment_bonus.rs` |
| 同期 | `drive_sync/` |
| ログ | `diagnostics.rs`、`action_log.rs`、`log_io.rs`、`sensitive.rs` |
| IPC | `commands.rs`、`commands/cache.rs`、`events.rs` |

## 5. 起動シーケンス（`lib.rs::run`）

1. `diagnostics::init()` — グローバルロガーと panic hook を登録。ファイル未接続の間は最大 2000 行をメモリに保持。
2. データディレクトリを Tauri 構築前に自前で解決（`dirs::data_local_dir()` + identifier）。静的ウィンドウの React が setup より先に invoke してくるため、`GameState` を先に登録する必要がある。
3. `diagnostics::attach` → `migration::migrate_data_dir` → `action_log::init` → `GameState::new`（保存済みの戦闘ログ・改修履歴・任務進捗・陣形記憶・戦果を読み込み、任務リセットを判定）。
4. `rustls::crypto::aws_lc_rs` を既定の CryptoProvider に設定。
5. `tauri::Builder`: `tauri_plugin_opener`、`tauri_plugin_dialog`、`manage(GameState)`、`manage(AppState)`、`invoke_handler`（93 コマンド）。
6. `setup`:
   - `api::ApiDispatcher::start` を `manage`（プロキシより先に API の受け口を用意）。
   - `settings::restore_flag` / `restore_json` で `local/` の設定を `AppState` に復元。
   - `local/cache` を作成、`window_toggle::intercept_close_as_hide`、`practice_alert::start`、`event` ウィンドウを hide。
   - 非同期タスク1: `proxy::start_proxy` → ポートを `AppState.runtime.proxy_port` に保存 → `proxy-ready` emit → `ensure_ca_installed`（未導入ならダイアログで確認し `ca::install_ca_cert`。拒否・失敗時はアプリ終了）→ `game_window::open_game_window`。
   - 非同期タスク2: `drive_sync::auth::client_credentials()` があり、保存済みトークンで復元できれば `drive_sync::engine::start_sync_engine` を起動し `GameStateInner.sync_notifier` に送信口を入れる。
7. 終了時（`RunEvent::ExitRequested`）: `mouse_hook::uninstall` → `game-content` の DMM Cookie を `cookie::write_cookie_file` で保存 → `diagnostics::shutdown`（全ログを flush）。

`open_game_window` の内部順序: `create_game_window` → `create_game_webview`（UA 設定・初期化スクリプト・プロキシ設定・ブラウザ識別の上書き・診断の取り付け）→ `add_overlay_webview` → `create_auxiliary_windows` → `register_window_events` → `navigate_to_game`（Cookie 復元 → 500ms 待機 → DMM へ遷移）→ `install_input_tracking`。OS 別の差は [platform.md](./platform.md)、DMM 側の識別回避は [dmm-page-shim.md](./dmm-page-shim.md) と [../KNOWLEDGE/dmm-connection.md](../KNOWLEDGE/dmm-connection.md)。

## 6. 状態

Tauri の managed state は3つ。

| 型 | 定義 | 用途 |
|---|---|---|
| `GameState` | `api/models/mod.rs` | ゲームデータ。`inner: Arc<tokio::sync::RwLock<GameStateInner>>` |
| `AppState` | `lib.rs` | ウィンドウ・オーバーレイ・画面追跡の実行時状態（`std::sync::Mutex` / Atomic） |
| `api::ApiDispatcher` | `api/mod.rs` | 傍受 API の FIFO 送信口 |

### 6.1 GameStateInner

| フィールド | 内容 | 更新元 |
|---|---|---|
| `master: MasterData` | `ships` / `stypes` / `missions` / `slotitems` / `equip_types` | `api_start2/getData` |
| `profile: UserProfile` | `ships`（艦 ID → `ShipInfo`）、`slotitems`（装備 ID → `PlayerSlotItem`）、`fleets: Vec<Vec<i32>>`、`combined_flag` | `api_port/port` と差分 API |
| `equipment_inventory` | 装備選択画面の並びを再現するための在庫（`equipment_selector::Inventory`） | `equipment_selector::observe_api` |
| `sortie: SortieState` | `battle_logger`、`last_port_summary`、`pending_escape_ship_ids`、`escaped_ship_ids` | 出撃系 API、母港 |
| `history: UserHistory` | `active_quests`、`active_quest_details`、`sortie_quest_defs`、`improved_equipment`、`quest_progress` | 任務系 API、改修、戦闘結果 |
| `senka: SenkaTracker` | 戦果 | 母港・戦闘結果・演習・任務報酬・ランキング |
| `mapinfo_gauges` / `event_map_statuses` | 海域ゲージ番号、イベント海域ゲージ状態 | `api_get_member/mapinfo` ほか |
| `formation_memory` | 陣形・煙幕の記憶 | 昼戦 API |
| `air_bases: Vec<AirBase>` | 基地航空隊 | mapinfo / `api_req_air_corps/*` / 戦闘 |
| `sync_notifier` | Drive 同期エンジンへの `mpsc::Sender<SyncCommand>` | ログイン・自動復元 |
| `data_dir` と各 `*_path` | 保存先 | `GameState::new` |

### 6.2 AppState

| グループ | フィールド |
|---|---|
| `runtime: RuntimeState` | `proxy_port` |
| `prefs: OverlayPrefs` | `game_muted`、`formation_hint_enabled`、`taiha_alert_enabled`、`minimap_enabled`、`battle_info_enabled`、`fleet_cond_enabled`、`equipment_bonus_enabled`、`support_timer_enabled`（`game_muted` だけ既定 false、他は true） |
| `overlay: OverlayState` | `last_battle_info`、`taiha_ships`、`taiha_dialog_visible`、`last_exercise_at_ms`、`support_timers`、`fleet_conds`、`ship_selection`、`selector`、`support_timer_visible`、`formation_hint_rect`、`game_zoom`、`minimap_layout`、`minimap_adjusting`、`minimap_in_battle` |
| `navigation: NavigationState` | `current_screen`（初期値 `ui_event::INITIAL_SCREEN` = `Screen::GameStart`）、`current_fleet`、`current_quest_period`、`current_quest_category`、`management_tab` |

`std::sync::Mutex` の取得は `lib.rs::lock_or_recover` を使う（poison しても中身を取り出して続行し、エラーログを残す）。

## 7. データの保存先

ルートは `dirs::data_local_dir()/com.eo.kancolle-browser`（Windows: `%LOCALAPPDATA%\com.eo.kancolle-browser`）。

```
{data_dir}/
├── ca.cert.pem, ca.key.pem        プロキシの CA（proxy::load_or_generate_ca）
├── google_drive_token.json        OAuth トークン（drive_sync/auth.rs）
├── sync_manifest.json             同期メタデータ（drive_sync::save_manifest）
├── sync/                          Drive 同期対象（drive_sync::SYNC_TARGETS）
│   ├── quest_progress.json
│   ├── improved_equipment.json
│   ├── senka_log.json
│   ├── formation_memory.json
│   ├── battle_logs/{id}.json
│   └── raw_api/*.json             既定 OFF
└── local/                         端末ローカル
    ├── game_muted, formation_hint_enabled, taiha_alert_enabled, minimap_enabled,
    │   battle_info_enabled, fleet_cond_enabled, equipment_bonus_enabled,
    │   support_timer_enabled      "1"/"0"（settings::persist_flag）
    ├── raw_api_enabled            "true"/"false"（BattleLogger::set_raw_enabled）
    ├── minimap_layout.json, window_layout.json, screenshot_settings.json,
    │   last_exercise_at_ms.json, support_timers.json
    ├── dmm_cookies.json
    ├── equipment-bonus-templates.json, selector-templates.json   画面認識用パック
    ├── cache/kcs2/...             ゲームリソース
    ├── logs/session_*.log
    ├── action_logs/actions_YYYYMMDD.jsonl, action_logs/screenshots/
    └── game-webview/              WebView2 プロファイル（Windows）
```

- 設定ファイル名の正は `settings.rs` の定数。`support_timers.json` が無いときは旧名 `nozaki_supply_timer.json`（`LEGACY_NOZAKI_SUPPLY_TIMER`）を読む。
- `migration::migrate_data_dir` は起動のたびに旧フラット配置（`quest_progress.json`、`improved_equipment.json`、`battle_logs/`、`raw_api/`、`dmm_cookies.json`、`game_muted`、`game-webview/`）を `sync/`・`local/` へ移す。移動先に既にあれば何もしない。
- CA は旧保存先 `data_local_dir()/kancolle-browser` にだけある場合、新しい場所へコピーして使い続ける（`proxy::load_or_generate_ca`）。
- フロントエンドの `localStorage` キーは `src/constants.ts::STORAGE_KEYS`。

## 8. ビルドとリリース

コマンドは [../CODEMAPS/dependencies.md](../CODEMAPS/dependencies.md)。リリースは `.github/workflows/release.yml`（`v*` タグ push、macOS universal と Windows、`tauri-apps/tauri-action@v0` で Draft リリース作成）。

Google Drive 同期の OAuth クライアントはビルド時の環境変数 `KANCOLLE_GOOGLE_CLIENT_ID` / `KANCOLLE_GOOGLE_CLIENT_SECRET` を `option_env!` で埋め込む（`drive_sync/auth.rs`）。`release.yml` のビルドステップが渡している環境変数は `GITHUB_TOKEN` だけなので、この2つを別途与えないビルドでは `client_credentials()` が `None` になり、`drive_login` は「Google Drive sync is not available in this build.」を返す。

## 9. セキュリティ上の前提

- MITM するのは `*.kancolle-server.com`、`kancolle-server.com`、IP アドレス直指定のホストだけ（`KanColleHandler::should_intercept`）。それ以外はトンネルで素通し。Windows ではさらに DMM 系ドメインをプロキシ自体から外す（`game_window/windows.rs::configure_webview` の `--proxy-bypass-list`）。
- CA は利用者の確認後に OS の信頼ストアへ入れる（Windows: UAC 昇格した `certutil -addstore Root`、macOS: `security import` + `security add-trusted-cert`）。導入済み判定は証明書の SHA-1 拇印で行う（`ca::is_ca_installed`）。
- CSP は `null`（`tauri.conf.json`）。
- フロントエンドへ送る `kancolle-api` イベントはエンドポイント名だけで、レスポンス本文は載せない（`proxy::ApiEvent`）。
- ログの秘匿は [diagnostics.md](./diagnostics.md)。
- `additional_browser_args` を使うときは必ず `--proxy-server` を含める（wry はこの引数があると `proxy_url` を無視する。プロジェクトの禁止事項）。現行の使用箇所は `game_window/windows.rs::configure_webview` のみ。
