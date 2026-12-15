<!-- AUTO-GENERATED from source code -->

# オーバーレイ設計書

## 概要

ゲームウィンドウ上に重ねて表示する情報表示レイヤー。マルチWebViewアーキテクチャにより、ゲーム操作を妨げずに情報を提示する。

---

## オーバーレイ機能一覧

| 機能 | ウィンドウ | WebView | HTML | トリガー |
|------|-----------|---------|------|----------|
| ミニマップ | `game` (子WebView) | `game-overlay` | `overlay.html` | 出撃中 (`api_req_map/start`, `/next`) |
| 陣形ヒント | `formation-hint` (別ウィンドウ) | `formation-hint-content` | `formation-hint.html` | セル到達時に過去の陣形を記憶から表示 |
| 大破警告 | `game` (子WebView) | `game-overlay` | `overlay.html` | `/api_req_map/next` で大破進撃検知 |
| 遠征通知 | `expedition-notify` (別ウィンドウ) | `expedition-notify-content` | `expedition-notify.html` | 帰還1分前 (フロントエンドTimer) |
| 戦闘情報 | `battle-info` (別ウィンドウ, 520x140, click-through) | `battle-info-content` | `battle-info.html` | 昼戦/夜戦開始APIで交戦形態・制空状態・基地航空隊制空波を表示 |

### ウィンドウ構成

```
game (メインウィンドウ)
  +-- game-content (WebView: ゲーム本体, proxy経由)
  +-- game-overlay (WebView: 透明オーバーレイ, overlay.html)
        ミニマップ / 大破警告を表示
        通常時は 1x1px に縮小してクリック透過

formation-hint (別ウィンドウ, always-on-top)
  +-- formation-hint-content (WebView: formation-hint.html)
        装飾なし, 透明, マウスイベント無視 (set_ignore_cursor_events)
        シアン色の枠線でゲーム内ボタン位置をハイライト

expedition-notify (別ウィンドウ, always-on-top)
  +-- expedition-notify-content (WebView: expedition-notify.html)
        装飾なし, 透明, マウスイベント無視
        ゲームウィンドウ右上に追従
```

---

## overlay.rs の実装詳細

**ファイル**: `src-tauri/src/overlay.rs`

### AppState フィールド (lib.rs で定義)

| フィールド | 型 | デフォルト | 永続化先 |
|------------|-----|-----------|----------|
| `formation_hint_enabled` | `AtomicBool` | `true` | `local/formation_hint_enabled` |
| `taiha_alert_enabled` | `AtomicBool` | `true` | `local/taiha_alert_enabled` |
| `minimap_enabled` | `AtomicBool` | `true` | `local/minimap_enabled` |
| `expedition_notify_visible` | `AtomicBool` | `false` | - (実行時のみ) |
| `formation_hint_rect` | `Mutex<FormationHintRect>` | default | - (実行時のみ) |
| `minimap_position` | `Mutex<Option<(f64, f64)>>` | `None` | `local/minimap_position.json` |
| `minimap_size` | `Mutex<(f64, f64)>` | `(310, 210)` | `local/minimap_size.json` |
| `game_zoom` | `Mutex<f64>` | `1.0` | - |

### Tauri コマンド

| コマンド | 引数 | 戻り値 | 説明 |
|----------|------|--------|------|
| `set_formation_hint_enabled` | `enabled: bool` | `Result<(), String>` | 陣形ヒントの有効/無効切替。無効時は即座に非表示化 |
| `get_formation_hint_enabled` | - | `bool` | 現在の陣形ヒント有効状態を取得 |
| `set_taiha_alert_enabled` | `enabled: bool` | `Result<(), String>` | 大破警告の有効/無効切替 |
| `get_taiha_alert_enabled` | - | `bool` | 現在の大破警告有効状態を取得 |
| `set_overlay_visible` | `visible: bool` | `Result<(), String>` | オーバーレイ表示/非表示。非表示時は1x1pxに縮小 |
| `dismiss_overlay` | - | `Result<(), String>` | 大破警告を閉じる。ミニマップ有効なら復帰、なければ非表示 |
| `toggle_minimap` | - | `Result<bool, String>` | ミニマップのON/OFF切替。有効化時に出撃中なら即座にデータ送信 |
| `get_minimap_enabled` | - | `bool` | 現在のミニマップ有効状態を取得 |
| `move_minimap` | `dx: f64, dy: f64` | `Result<(), String>` | ミニマップをドラッグ移動。位置をディスクに永続化 |
| `resize_minimap` | `w: f64` | `Result<(), String>` | ミニマップのリサイズ。アスペクト比5:3で高さ自動計算 |
| `show_expedition_notification` | `notifications: Vec<ExpeditionNotifyItem>` | `Result<(), String>` | 遠征通知ウィンドウを表示 |
| `hide_expedition_notification` | - | `Result<(), String>` | 遠征通知ウィンドウを非表示 |
| `set_battle_info_enabled` | `enabled: bool` | `Result<(), String>` | 戦闘情報オーバーレイの有効/無効切替 (AppState.battle_info_enabled、無効時は即非表示・有効時は last_battle_info を再表示) |
| `get_battle_info_enabled` | - | `bool` | 現在の戦闘情報有効状態を取得 |

### ミニマップ定数

```rust
const MINIMAP_DEFAULT_W: f64 = 310.0;
const MINIMAP_DEFAULT_H: f64 = 210.0;
const MINIMAP_MIN_W: f64 = 200.0;
const MINIMAP_MAX_W: f64 = 600.0;
const MINIMAP_MARGIN: f64 = 6.0;
const MINIMAP_ASPECT: f64 = 0.68;  // h/w 比率
```

### show_minimap_overlay ロジック

1. `game-overlay` WebView と `game` ウィンドウを取得
2. ゲームウィンドウの物理サイズから論理サイズを計算 (`scale_factor` 適用)
3. 保存済み位置があれば使用、なければ右下デフォルト位置を使用
4. コントロールバー高さ (`CONTROL_BAR_HEIGHT * zoom`) を考慮してY座標下限を設定
5. オーバーレイの位置とサイズを設定

### ウィンドウ追従ロジック

`game_window/mod.rs` の `on_window_event` で以下のイベントをハンドル:

- **Resized**: `game-content` WebView リサイズ + 陣形ヒント再配置 + ミニマップ再配置 + 遠征通知再配置 + 戦闘情報再配置 (`reposition_battle_info`)
- **Moved**: 陣形ヒント再配置 + 遠征通知再配置 + 戦闘情報再配置

```
reposition_formation_hint(app)  // FormationHintRect の dx/dy を使って画面座標を再計算
reposition_expedition_notification(app)  // ゲームウィンドウ右上に追従
show_minimap_overlay(app)  // ミニマップ有効時のみ
```

---

## api/formation.rs のロジック

**ファイル**: `src-tauri/src/api/formation.rs`

### 陣形名マッピング

```rust
fn formation_name(id: i32) -> &'static str
```

| ID | 名前 | 種別 |
|----|------|------|
| 1 | 単縦陣 | 通常 |
| 2 | 複縦陣 | 通常 |
| 3 | 輪形陣 | 通常 |
| 4 | 梯形陣 | 通常 |
| 5 | 単横陣 | 通常 |
| 6 | 警戒陣 | 通常 |
| 11 | 第一警戒航行序列(対潜警戒) | 連合 |
| 12 | 第二警戒航行序列(前方警戒) | 連合 |
| 13 | 第三警戒航行序列(輪形陣) | 連合 |
| 14 | 第四警戒航行序列(戦闘隊形) | 連合 |

### 陣形ボタン座標 (1200x720 キャンバス座標)

```rust
fn get_formation_button_rect(formation: i32, _ship_count: usize)
    -> Option<(f64, f64, f64, f64)>  // (x, y, w, h)
```

ボタンサイズ: 154x48 px (sally_jin アトラスのラベルスプライト)

**通常陣形 (3列 x 2行):**

| 陣形 | 中心 (cx, cy) | グリッド位置 |
|------|--------------|-------------|
| 単縦陣 | (663, 278) | 1列1行 |
| 複縦陣 | (858, 278) | 2列1行 |
| 輪形陣 | (1056, 278) | 3列1行 |
| 梯形陣 | (766, 517) | 1列2行 |
| 単横陣 | (960, 517) | 2列2行 |
| 警戒陣 | (1048, 517) | 3列2行 |

**連合艦隊陣形 (2列 x 2行):**

| 陣形 | 中心 (cx, cy) |
|------|--------------|
| 第一警戒 | (743, 263) |
| 第二警戒 | (993, 263) |
| 第三警戒 | (743, 468) |
| 第四警戒 | (993, 468) |

### show_formation_hint ロジック

1. `formation_hint_enabled` が `false` なら即リターン
2. ゲームウィンドウの `inner_position` とスケールファクターを取得
3. ボタン座標に `zoom * scale` を乗じて物理ピクセルオフセットを計算
4. コントロールバー高さ (28px) をY座標に加算
5. macOS では追加の座標オフセットを適用 (`dx += 6*scale, dy += 30*scale`)
6. `FormationHintRect` にオフセットを保存 (ウィンドウ移動時の再配置用)
7. `formation-hint` ウィンドウのサイズ・位置を設定して表示

### 陣形記憶の仕組み (battle.rs)

- **記録**: 戦闘開始API (`/api_req_sortie/battle` 等) で自軍陣形を `formation_memory` に保存
  - キー: `"{map_area}-{map_no}-{cell_no}"` (例: `"1-1-3"`)
  - 値: 陣形ID
  - 永続化: `formation_memory.json` にJSON保存 + GDrive同期
- **表示**: セル到達API (`/api_req_map/start`, `/next`) で記憶済み陣形をルックアップ
  - 大破警告表示中はスキップ
- **非表示**: 戦闘開始時に `hide_formation_hint` を呼び出し

---

## api/minimap.rs のロジック

**ファイル**: `src-tauri/src/api/minimap.rs`

### update_minimap_overlay

出撃中のノード情報が更新されるたびに呼び出される。

1. `minimap_enabled` を確認、無効なら即リターン
2. `send_minimap_data` を呼び出し

### send_minimap_data

1. `game-overlay` WebView を取得
2. `SortieRecord` から各ノードの情報を JSON 化:
   - `cell_no`: セル番号
   - `event_kind`: イベント種別 (戦闘/資源/ボス等)
   - `event_id`: イベントID
   - `has_battle`: 戦闘有無
3. `map_display` (例: `"1-1"`) をシリアライズ
4. `show_minimap_overlay` でオーバーレイサイズ・位置を設定
5. `window.updateMinimap(mapDisplay, nodes)` を eval で呼び出し

### overlay.html 側のミニマップ描画

1. `get_map_layout` で配置とスプライト表を取得（未キャッシュなら再取得。下の「マップ描画」参照）
2. スプライト表を入れ子の SVG で切り出して背景・線を描画（マップごとに1回）
3. SVG でノード円+ラベルを描画
   - 色: `CELL_COLORS` (戦闘=赤、ボス=濃赤、資源=黄、等)
   - 現在ノード: 黄色パルスアニメーション
   - 未訪問ルート: `grayscale(100%) opacity(40%)`
4. 下部に現在ノードラベルを表示

### ドラッグ・リサイズ

- **ドラッグ**: タイトルバー (`minimap-drag`) の `mousedown` → `mousemove` で `move_minimap` コマンドを呼出
- **リサイズ**: 右下ハンドル (`minimap-resize-handle`) → `resize_minimap` コマンドを呼出

---

## 大破警告の実装 (battle.rs + overlay.html)

### トリガー条件

`/api_req_map/next` (次のセルへ進撃) を傍受した時:

1. `taiha_alert_enabled` を確認
2. 出撃中の艦隊の各艦のHPを確認
3. `hp / maxhp <= 0.25` かつ `hp > 0` (大破状態) の艦を検出
4. ダメコン (応急修理女神/要員, `icon_type == 14`) を装備していれば除外
5. 大破艦が1隻以上いればオーバーレイを全画面展開して `showTaihaWarning(ships)` を eval

### overlay.html 側の表示

- 半透明黒背景 + 赤フラッシュアニメーション (0.5秒 x 3回)
- ダイアログ: 警告アイコン + 「大破進撃警告」タイトル + 大破艦名リスト + 確認ボタン
- 確認ボタン押下で `dismiss_overlay` コマンドを呼出 → ミニマップ復帰 or 非表示

---

## 戦闘情報オーバーレイの実装

- **ウィンドウ**: `battle-info` (520x140, decorations なし, transparent, always-on-top, click-through)。`open_game_window` で生成・`close_game_window` で破棄 (`game_window/mod.rs`)
- **データ構築**: `api/battle_info.rs` — `engagement_name` / `engagement_color` (交戦形態: 同航/反航/T字有利/T字不利)、`air_superiority_label` (制空: 0=均衡/1=確保/2=優勢/3=劣勢/4=喪失)、`extract_lbas_waves` (基地航空隊の波ごとの制空状態)
- **トリガー**: 昼戦系 API (`api_req_sortie/battle` 等) と夜戦開始 API (`sp_midnight` / `ec_night_to_day`) の処理内で `BattleInfoData` を構築し `show_battle_info_overlay` (`overlay.rs`)。母港帰投 (`api_port/port`) で `hide_battle_info_overlay`
- **状態**: `AppState.battle_info_enabled` (AtomicBool, `local/battle_info_enabled` に永続化) / `AppState.last_battle_info` (再有効化時の再表示用)
- **注**: 演習 (`api_req_practice/battle`) は現在未対応 (LogOnly 処理)

---

## 遠征通知の実装

### トリガー (フロントエンド: App.tsx)

- 1秒タイマーで `portData.fleets` の遠征帰還時刻をチェック
- 帰還まで60秒以内の艦隊を検出
- `show_expedition_notification` コマンドを呼出

### overlay.rs 側

- `expedition-notify` ウィンドウをゲームウィンドウ右上に配置
- 高さは通知件数に応じて動的計算: `BASE_H (28px) + items * ITEM_H (18px)`
- 幅: 250px 固定
- ウィンドウ位置: `game` ウィンドウの `inner_position + inner_size` から逆算

### expedition-notify.html 側

- `showNotifications(items)` で DOM を動的生成
- フェードインアニメーション (右からスライド, 0.3秒)
- 各遠征を `[艦隊番号] 遠征名` 形式で表示

---

## ゲームウィンドウとの連携 (`game_window/mod.rs`)

**ファイル**: `src-tauri/src/game_window/mod.rs`

### ウィンドウ構成定数

```rust
const GAME_WIDTH: f64 = 1200.0;   // KanColle ネイティブ解像度
const GAME_HEIGHT: f64 = 720.0;
const CONTROL_BAR_HEIGHT: f64 = 28.0;  // 注入されたコントロールバー
const MACOS_TITLEBAR_HEIGHT: f64 = 28.0;  // macOS のみ (Windows: 0.0)
```

### open_game_window の処理フロー

1. 既存ウィンドウがあればフォーカス
2. プロキシポートを `AppState` から取得
3. `game` ウィンドウを作成 (最小サイズ: 50% スケール)
4. `game-content` WebView を追加 (プロキシ経由, about:blank → DMM ナビゲーション)
5. **`game-overlay` WebView を追加** (透明、1x1px 非表示)
6. **`formation-hint` ウィンドウ+WebView を作成** (装飾なし、透明、always-on-top、カーソル無視)
7. **`expedition-notify` ウィンドウ+WebView を作成** (同上)
8. `on_window_event` でリサイズ/移動イベントをフック

### close_game_window の処理フロー

1. `formation-hint` ウィンドウを閉じる
2. `expedition-notify` ウィンドウを閉じる
3. Cookie 保存
4. `game` ウィンドウを閉じる

### set_game_zoom のオーバーレイ連動

- ズーム変更時に `game-content` WebView のzoomを設定
- ウィンドウサイズを `game_window_inner_size(zoom)` = `GAME_WIDTH * zoom x ((GAME_HEIGHT + CONTROL_BAR) * zoom + TITLEBAR)` に変更
  - ページのズームは CSS ピクセル全体に掛かるため、28px のコントロールバーも `zoom` 倍になる。2026-12-15 (v0.5.8) まではバーを 28px 固定で計算しており、100%未満ではゲームの下に余白が残り、100%超ではゲームの下端が切れていた。ゲームを窓の下端基準で探す画像取得 (`capture_game_image`) とクリック座標の正規化 (`mouse_hook::game_content_rect`) も、100%以外では `28 * (1 - zoom)` 論理ピクセルずれていた
  - 最小サイズも同じ式の 50% (600x374)
  - 遠征通知・演習通知の縦位置もバーを `zoom` 倍して求める (`overlay::scaled_control_bar_height`)。以前はここだけ 28px 固定だった
  - 窓を手で縦に広げた場合は下端基準の前提が崩れる (既存の制約)
  - 100%以外の倍率は式と単体テストで確認した。実アプリで倍率を切り替えた確認は行っていない
- **オーバーレイは意図的にリサイズしない** (1x1px のまま。リサイズすると入力をブロックする)
- ミニマップ有効時は `show_minimap_overlay` で再配置

## 認識結果バッジの配置（`public/nozaki-timer.html`、2026-12-15 実測）

座標はゲームキャンバス (1200x720) のピクセル。オフライン版 ([client-ui.md](client-ui.md)) で元クライアントの表示ツリーの `getBounds()` と描画結果の画素を読み、実際のオーバーレイ HTML を同じ座標系に重ねて確認した。オーバーレイ窓はゲーム領域と同じ位置・大きさに置かれ、ズームは WebView のズームで合わせる (`nozaki_timer::position_overlay`)。

| 対象 | 元クライアントの実測 | バッジ |
|------|----------------------|--------|
| 編成カードの COND (58x24) | バナー画像 x 424〜664・y 216〜276。右列は +513、下段は +168 ずつ | バナー右上の 2px 内側。左上 `(604 + 513c, 218 + 168r)` |
| 艦娘選択一覧の COND (20x18) | 行の当たり判定 x 585〜1123・y 221+43r〜264+43r。一覧パネルは x 528〜535 が影、536〜537 が金色の縁、538 から紙面。所属艦隊マークの画素は x 559〜582、行中心 y 243+43r | 紙面の左余白 `(538, 234 + 43r)`。右端 557 でマークの 1px 手前、中心 y 243+43r |
| 装備選択一覧の ★ (22x22) | アイコン枠 x 543〜597・y 189+45r〜243+45r (中心 y 216+45r)、行の当たり判定 y 195+45r〜240+45r (中心 217.5+45r)。紙面は x 503 から。アイコン画像は 45px を 1.2 倍で描き、絵柄の左端は最も広い種類で枠の左から 3.6px (x 546.6) | `(523, 206 + 45r)`。右端 545 で全種類のアイコンに掛からず、中心 y 217+45r |

変更前の値と問題:

- 艦娘選択の COND は 23x18 を `(529, 232 + 43r)` に置いていた。パネルの影と金色の縁をまたぎ、紙面の外に 9px はみ出していた。行中心より 2px 上でもあった
- ★は `(530, 207 + 45r)` で右端が 552。絵柄の広いアイコン (種類 10 は x 546.6 から、種類 2 は 549 から) に最大 5px 重なっていた
- 編成カードの COND は `(607, 218)` で、バナーの右端から 1px はみ出していた

3桁の値 (COND 100) は 20px 幅に収めるため 10px の字で描く (`three-digit`)。`node scripts/offline/verify-cond-overlay.mjs` が上の表の条件 (紙面内、マーク・アイコンに重ならない、行中心) を検査する。

未確認: 実アプリのゲーム画面上での見た目 (本番ゲームの操作は利用者が行う)。確認用ページ `/__offline/selector-preview`・`/__offline/equipment-bonus-preview` は同じ HTML を使う。

## マップ描画（ミニマップ・出撃詳細で共通、2026-12-13 見直し）

**ファイル**: `src-tauri/src/map_layout.rs`（配置の組み立て）、`commands/cache.rs` の `get_map_layout`、`public/overlay.html`、`src/utils/mapLayout.ts`、`src/components/battle/MapRouteView.tsx`

### 取得

`get_map_layout(map_display)` が `local/cache/kcs2/resources/map/{海域3桁}/{マップ2桁}_info.json`・`_image.json`・`_image.png` を読み、配置とスプライト表全体（data URI）を1回で返す。

- `ready=false`: 3ファイルがそろっていない。`_info.json` だけ読めた場合は `spots` を返す
- PNG は末尾の IEND チャンクまで書かれている場合だけ使う。プロキシはキャッシュをその場で書き込むため、書き込み途中のファイルを読むことがある
- `missing`: 定義が参照するがスプライト表にないフレーム名（警告ログに出す）

### 再取得（必須）

ゲームがマップのファイルを要求するのは `api_req_map/start` の後で、最初のミニマップ更新より遅い（2026-12-13 の 1-5 では約2秒後）。初めて出撃するマップでは最初の取得が必ず `ready=false` になる。

- ミニマップ: `ready` になるまで500ms間隔で最大120回取得する。その間は「マップデータ取得中…」を表示する。マップ変更・非表示で打ち切る
- 出撃詳細: 1秒間隔で最大30回

修正前は最初の1回で読めないと同じマップでは読み直さず、「マップデータ未取得」のまま出撃が終わった。

### スプライトの決め方（元クライアント `MapView.addSpot` に合わせる）

| 対象 | フレーム名 | 位置 | 回転 |
|---|---|---|---|
| 線 (`spot.line`) | `line.img` が空でなければ `map{key}_{img}`、なければ `map{key}_route_{spot.no}` | `spot + line.(x,y)` が左上 | `line.r` 度、左上を軸 |
| ルート (`spot.route`) | `map{key}_{route.img}` | `spot + route.(x,y)` が左上 | `route.r` 度、中心を軸 |

線の番号は地点番号 `spot.no` で決まる。線を持つ地点の中での順番ではない（修正前は順番で決めていたため、地点番号が連続しないマップで別の線を描く）。

### 描画

スプライト表を `<image>` として1つだけ置き、入れ子の `<svg viewBox>` で必要な矩形を切り出す。フレームごとにバックエンドで PNG を復号・切り出し・再符号化する方式（1-5 で9回）はやめた。ミニマップは地図部分をマップごとに1回だけ組み立て、進撃時は通過状態とセルだけを更新する。

### 未確認・未対応

- `spot.route` と回転 `r` の描画は、該当データを持つマップで表示を確認していない（確認済みは 1-5 のみで、どちらも持たない）
- macOS (WKWebView) での表示は未確認。SVG 内の要素に CSS の `filter: grayscale` が効かない場合、未通過の線は不透明度40%のカラー表示になる
- 定義の地点1件が読めない形式でも、その地点だけを飛ばして残りを描く。定義全体が読めない場合は警告ログを出して未取得として扱う

- 敵艦隊アイコン（`enemies`）は描かない
- イベント海域でゲージ段階ごとに追加される定義・スプライト表は読まない。該当ファイルの命名は現行クライアントで未確認
