# 艦隊ウィンドウと画面状態の追跡

最終照合: 2026-12-20 / 2cfd838（窓の開閉の記述は 2026-12-28 / v0.6.0）

ゲームでいま開いている画面・選択中の艦隊・任務フィルタを、**利用者のクリックの観測**と**傍受した API の URL** から推定して `AppState.navigation` に保持する。艦隊ウィンドウ（`kantai`）はこの状態に連動して表示艦隊を切り替え、Debug タブは状態と根拠（クリック・API）をそのまま表示する。画像認識によるバッジ表示（[ship-selector-cond.md](ship-selector-cond.md)、[equipment-bonus-stars.md](equipment-bonus-stars.md)）も、この画面状態を「観測してよい画面か」の粗い判定に使う。

## 観測だけを行う（操作は送らない）

- `mouse_hook.rs` は `SetWindowsHookExW(WH_MOUSE_LL)` で左クリックとホイールを**受け取るだけ**で、コールバック `mouse_hook_proc` は必ず `CallNextHookEx` で入力をそのまま次へ渡す。入力を止めたり書き換えたりしない。
- `src-tauri/src`、`src`、`public` に、マウス・キー入力を合成する API（`SendInput`、`mouse_event`、`PostMessage`、`dispatchEvent`、`.click()` など）の呼び出しは無い（2026-12-20 に検索して確認）。
- `ui_event` の座標表は「利用者が押した場所が何のボタンか」を判定するためのもの。この座標へクリックを送る処理は存在しないし、追加してはならない（艦これの自動化は規約違反。プロジェクトの `CLAUDE.md`）。
- ゲーム iframe への JS 注入やゲーム内部変数の参照も行わない（`mouse_hook.rs` 冒頭コメント、`ship_selector.rs` 冒頭コメント）。

## データの流れ

```
利用者のクリック/ホイール
  └ mouse_hook::mouse_hook_proc (WH_MOUSE_LL, 専用スレッド)
       ├ ship_selector::signal_input()            … 認識バッジを即時に隠す
       └ GameClick{x,y,wheel} → mpsc チャネル
            └ mouse_hook::consume_clicks (tokio タスク)
                 ├ ui_event::detect_event(screen, x, y) → UiEvent
                 ├ screen_transition_from_event(event) → 遷移先 Screen
                 └ navigation.* 更新 + イベント emit + action log

傍受した API 応答
  └ api::ApiDispatcher（FIFO の単一コンシューマ）
       └ api::screen::update_from_api(endpoint) → navigation.* 更新 + イベント emit
```

## 保持する状態（`AppState.navigation`、`lib.rs`）

| フィールド | 型 | 内容 |
|---|---|---|
| `current_screen` | `Mutex<ui_event::Screen>` | 推定中の画面。初期値は `ui_event::INITIAL_SCREEN` = `Screen::GameStart` |
| `current_fleet` | `Mutex<Option<u32>>` | 艦隊タブを持つ画面での選択艦隊。1〜4、改装画面の「他」タブは 5。それ以外の画面では `None` |
| `current_quest_period` | `Mutex<Option<String>>` | 任務画面の左フィルタ（`全` `遂行中` `Daily` `Weekly` `Monthly` `単` `他` `Others`） |
| `current_quest_category` | `Mutex<Option<String>>` | 任務画面の上部カテゴリ（`出撃` `演習` `遠征` `編成` `その他`） |

`Screen` は 56 状態（`ui_event/mod.rs`）。一覧と各画面のクリック領域は [ui-regions.md](../KNOWLEDGE/ui-regions.md)。

## クリックの観測（`mouse_hook.rs`、Windows のみ）

### フック

- `install(game_hwnd)` が専用スレッドを起こし、そのスレッドでフックを設定してメッセージポンプを回す。`uninstall()` はそのスレッドへ `WM_QUIT` を送る。
- 呼び出し元は `game_window/windows.rs::install_input_tracking`（ゲームウィンドウ生成時）。同じ関数で `ship_selector::start` と `equipment_bonus::start` も起動する。解除は `game_window::close_game_window` とアプリ終了時（`lib.rs`）。
- 対象は `WM_LBUTTONDOWN` と `WM_MOUSEWHEEL`。右クリック・ドラッグ・キー入力は見ない。
- ゲームウィンドウのクライアント領域内の位置を `normalize_game_click` で 1200x720 のゲーム座標へ正規化する。ゲーム領域はクライアント領域の**下端に合わせた 5:3 の矩形**（`game_content_rect`）で、その上の残り（コントロールバー）と領域外のクリックは捨てる。ズーム 50〜200%、表示倍率 100%/150% でバーの高さと一致することを単体テストで確認している。
- クリックは `DEBOUNCE_MS` = 500ms 以内の連続を捨てる。ホイールは間引かない。
- フック内で行うのは `ship_selector::signal_input()`（入力リビジョンの加算と、認識バッジ窓の非表示要求）とチャネル送信だけ。撮影・ロック待ち・IPC は行わない。`signal_input` は間引き判定より前に呼ぶので、間引かれたクリックでもバッジは隠れる。

### `consume_clicks` の処理順（1 入力ごと）

1. `ship_selector::invalidate`（認識結果を破棄）。
2. ホイールならここで終わり（ページ送りは画像で読み直すので、クリック式の画面遷移には渡さない）。
3. `ui_event::detect_event(current_screen, x, y)` で `UiEvent` を得る。
4. `equipment_bonus::on_click`（改装の対象スロットの記録）、`nozaki_timer::update_ship_selection`（旧式の艦娘一覧状態の更新）。
5. `screen_transition_from_event` で遷移先を求める。
6. action log に `Click` / `game_canvas` を記録。
7. 遷移先が現在と異なれば `current_screen` を更新し、`screen-changed` を emit。続けて艦隊・任務フィルタを整理（下記）、`nozaki_timer::refresh_after_navigation`。
8. `click-event` を毎回 emit。
9. 艦隊タブのクリック（`FleetSelect` / `SupplyFleetSelect`）なら `current_fleet` を更新し、`fleet-view-changed` を**同じ艦隊でも毎回** emit。
10. 任務フィルタのクリック（`QuestFilter` / `QuestCategoryFilter`）なら該当の値を更新し、`quest-filters-changed` を emit。
11. dev ビルドのみ: ゲーム全画面を撮影・保存し `click-screenshot` を emit（[action-analysis.md](action-analysis.md)）。

### クリックによる画面遷移（`screen_transition_from_event`）

| UiEvent | 遷移先 |
|---|---|
| `StartGame` / `ReturnHomeport` / `ItemReturnHomeport` / `FurnitureChangeReturnHomeport` | `Homeport` |
| `Navigate{target}` / `SideMenuClick{target}` | 編成→`FleetComposition`、補給→`Resupply`、改装→`Remodel`、入渠→`RepairDockSelect`、工廠→`Factory`、出撃→`SortieMenu` |
| `SelectMode{mode}` | 出撃→`SortieSelectChinjufu`、演習→`PracticeOpponentSelect`、遠征→`ExpeditionSelect` |
| `SortieAreaSelect{area}` | 海域ごとの `SortieSelect*`（8 種） |
| `SortieMapDecide` / `SortieFleetBack` / `SortieStart` | `SortieFleetSelect` / `SortieSelectChinjufu` / `SortieInProgress` |
| `OpenAirBaseSupply` / `AirBaseSelect{base}` | `AirBaseSupply1` / `AirBaseSupply1〜3` |
| `ExpeditionAction{決定}` | `ExpeditionFleetSelect`（`開始` `遠征開始` は遷移なし） |
| `FleetPresetOpen` | `FleetPresetDeployment` |
| `FleetPresetAction{展開}` / `FleetPresetNavigate{戻る}` / `FleetChangeConfirm` | `FleetComposition` |
| `FleetChangeStart` / `ShipSelect` | `ShipSelection` / `ShipChangeConfirm` |
| `RemodelEquipmentSlot` / `RemodelEquipmentCategorySelect` | `RemodelEquipmentSelect` |
| `RemodelEquipmentFilterOpen` / `RemodelEquipmentSelect` | `RemodelEquipmentFilter` / `RemodelEquipmentConfirm` |
| `RemodelPresetOpen{展開/記録}` | `RemodelEquipmentDeployment` / `RemodelEquipmentRecord` |
| `RemodelPresetAction`（`選択` 以外）/ `RemodelPresetDone` / `RemodelEquipmentChangeConfirm` / `RemodelModernizationAction{キャンセル}` | `Remodel` |
| `RemodelModernizationAction{開く}` / `RemodelModernizationMaterialSelect` | `RemodelModernization` |
| `RemodelModernizationMaterialOpen` | `RemodelModernizationMaterialSelect` |
| `RepairDockSelect` | `RepairShipSelect` |
| `FactorySelect{mode}` | 開発→`FactoryDevelop`、建造・解体・廃棄→`Unknown` |
| `TopMenuClick{target}` | 任務→`QuestList`、図鑑表示→`Encyclopedia`、アイテム→`ItemListHeld`、模様替え→`FurnitureChange`、戦績表示・友軍艦隊→`Unknown` |
| `ItemMenuSelect` / `ItemInventoryTab` / `ItemExpansionOpen` / `ItemShopCornerSwitch` | `ItemListHeld` `ItemListPurchased` `ItemListExpansion` `ItemShopRegular` `ItemShopSpecial` `FurnitureShopCategory` |
| `FurnitureChangeOpenShop` / `FurnitureListBack` / `FurnitureCategorySelect` | `FurnitureShopCategory` / `FurnitureShopCategory` / `FurnitureShopList` |
| `GetScreenDismiss` | `Unknown` |
| 上記以外（`UnknownClick`、行選択、補給実行など） | 遷移なし |

遷移先が分からないクリックは意図的に `Unknown` へ落とす。Debug タブでは `???` と表示され、次に画面を特定できる API が来るまでそのままになる（`debug_screen_name`）。

## API による補正（`api/screen.rs`）

`ApiDispatcher` は応答を受信順に 1 件ずつ処理し、各応答の最初に `screen::update_from_api` を呼ぶ。`from_api` の対応は次のとおり。ここに無い API は画面を変えない。

| API（`/kcsapi/` 以下） | Screen |
|---|---|
| `api_start2/getData` | `GameStart` |
| `api_port/port` | `Homeport` |
| `api_req_hensei/{change,preset_select,lock,preset_register,preset_delete,combined}` | `FleetComposition` |
| `api_req_kaisou/{powerup,remodeling,slotset,slotset_ex,slot_deprive,slot_exchange_index,preset_slot_select,preset_slot_register,preset_slot_delete}` | `Remodel` |
| `api_req_hokyu/charge` | `Resupply` |
| `api_req_nyukyo/{start,speedchange}` | `RepairDockSelect` |
| `api_req_kousyou/{createship,createship_speedchange,destroyship,destroyitem2,getship}` | `Factory` |
| `api_req_kousyou/createitem` | `FactoryDevelop` |
| `api_get_member/questlist`、`api_req_quest/{start,stop,clearitemget}` | `QuestList` |
| `api_get_member/mapinfo` | `SortieSelectChinjufu` |
| `api_get_member/practice`、`api_req_member/get_practice_enemyinfo` | `PracticeOpponentSelect` |
| `api_req_map/{start,next}`、昼戦・夜戦・連合艦隊戦・`battleresult` の各 API | `SortieInProgress` |
| `api_get_member/mission` | `ExpeditionSelect` |
| `api_req_mission/result` | `ExpeditionResult` |

`api_get_member/deck` や `api_get_member/ndock` のように複数の画面で先読みされる API は、画面がばたつくので対応表に入れていない（テスト `ambiguous_preload_apis_do_not_change_screen`）。

画面が変わったときの後処理はクリック側と同じ（`screen-changed` emit、艦隊・任務フィルタの整理、`nozaki_timer::refresh_after_navigation`）。action log には `Screen` / `api` を記録する。

## 艦隊と任務フィルタの扱い

- 艦隊タブを持つ画面は `api::screen::has_fleet_tabs` の 15 画面（編成系 4、補給、改装系 8、`ExpeditionFleetSelect`、`SortieFleetSelect`）。
- 画面遷移時の艦隊（`fleet_after_screen_change`）:
  - 艦隊タブの無い画面から `FleetComposition` へ入ったとき → 第1艦隊。
  - 遷移先に艦隊タブが無い → `None`。
  - それ以外（艦隊タブのある画面どうし）→ そのまま保持。
- 値が変わったときだけ `fleet-view-changed` を emit する。艦隊タブのクリック時は例外で、毎回 emit する。
- 任務フィルタは `QuestList` 以外へ遷移したときに両方 `None` にし、`quest-filters-changed`（両方 `null`）を emit する。

## イベントとコマンド

イベント名は `events.rs` とフロントの `src/constants.ts::EVENTS` で同期している（テスト `frontend_event_registry_stays_in_sync`）。

| イベント | ペイロード | 発火 |
|---|---|---|
| `screen-changed` | 画面名の文字列（`Unknown` は `"???"`） | `current_screen` が変わったとき |
| `fleet-view-changed` | `number \| null` | 艦隊タブのクリック（毎回）、画面遷移で艦隊が変わったとき |
| `quest-filters-changed` | `{period, category}`（各 `string \| null`） | 任務フィルタのクリック、任務画面を離れたとき |
| `click-event` | `{ts, id, x, y, screen, screenAfter, screenChangeClick, targetScreen, event}` | ゲーム領域内のクリックごと（間引き後） |
| `click-screenshot`（dev ビルドのみ） | `{ts, id, x, y, image, imagePath, sampleKind, width, height}` | クリック後の全画面撮影が終わったとき |

| コマンド | 戻り値 | 定義 |
|---|---|---|
| `get_current_screen` | 画面名の文字列 | `commands.rs` |
| `get_current_fleet` | `Option<u32>` | `commands.rs` |
| `get_quest_filters` | `{period, category}` | `commands.rs` |
| `get_screen_sample_summary` | `{known, unknown, directory}` | `commands.rs` → `mouse_hook::screen_sample_summary` |
| `toggle_view { view: "kantai" }` | — | `window_toggle.rs` |
| `get_air_bases` | `Vec<AirBase>` | `commands.rs` |

## 艦隊ウィンドウ（ラベル `kantai`）

- 定義は `tauri.conf.json`: タイトル「KanColle Browser - 艦隊」、600x900、最小 400x600、初期は非表示。
- 開閉はゲームウィンドウのコントロールバーの「⚓ 艦隊」ボタン（`toggle_view { view: "kantai" }`）。閉じるボタンは破棄せず非表示にする（`window_toggle::intercept_close_as_hide`、対象は `AUXILIARY_WINDOWS`）。
- `App.tsx` はウィンドウラベルが `kantai` のとき `KantaiView` だけを描画する。
- `src/components/kantai/KantaiView.tsx`:
  - タブ: 第1〜第4艦隊（該当艦隊がデータに無ければ無効）と「🛩 基地」（基地航空隊）。選択は `localStorage` の `kc-kantai-fleet-id` に保存（`1`〜`4` または `airbase`）。
  - `fleet-view-changed` を受け、値が 1〜4 のときだけタブを切り替える。`null` と 5（改装の「他」）では現在の選択を保つ。「基地」タブを表示中でも、ゲームで艦隊タブを押すと艦隊タブへ切り替わる。
  - 本体は母港タブと同じ `FleetPanel`（`src/components/homeport/FleetPanel`）。
  - 下部に UI ズームのスライダー（50〜200%、5% 刻み、既定 135%、`↺` でリセット）。`localStorage` の `kc-kantai-ui-zoom` に保存。
  - 母港データ未取得のときは「ゲーム画面で母港画面を開くとAPIデータが読み込まれます。」を表示。
- `AirBaseTab.tsx`: 起動時に `get_air_bases` で取得し、以後 `air-base-updated` を購読。基地ごとの行動・制空・各中隊の機数と疲労・出撃結果を表示する。基地航空隊の状態の作り方は [air-corps.md](air-corps.md)。

## Debug タブ（`src/components/debug/DebugTab.tsx`）

管理ウィンドウのタブ列の右端「🐛 Debug」。ビルド種別による出し分けはなく、リリースビルドでも表示される。

- 上段: 「現在認識中の画面」。`画面名 (日本語名)` に、艦隊タブのある画面では `- 第N艦隊`（5 は「他」）、任務画面では `- 期間 × カテゴリ` を付ける。最終更新時刻と、全画面サンプルの件数（既知/未知）を表示。
- 左: 直近クリック 30 件（時刻、座標、クリック時の画面、画面切替か画面内操作か、検知した `UiEvent`、全画面サムネイル）。クリック時の画面が `???` の行は強調表示。
- 右: 直近 API 30 件（`kancolle-api` イベントの endpoint）。
- 「⏸ 一時停止」はイベントの取り込みを止めるだけで、バックエンドの追跡は止まらない。「🗑 クリア」は 2 つの一覧を消す。
- サムネイルと全画面サンプルは dev ビルドでしか作られないので、リリースビルドでは「ゲーム全画面」列は `…` のままになる。

## 動作範囲と既知の制約

- マウスフックは Windows のみ。macOS では `mouse_hook::uninstall` の空実装だけがあり、画面状態は API による補正だけで動く（艦隊タブ連動は働かない）。
- クリック判定は「現在の推定画面」に依存する。推定がずれると以後のクリックも別画面の領域で判定され、API が来るまで戻らない。
- 500ms の間引きで落ちたクリックは画面遷移に反映されない。
- 次の画面は `Screen` に定義があるが、どの経路からも設定されない: `SortieSelect`（海域未確定）、`AirBaseSupply`（基地未確定）、`FormationSelection`、`NightBattlePrompt`、`AdvanceRetreat`、`BattleResult`、`ExpeditionReturn`、`GetScreen`。
- `SortieFleetBack`（艦隊選択から戻る）と `api_get_member/mapinfo` は常に `SortieSelectChinjufu` にする。直前に選んでいた海域タブは復元しない。
- クリック領域の一部は元クライアントの判定領域と合っていない（改装の艦隊タブ、装備スロット、装備選択の表示切替ボタンなど）。対応表は [ui-regions.md](../KNOWLEDGE/ui-regions.md) の「元クライアントとの食い違い」。
- Debug タブの日本語名表（`SCREEN_JA`）と艦隊表示対象（`FLEET_SCREENS`）は `Screen` / `has_fleet_tabs` より古く、`SortieFleetSelect`、`ShipSelection`、`FleetPresetDeployment`、近代化改修系などは英語名だけ・艦隊なしで表示される。

## 関連資料

- [ui-regions.md](../KNOWLEDGE/ui-regions.md) — 画面一覧とクリック領域
- [action-analysis.md](action-analysis.md) — action log と全画面サンプルの使い方
- [ship-selector-cond.md](ship-selector-cond.md) / [equipment-bonus-stars.md](equipment-bonus-stars.md) — 画面状態を前提にした画像認識
- [overlay.md](overlay.md) — オーバーレイ窓の配置
- [windows.md](windows.md) — ゲーム/管理ウィンドウの役割と開閉
