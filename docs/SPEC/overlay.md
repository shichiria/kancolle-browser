# オーバーレイ（ゲーム画面への重ね表示）

最終照合: 2026-12-28 / v0.6.0

ゲーム画面に重ねる表示は 9 種類あり、実装の置き場所は 3 通りある。

- クリック透過の別ウィンドウ 5 枚（ミニマップ・陣形ヒント・戦闘情報・タイマー・認識バッジ）。Windows では `game` がオーナー。
- `game` ウィンドウ内の子 WebView `game-overlay`（大破進撃警告）。確認するまでクリックを受け取る。
- DMM トップフレームの DOM 要素（基地航空隊の補給警告）。

遠征・演習の知らせはゲームには重ねずコントロールバーに出す。大破の予告はバーと戦闘情報の窓の両方に出す（[windows.md](windows.md) 6 節）。置き場所を決めた根拠は [usability.md](usability.md)。

ウィンドウの生成と属性は [windows.md](windows.md) 1 節。認識ロジック（艦娘選択・装備ボーナス）は [ship-selector-cond.md](ship-selector-cond.md)・[equipment-bonus-stars.md](equipment-bonus-stars.md)。

---

## 1. 一覧

### 1.1 置き場所と表示条件

| # | 表示 | ウィンドウ / WebView | HTML | 表示条件 | 非表示条件 |
|---|---|---|---|---|---|
| 1 | ミニマップ | `minimap` / `minimap-content` | `minimap.html` | 出撃中の `api_req_map/start`・`/next`・戦闘結果（`battleresult`）の処理後（`api::minimap::update_minimap_overlay`）。設定 ON のとき。出撃中に ON へ切り替えたときも即表示。位置の調整中は出撃していなくても枠を表示 | `api_port/port`（出撃中だった場合）、設定 OFF、調整の終了（出撃中でないとき） |
| 2 | 大破進撃警告 | `game` / `game-overlay` | `overlay.html` | `api_req_map/next` 受信時に、ダメコンなしの大破艦が出撃艦隊にいる（判定は [../KNOWLEDGE/overlay.md](../KNOWLEDGE/overlay.md)）。設定 ON のとき | 「確認」ボタン（`dismiss_overlay`）のみ |
| 3 | 陣形ヒント | `formation-hint` / `formation-hint-content` | `formation-hint.html` | `api_req_map/start`・`/next` で到達したセルに記憶済みの陣形がある。設定 ON のとき。`/next` で大破警告を出した回は出さない | 昼戦系 API の受信、次のマスへの `/next`、`api_port/port`（出撃中だった場合）、設定 OFF（いずれも `hide_formation_hint`） |
| 4 | 戦闘情報 | `battle-info` / `battle-info-content` | `battle-info.html` | 昼戦系 API（`api/battle.rs` の `// Day battles` の arm）と夜戦開始 API（`sp_midnight`・`ec_night_to_day`）で `api_formation` が 3 要素以上。設定 ON のとき。大破の予告（4 節）は、この設定が OFF でも大破警告が ON なら同じ窓に出す | `api_req_map/next`（次のマスへ進んだとき）、`api_port/port`（出撃中だった場合）、設定 OFF |
| 7 | 基地航空隊の補給警告 | `game` / `game-content`（DMM トップフレームの `#kc-airbase-supply-warning`） | `game_init.js` | 画面が `SortieSelectEvent` で、`area_id >= 20` の基地に「装備あり（`slotid > 0`）かつ `state == 2` または `count < max_count`」の中隊がある。500ms 周期で `get_current_screen` と `get_air_bases` を呼ぶ | 上の条件が外れる、コマンドが失敗 |
| 8 | 泊地修理・給糧タイマー | `nozaki-timer` / `nozaki-timer-content` | `nozaki-timer.html` | 編成画面 (`Screen::FleetComposition`) で、表示中の艦隊にタイマー対象がある。設定 ON のとき | 画面・艦隊が外れる、設定 OFF、改装系の画面 |
| 9 | COND（編成カード） | `fleet-status` / `fleet-status-content` | `nozaki-timer.html` | 編成画面で艦隊 1〜4 が特定できる。設定 ON のとき | 画面が外れる、設定 OFF、入力（クリック・ホイール）直後、認識に基づく表示は 800ms 更新が無いと消える |
| 10 | COND（艦娘選択一覧） | 同上 | 同上 | 艦娘選択画面 (`Screen::ShipSelection`) で一覧の認識が確定している。設定 ON（#9 と同じ設定）のとき | 同上 |
| 11 | 装備ボーナス ★ | 同上 | 同上 | 改装系の画面（`equipment_bonus::may_observe`: `Remodel` / `RemodelEquipmentSelect` / `RemodelEquipmentFilter` / `RemodelEquipmentConfirm`）で ★ の認識結果がある。設定 ON のとき | 同上 |

補足:

- 番号 5・6 は欠番（遠征通知・演習通知。v0.6.0 でコントロールバーへ移した）。
- 演習の締切をバーに出すのは JST 02:45〜02:59 と 14:45〜14:59 で、その回（更新時刻の 12 時間前から現在まで）に演習結果を受信していないとき（`practice_alert::minutes_remaining`）。
- #7 の `SortieSelectEvent` を設定するのは `mouse_hook.rs`（Windows のみ）。macOS では表示されない。
- #8〜#11 は `nozaki_timer::refresh_overlay` が一括で決める。改装系の画面では ★ だけを出し、★ が無ければ 2 枚とも隠す。
- #10・#11 の認識は Windows のみ（`platform::install_input_tracking`）。
- 演習の戦闘 API（`api_req_practice/battle`・`midnight_battle`）は記録のみで、戦闘情報は出ない（`api/parse.rs`）。

### 1.2 位置とサイズ

記号: `z` = ゲームのズーム（`AppState.overlay.game_zoom`）、`s` = DPI 倍率、`W`・`H` = `game` の内側サイズ（論理 px）、`T` = `MACOS_TITLEBAR_HEIGHT`（macOS 28 / Windows 0）。「キャンバス座標」は 1200x720 のゲーム画面上の座標。

| # | 表示 | 位置 | サイズ | ズームへの追従 |
|---|---|---|---|---|
| 1 | ミニマップ | キャンバス座標。初期値 `(815, 558)`。初期値のままなら、戦闘の開始から戦闘結果の受信までは `(610, 558)` へ寄せる（`MinimapLayout::on_screen`。敵艦隊の HP を避ける）。利用者が動かした位置は変えない。全体がゲーム画面に収まる範囲に制限（`MinimapLayout::clamped`） | 初期 260x156。幅 160〜600、高さは幅の 0.6 倍（`x`・`y`・`width` ともキャンバス座標） | 追従する |
| 2 | 大破進撃警告 | `game-overlay` を `(0, 0)` に置く | `game` の内側サイズ全体（コントロールバーの上も覆う）。ダイアログは中央、最大幅 400px | 表示中に `game` の大きさが変わると全面に合わせ直す（`fit_taiha_dialog`） |
| 3 | 陣形ヒント | キャンバス座標。2 節の矩形。macOS はさらに `(+6s, +2s)` | 2 節の矩形 | 追従する。表示中に倍率を変えても合わせ直す |
| 4 | 戦闘情報 | キャンバス座標 `(450, 6)` | ウィンドウ 520x140（論理 px）。パネルは内容に応じた幅で左上に寄る | 位置のみ追従。サイズは固定 |
| 7 | 補給警告 | ページ内 `position: fixed; left: 278px; top: 28px + 480px`。キャンバス座標 `(278, 480)` | 内容に応じる（17px の文字、余白 7px 13px）。実寸は未計測 | ページと一緒に拡縮する |
| 8 | タイマー | ウィンドウは #9 と同じ。その中の `.timer-list` がキャンバス座標 `(400, 103)` | 220x44。カード 1 枚 108x44、最大 2 枚（給糧 `supply`・修理 `repair`） | 追従する（WebView のズームを `z` にする） |
| 9 | COND（編成） | ウィンドウ: 物理 px `inner_position + (0, round(28 * z * s))`、macOS は `(+6s, +30s)`。バッジ: キャンバス座標 `(604 + 513c, 218 + 168r)`（列 c = 0,1、段 r = 0〜2） | ウィンドウ `1200zs x 720zs`。バッジ 58x24 | 追従する |
| 10 | COND（選択一覧） | キャンバス座標 `(538, 234 + 43r)`（行 r = 0〜9） | 20x18 | 追従する |
| 11 | ★ | キャンバス座標 `(523, 206 + 45r)`（行 r = 0〜9） | 22x22 | 追従する |

キャンバス座標から物理 px への変換は `overlay::GameCanvas`（`position`・`size`）: `x = inner_position.x + x * z * s`、`y = inner_position.y + ((28 + y) * z + T) * s`。#1 は `minimap_window::reposition`、#3 は `overlay::reposition_formation_hint`、#4 は `overlay::reposition_battle_info`、#8〜#11 は `nozaki_timer::position_overlay`。`game` の移動・サイズ変更時の再配置は [windows.md](windows.md) 4.3 節。

100%・Windows・DPI 100% のとき、キャンバス座標での占有範囲は次のとおり（式からの計算値）。

| 表示 | x | y |
|---|---|---|
| ミニマップ（初期位置・初期サイズ） | 815〜1075 | 558〜714 |
| 同（戦闘中） | 610〜870 | 558〜714 |
| 戦闘情報（ウィンドウ枠） | 450〜970 | 6〜146 |
| 戦闘情報（実際のパネル。交戦と本戦制空の 2 項目） | 450〜613 | 6〜52 |
| タイマー | 400〜620 | 103〜147 |
| 補給警告（左上） | 278〜 | 480〜 |

### 1.3 操作・切り替え・保存

| # | 表示 | クリック | 利用者が動かせるか | ON/OFF のコマンド | ON/OFF の場所 | 保存先（`local/` 配下） |
|---|---|---|---|---|---|---|
| 1 | ミニマップ | 通す。位置の調整中だけ受け取る | バーの「重ね表示」→「ミニマップを動かす」を押すと、ドラッグで移動（`move_minimap`）、右下の角で大きさを変更（`resize_minimap`）。「元の位置へ」で戻す（`reset_minimap_layout`） | `set_minimap_enabled` / `get_minimap_enabled` | バーの「ミニマップ」、重ね表示タブ | `minimap_enabled`、`minimap_layout.json`（旧 `minimap_position.json`・`minimap_size.json` は 1 度だけ読んで引き継ぐ） |
| 2 | 大破進撃警告 | 受け取る（確認を押すまでウィンドウ全面を塞ぐ） | 不可 | `set_taiha_alert_enabled` / `get_taiha_alert_enabled` | バーの「重ね表示」、重ね表示タブ | `taiha_alert_enabled` |
| 3 | 陣形ヒント | 通す | 不可 | `set_formation_hint_enabled` / `get_formation_hint_enabled` | 同上（表記は「陣形候補」） | `formation_hint_enabled` |
| 4 | 戦闘情報 | 通す | 不可 | `set_battle_info_enabled` / `get_battle_info_enabled` | 同上 | `battle_info_enabled` |
| 7 | 補給警告 | 通す（`pointer-events: none`） | 不可 | なし | なし | なし |
| 8 | タイマー | 通す | 不可 | `set_support_timer_enabled` / `get_support_timer_enabled` | 同上（表記は「修理タイマー」） | `support_timer_enabled`、`support_timers.json`（旧 `nozaki_supply_timer.json` から移行） |
| 9・10 | COND | 通す | 不可 | `set_fleet_cond_enabled` / `get_fleet_cond_enabled`（編成と選択一覧で共通） | 同上（表記は「Cond」） | `fleet_cond_enabled` |
| 11 | ★ | 通す | 不可 | `set_equipment_bonus_enabled` / `get_equipment_bonus_enabled` | 同上 | `equipment_bonus_enabled` |

- 設定はすべて初期値 ON。フラグのファイルは中身が `1` / `0`（`settings::persist_flag`）。起動時に `lib.rs` の setup が `AppState.prefs` へ読み込む。
- 重ね表示タブ（`src/components/overlay-settings/OverlaySettingsTab.tsx`）の並び: 装備★ / ミニマップ / 陣形候補 / 戦闘情報 / Cond / 修理タイマー / 大破警告。バーと同じ名前を使う。
- バーとタブのどちらで変えても、`control_bar::notify_overlay_settings` がイベント `overlay-settings-changed` を出し、もう一方に反映する。
- 最後の演習時刻は `last_exercise_at_ms.json` に保存する。

### 1.4 コマンド

| コマンド | 内容 |
|---|---|
| `dismiss_overlay` | 大破進撃警告を閉じ、`game-overlay` を 1x1 に戻す |
| `set_minimap_enabled { enabled }` / `get_minimap_enabled` | ON 時は出撃中なら `send_minimap_data`。OFF 時は `minimap_window::clear` |
| `set_minimap_adjusting { adjusting }` | 真の間だけクリックを受け取り、出撃していなくても枠を見せる。偽で透過に戻す |
| `move_minimap { dx, dy }` | 画面上の移動量（論理 px）を足し、範囲内に収める |
| `resize_minimap { w }` | 画面上の幅（論理 px）から大きさを決める |
| `save_minimap_layout` | ドラッグを離したときに位置と大きさを保存する |
| `reset_minimap_layout` | 初期位置・初期サイズに戻して保存 |
| `set_*_enabled` / `get_*_enabled` | 1.3 の各設定。戦闘情報は ON に戻したとき `AppState.overlay.last_battle_info` を再表示する。★ は `equipment_bonus::invalidate` も呼ぶ |

`AppState.overlay`（`lib.rs` の `OverlayState`）が実行時の状態を持つ: `game_zoom`、`minimap_layout`、`minimap_adjusting`、`minimap_in_battle`、`formation_hint_rect`、`last_battle_info`、`taiha_dialog_visible`、`taiha_ships`、`last_exercise_at_ms`、`support_timer_visible`、`support_timers`、`fleet_conds`、`ship_selection`、`selector`。

---

## 2. 陣形ヒントの枠（`api/formation.rs`）

`get_formation_button_rect(formation, ship_count, alert_formation_available)` が、陣形ボタンのラベルの矩形（左上と大きさ）をキャンバス座標で返す。値は元クライアントの配置（単艦隊は `FormationBoxContainer` の箱の位置 + ラベルの (15, 161)、連合艦隊は `FormationBoxContainerCombined` の箱の位置 + (17, 143)）から取り、2026-12-13〜14 の実画面で金色の枠の内側の端と照合した（単体テスト `highlight_surrounds_the_buttons_on_recorded_screens`）。

通常艦隊（154x48）。上段 y = 253、下段 y = 491:

| 陣形 | x（警戒陣が無い時期） | x（警戒陣が選べる時期） |
|---|---|---|
| 単縦陣 (1) | 596 | 5 隻以上 596、4 隻以下 695 |
| 複縦陣 (2) | 791 | 5 隻以上 791、4 隻以下 891 |
| 輪形陣 (3) | 989（5 隻以上のみ） | 989（5 隻以上のみ） |
| 梯形陣 (4) | 698 | 596 |
| 単横陣 (5) | 894 | 791 |
| 警戒陣 (6) | — | 989 |

4 隻でも、警戒陣が無い時期は 6 隻と同じ位置に出る（2026-12-13 の 1-1〜1-3 の実画面）。

連合艦隊（214x45）: 第一 (11) = (641, 239)、第二 (12) = (888, 239)、第三 (13) = (641, 445)、第四 (14) = (888, 445)。連合艦隊と警戒陣の配置は元クライアントの値で、実画面の記録は無い。

- 「警戒陣が選べる」は `alert_formation_available`: `mapinfo_gauges` に ID 100 以上のマップ（イベント海域）があること。
- 煙幕を記憶しているセルでは、煙幕ボタンの矩形（`get_smoke_button_rect`）との外接矩形にウィンドウを広げ、`window.setFormationHint(陣形の相対矩形, 煙幕の相対矩形)` で枠を 2 つ描く。煙幕ボタンは 52x52 で、連合艦隊が `(565, 446)`、通常艦隊が警戒陣の選べる時期 `(522, 497)`・それ以外 `(623, 497)`（元クライアントの `SmokeButton`）。
- 枠はシアン（`#00e5ff`）2px の線。
- 表示中の矩形は `AppState.overlay.formation_hint_rect` にキャンバス座標で持ち、`overlay::reposition_formation_hint` が `game` の移動・倍率の変更に合わせて置き直す。
- 枠は記憶のあるマスに着いた時点で出る。羅針盤の間も見えるのは、陣形選択の画面が開いたことを知らせる API が無いため。

陣形の記憶（キー・保存先）は [../KNOWLEDGE/overlay.md](../KNOWLEDGE/overlay.md)。

## 3. 重ね表示タブ

管理ウィンドウのタブ（`src/App.tsx`、`activeTab === "overlay"`）。7 項目のスイッチが並び、各行に説明文と「表示 / 非表示 / 保存中」の状態が出る。読み込み時と `overlay-settings-changed` の受信時に 7 つの `get_*` コマンドを呼び、変更時に `set_*` を呼ぶ。失敗時は元の値に戻してエラー文を表示する。保存中は全スイッチが無効になる。

補給警告はこのタブにもバーにも無く、切り替える手段が無い。

## 4. ミニマップと大破進撃警告

ミニマップ（`minimap.html`、`minimap_window.rs`）:

- Rust からは `window.updateMinimap(mapDisplay, nodes)`・`window.hideMinimap()`・`window.setMinimapAdjusting(on)` を `eval` で呼ぶ。`nodes` の要素は `cell_no`・`event_kind`・`event_id`・`has_battle`。
- パネル全体が 5:3 の地図。左上に「7-1 **D**」の形で海域と現在セルを重ねる（ボスは「ボス」付き）。
- セルの円は `event_kind` で色分けする（`CELL_COLORS`: 0 出発=緑、2 資源=黄、3 渦潮=紫、4 戦闘=赤、5 ボス=濃赤、6 何もなし=灰、7 航空戦=水色、8 空襲=橙、9 揚陸=茶、10 泊地=青緑。名称はコード内コメントの訳）。円の半径は画面上で 7px 以上になるようにする（`NODE_RADIUS_PX`）。現在セルは黄色い輪が脈動する。
- セル名は `public/edges.json` の `World {map}` から引く。無ければセル番号。
- 位置の調整中は黄色の破線の枠と「ドラッグで移動・右下で大きさ」を出す。

大破の予告（`battle_info::refresh_taiha_notice`、`battle-info.html` の `#taiha`）:

- 戦闘結果を受け取った時点（進撃・撤退を選ぶ前）に「⚠ 大破 艦名」を戦闘情報の横に 20px の赤い札で出し、バーの知らせにも出す。判定は [../KNOWLEDGE/overlay.md](../KNOWLEDGE/overlay.md)。
- 次のマスへ進むと戦闘情報と一緒に隠れる。バーの知らせは残る。母港で両方消える。

大破進撃警告（`overlay.html`）:

- Rust から `window.showTaihaWarning(ships)` を `eval` で呼ぶ。半透明の黒地に赤の点滅（0.5 秒を 3 回）、「大破進撃警告」、艦名、「確認」ボタン。

## 5. マップ描画（ミニマップ・出撃詳細で共通）

ファイル: `src-tauri/src/map_layout.rs`（配置の組み立て）、`commands/cache.rs` の `get_map_layout`、`public/minimap.html`、`src/utils/mapLayout.ts`、`src/components/battle/MapRouteView.tsx`

### 取得

`get_map_layout { mapDisplay }` が `local/cache/kcs2/resources/map/{海域3桁}/{マップ2桁}_info.json`・`_image.json`・`_image.png` を読み、配置とスプライト表全体（data URI）を 1 回で返す。戻り値の型は `map_layout::MapLayout`（TS 側 `mapLayout.ts` の `MapLayout`）。

- `ready = false`: 3 ファイルがそろっていない。`_info.json` だけ読めた場合は `spots` を返す（`spots_only`）。
- PNG は末尾の IEND チャンクまで書かれている場合だけ使う（`png_is_complete`）。プロキシはキャッシュをその場で書き込むため、書き込み途中のファイルを読むことがある。
- `missing`: 定義が参照するがスプライト表に無い（または回転して格納された）フレーム名。警告ログに出す。
- JSON は brotli 圧縮のまま保存された古いキャッシュも読む（`decode_cached_text`）。
- `mapDisplay` は `"1-5"` の形式のみ受け付ける（`resource_key`: 海域 1〜999、マップ 1〜99）。

### 再取得（必須）

ゲームがマップのファイルを要求するのは `api_req_map/start` の後で、最初のミニマップ更新より遅い（2026-12-13 の 1-5 では約 2 秒後）。初めて出撃するマップでは最初の取得が必ず `ready = false` になる。

- ミニマップ: `ready` になるまで 500ms 間隔で最大 120 回（`LOAD_ATTEMPTS`・`LOAD_INTERVAL_MS`）。その間は「マップデータ取得中…」を出す。セル座標だけ先に届けば点線でつないで表示する。マップ変更・非表示で打ち切る。尽きたら「マップデータ未取得」。
- 出撃詳細（`MapRouteView`）: 1 秒間隔で最大 30 回（`loadMapLayout`）。

### スプライトの決め方（元クライアント `MapView.addSpot` に合わせる）

| 対象 | フレーム名 | 位置 | 回転 |
|---|---|---|---|
| 背景 (`bg`) | `map{海域3桁}{マップ2桁}_{名前}` | 1200x720 に引き伸ばす | なし |
| 線 (`spot.line`) | `line.img` が空でなければ `…_{img}`、なければ `…_route_{spot.no}` | `spot + line.(x, y)` が左上 | `line.r` 度、左上を軸 |
| ルート (`spot.route`) | `…_{route.img}` | `spot + route.(x, y)` が左上 | `route.r` 度、中心を軸 |

線の番号は地点番号 `spot.no` で決まる。線を持つ地点の中での順番ではない（地点番号が連続しないマップで別の線を描く誤りを避ける）。

### 描画

スプライト表を `<image>` として 1 つだけ置き、入れ子の `<svg viewBox>` で必要な矩形を切り出す。ミニマップは地図部分をマップごとに 1 回だけ組み立て、進撃時は通過状態とセルだけを更新する。未通過の線は `grayscale(100%)` と不透明度 40% で弱め、到達したら元の色に戻す（シアンを足すのではなく未通過を引く。元画像が既にシアンのため）。

### 未確認・未対応

- `spot.route` と回転 `r` の描画は、該当データを持つマップで表示を確認していない（確認済みは 1-5 のみで、どちらも持たない）。
- macOS (WKWebView) での表示は未確認。SVG 内の要素に CSS の `filter: grayscale` が効かない場合、未通過の線は不透明度 40% のカラー表示になる。
- 定義の地点 1 件が読めない形式でも、その地点だけを飛ばして残りを描く。定義全体が読めない場合は警告ログを出して未取得として扱う。
- 敵艦隊アイコン（`enemies`）は描かない。
- イベント海域でゲージ段階ごとに追加される定義・スプライト表は読まない。該当ファイルの命名は現行クライアントで未確認。

## 6. 認識結果バッジの配置（`public/nozaki-timer.html`、2026-12-15 実測）

座標はキャンバス座標。オフライン版（[client-ui.md](client-ui.md)）で元クライアントの表示ツリーの `getBounds()` と描画結果の画素を読み、実際のオーバーレイ HTML を同じ座標系に重ねて確認した。

| 対象 | 元クライアントの実測 | バッジ |
|---|---|---|
| 編成カードの COND (58x24) | バナー画像 x 424〜664・y 216〜276。右列は +513、下段は +168 ずつ | バナー右上の 2px 内側。左上 `(604 + 513c, 218 + 168r)` |
| 艦娘選択一覧の COND (20x18) | 行の当たり判定 x 585〜1123・y 221+43r〜264+43r。一覧パネルは x 528〜535 が影、536〜537 が金色の縁、538 から紙面。所属艦隊マークの画素は x 559〜582、行中心 y 243+43r | 紙面の左余白 `(538, 234 + 43r)`。右端 557 でマークの 1px 手前、中心 y 243+43r |
| 装備選択一覧の ★ (22x22) | アイコン枠 x 543〜597・y 189+45r〜243+45r（中心 y 216+45r）、行の当たり判定 y 195+45r〜240+45r（中心 217.5+45r）。紙面は x 503 から。アイコン画像は 45px を 1.2 倍で描き、絵柄の左端は最も広い種類で枠の左から 3.6px (x 546.6) | `(523, 206 + 45r)`。右端 545 で全種類のアイコンに掛からず、中心 y 217+45r |

- 表のバッジ座標は `nozaki-timer.html` の `condPositions`・`candidateCondPositions`・`showEquipmentBonusStars` の値と一致する（2026-12-20 照合）。
- 3 桁の値（COND 100）は 20px 幅に収めるため 10px の字で描く（`three-digit`）。
- COND の色: 50 以上 `sparkle`（金）、30 未満 `red`、40 未満 `tired`（黄）、それ以外は標準。
- ★ は `tier` が `large` なら 23px の太字、それ以外は 14px。`title` に「大★：同種の所持装備の最高補正スコアの80%以上」/「小★：プラスの装備ボーナスあり」と補正合計・参照元を入れる。
- `node scripts/offline/verify-cond-overlay.mjs` が上の表の条件（紙面内、マーク・アイコンに重ならない、行中心、800ms での消去、不正な行番号の無視）を、本番の HTML のスクリプトを最小の DOM で実行して検査する。今回の照合では実行していない（スクリプトの検査式と HTML の値を読んで一致を確認した）。

### 表示の寿命（`nozaki-timer.html`）

- `window.showFleetStatus(timers, conditions, candidateConditions, verifiedFleet)`: タイマー（最大 2）、編成 COND（最大 6）、選択一覧 COND（最大 10）。
- 選択一覧 COND と ★ は 800ms 後に自動で消える。編成 COND は `verifiedFleet` が真のときだけ 800ms で消える。表示を続けるには Rust 側が再送する。
- `window.clearVisualConditions()` は選択一覧 COND・認識に基づく編成 COND・★ を消す。入力のたびに `ship_selector::invalidate` が呼ぶ。Windows では入力フック内で `fleet-status` の HWND を直接 `SW_HIDE` し（`ship_selector::signal_input`）、再表示時に `SW_SHOWNOACTIVATE` で戻す（`nozaki_timer::show_overlay`）。
- タイマーは 250ms 周期で残り時間を描き直す。0 になると「母港更新待ち」。タイマーは別ウィンドウ（`nozaki-timer`）なので入力では消えない。

未確認: 実アプリのゲーム画面上での見た目（本番ゲームの操作は利用者が行う）。確認用ページ `/__offline/selector-preview`・`/__offline/equipment-bonus-preview` は同じ HTML を使う。

## 7. 基地航空隊の補給警告（`game_init.js`）

- `#kc-airbase-supply-warning` を DMM トップフレームの `body` に追加する。`z-index: 99998`（コントロールバーの 1 つ下、ゲーム iframe より上）。
- 表示は「⛽ 補給 / イベント基地航空隊」。0.85 秒周期で点滅する。
- ゲーム iframe の中は読まない。判定に使うのはアプリ側のコマンド 2 つの戻り値だけ。
- 単体テスト `event_map_shows_unsupplied_airbase_warning`（`game_window/mod.rs`）が条件式の存在を検査する。

## 8. 既知の制約

- 戦闘情報はサイズがズームに追従しない（位置だけ追従する）。
- 羅針盤の画面では、妖精の吹き出しにミニマップが掛かる。吹き出しは画面の下端 (710〜1145, 548〜632) にあり、ボタン・「次」・経験値を避けると重ならない場所が残らない。
- macOS の位置補正は表示ごとに異なる（陣形ヒント・タイマー・バッジは `(+6s, +30s)`、ミニマップと戦闘情報は `T` を加算）。macOS での位置は確認していない。
- macOS では重ね表示が常に最前面のままで、`game` の最小化に追従しない。
