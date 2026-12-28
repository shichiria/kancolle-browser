# 艦娘選択一覧と編成カードの COND 表示

最終照合: 2026-12-20 / 2cfd838

Windows の「編成 → 変更」で開く艦娘選択一覧（10 行）と、編成画面の艦カードに、各艦の COND を数値バッジで重ねる。設定は管理ウィンドウの「オーバーレイ → Cond」（`fleet_cond_enabled`）。

- 表示する値は傍受済み API の `api_cond` そのもの。取得後の自然回復を推計した値ではない。
- どの行がどの艦かは、**ゲーム画面の画像から一覧の状態（フィルタ・並び順・札条件・ページ）を読み、同じ一覧を所持艦データから組み立て直して**決める。艦名の画像照合や、クリック回数・ホイール回数からの推定は使わない。
- 画像を読むだけで、ゲームへの入力・ゲーム iframe への JS 注入・ゲーム内部変数の参照は行わない（`ship_selector.rs` 冒頭）。
- バッジの位置は [overlay.md](overlay.md) の「認識結果バッジの配置」。この資料は「何を認識してどんな表示データを作るか」までを扱う。

## 構成

| 役割 | 場所 |
|---|---|
| 観測ループ・画像認識・一覧の再構成 | `src-tauri/src/ship_selector.rs` |
| 画像の取得 | `game_window::capture_selector_image`（`game_window/mod.rs`）→ `platform::capture_game_image`（`game_window/windows.rs`） |
| 表示データの組み立てと窓の表示/非表示 | `nozaki_timer::refresh_overlay` / `show_overlay` |
| 描画 | `public/nozaki-timer.html`（`window.showFleetStatus`） |
| 参照データの生成 | `scripts/offline/selector-templates.js`（[client-ui.md](client-ui.md)） |
| 認識状態の保持 | `AppState.overlay.selector`（`ship_selector::Tracker`） |

## 観測ループ（`ship_selector::start`、Windows のみ）

ゲームウィンドウ生成時に `game_window/windows.rs::install_input_tracking` から起動し、180ms 間隔（＋撮影・照合時間）で次を繰り返す。ゲームウィンドウが無くなると終了する。

1. 設定が OFF、または推定画面が観測対象外なら、認識状態を初期化して待つ。観測対象は `may_observe` の 3 画面: `FleetComposition`、`ShipSelection`、`ShipChangeConfirm`。
2. 前回から入力リビジョンが進んでいたら `invalidate`（認識状態の破棄と表示消去）だけ行い、撮影は次の周回に回す。
3. 参照データと `main.js` の更新時刻が変わっていれば読み直す（後述）。読めなければ `invalidate` して待つ。
4. `capture_selector_image` で撮影する。
5. `recognize`（艦娘選択一覧）を試し、成立すれば `rows` で 10 行を組み立てる。
6. 一覧が成立しなかったときだけ `recognize_fleet`（編成カード）を試す。
7. 撮影開始時の入力リビジョンが今も同じなら `Tracker` に渡す。違えば認識状態を初期化する（撮影中に入力が進んだ画像は採用しない）。
8. `nozaki_timer::refresh_overlay` を呼ぶ。

`ShipChangeConfirm` を観測対象に含めるのは、クリックによる画面推定が「変更確認」に進んだまま、実際には一覧が開き直っていることがあるため（一覧の行クリックは `ShipSelect` として必ず `ShipChangeConfirm` へ遷移させる）。画面推定そのものは書き換えず、認識できた事実を表示の判断で優先する（`overlay_screen`）。

### 画像の取得条件

- `PrintWindow(PW_RENDERFULLCONTENT)` でゲームウィンドウの HWND だけを取り、ゲーム領域を切り出す。COND バッジは別ウィンドウ（`fleet-status`）に描くので、認識対象の画像に自分のバッジは混ざらない。
- ゲームウィンドウが最小化または非表示のときは撮影しない（`IsIconic` / `IsWindowVisible`）。前面かどうかは見ないので、背面にあっても認識は続く。
- 切り出した画像が 600x360 未満、または縦横比が 5:3 から 0.01 を超えてずれていれば失敗とする。成立したら 1200x720 に揃える（`FilterType::Triangle`）。
- 観測画像は保存も送信もしない。

## 艦娘選択一覧の認識（`recognize` → `Selection`）

参照データのテンプレートは「画素位置と色」の集合で、画像の同じ位置の色との平均絶対差で照合する（`score` / `classify`）。

- グループ内で値ごとの最小誤差を取り、最良が 8.0 以下、かつ次点との差が 2.0 以上のときだけ値を返す。暗転・ホバー・未知の表示は「判定不能」になる。
- テンプレートの標本数が 15 未満、座標や色が範囲外なら照合しない。

| 順 | グループ | 読む内容 | 結果 |
|---|---|---|---|
| 1 | `guard` | 一覧の固定部品 | 一覧が開いていること |
| 2 | `filter0`〜`filter7` | 艦種タブ 8 個それぞれの ON/OFF | `filters: [bool; 8]`（複数選択可） |
| 3 | `sort` | 並び順ボタンの表示 | `sort`: 1〜6 |
| 4 | `tag` | 札フィルタボタン | `tag`: 1〜3 |
| 5 | ページ番号 | 選択色の数字 | `page`（0 始まり） |

ページ番号（`read_numbered_page`）は、番号 5 個分の枠（幅 48・高さ 40、53px 間隔。艦娘一覧は左上 (737, 658)）ごとにシアン系の画素（`cyan`）を数え、12 画素以上ある枠を「選択中」とみなして数字のマスクと照合する。誤差 0.18 以下・次点との差 0.07 以上を満たす枠が**ちょうど 1 個**のときだけページが決まる。装備選択一覧と共通の処理で、あちらは左上 (716, 658) を使う。

1 項目でも判定不能なら全体が不成立になり、何も表示しない。

## 一覧の再構成（`rows`）

`GameState` の所持艦（`profile.ships`）から、元クライアントと同じ候補・順序・10 件区切りで行を作る。

- 艦種タブ（`category`）: `api_stype` → 0: 8,9,10,12 / 1: 7,11,18 / 2: 5,6 / 3: 3,4,21 / 4: 2 / 5: 1 / 6: 13,14 / 7: 15,16,17,19,20,22。ON のタブに属する艦だけ残す。
- 札: 1 = すべて、2 = `sally_area > 0`、3 = `sally_area == 0`。
- 並び順（同値は マスターの `api_sort_id` 昇順 → 所持艦 ID 昇順）:

| `sort` | 順序 |
|---|---|
| 1 | Lv 降順 |
| 2 | `api_sort_id` 昇順 → Lv 降順 → 所持艦 ID 昇順 |
| 3 | 所持艦 ID 降順 |
| 4 | 現在 HP / 最大 HP の昇順 |
| 5 | `api_ndock_time` 降順 |
| 6 | `api_cond` 降順 |

- 変更対象の艦も一覧に含める（除外しない）。同名・同改造・同 Lv の艦も所持艦 ID で区別する。
- 対象艦に `api_sort_id <= 0`、最大 HP 0 以下、COND が 0〜100 の範囲外のものがあれば不成立。ページの先頭が件数以上でも不成立。

順序の根拠は元クライアントの `ShipUtil.sort` / `ShipUtil.filterByShipFilterType`（[client-ui.md](client-ui.md)）。

## 編成カードの認識（`recognize_fleet` → `FleetView`）

編成画面でも画像で確認してから表示する。遊撃部隊（第3艦隊 7 隻）ではカードがホイールでずれ、艦隊自体もホイールで切り替わるため、クリックからは表示位置を決められない。

1. `fleet-selected` で選択中の艦隊タブ（1〜4）を読む。
2. `fleet-slot0`（左上カードの番号エンブレム）が 1 なら先頭表示（`origin` = 0）。3 で、かつ第3艦隊が 7 隻なら下側表示（`origin` = 2）。それ以外は不成立。
3. その艦隊の編成（`profile.fleets`）から `origin` 以降の最大 6 隻を行にする（`fleet_rows`）。7 隻は第3艦隊だけ許す。下側表示では 3〜7 隻目の 5 行になり、右下は空く。
4. 表示されている各カードの番号（`fleet-slot0`〜）を読み、`fleet_numbers_match` で確かめる。
   - 左列（偶数番目の位置）は全部読めて一致すること。
   - 右列は読めなくてもよい（PREV 矢印が右上の番号に重なる、左の艦の大破煙が右の番号を覆う、という実画面があるため）。読めた番号が期待と違えば不成立。
   - 一致した数が 3 以上（表示隻数が 3 未満なら全部）であること。

## 確定と破棄（`Tracker`）

- 同じ認識結果（状態と行の ID・COND）が**連続 2 回**一致して初めて確定する。1 回目は保留。
- 確定から 900ms を過ぎると無効。観測が続いていれば毎周回更新される。
- 確定時の入力リビジョンと現在の値が違えば無効。入力リビジョンはクリックとホイールのたびにフック内で進む（`signal_input`）。
- `invalidate` は認識状態を初期化し、装備ボーナス★の確定も破棄し、表示側へ `clearVisualConditions` を送る。呼ばれるのは: クリック・ホイールの処理時（`mouse_hook::consume_clicks`）、API による状態更新時（`nozaki_timer::sync`）、参照データが読めないとき。
- フック内の `signal_input` は、認識バッジを表示中なら `fleet-status` 窓へ非表示を非同期に要求する（`ShowWindowAsync(SW_HIDE)`）。入力処理は待たせない。

## 表示データの組み立て（`nozaki_timer::refresh_overlay`）

推定画面が改装系 4 画面のときは装備ボーナス★の処理に分かれる（[equipment-bonus-stars.md](equipment-bonus-stars.md)）。それ以外は次のとおり。

| 状況 | 表示する内容 |
|---|---|
| 一覧の COND が確定している（観測対象 3 画面のいずれか） | 一覧 10 行の COND（`candidate_conditions`） |
| 編成カードが確定している（同上） | 確定した行の COND（`verified_fleet` = true）と、その艦隊のタイマー |
| 推定画面が `FleetComposition` で、画像では未確定 | `overlay.fleet_conds`（API の編成順）から `current_fleet` の艦隊の COND。ただし第3艦隊が 7 隻以上のときは出さない |
| 上記以外 | 非表示 |

- 設定「Cond」が OFF なら COND は出さない。タイマーは別設定（`support_timer_enabled`）。
- 表示は 2 つの窓に分かれる。タイマーは `nozaki-timer`、COND と★は `fleet-status`。入力時や期限切れで隠すのは `fleet-status` だけで、タイマーは影響を受けない。
- `show_overlay` は表示直前に「渡された値が今の確定値と同じか」「処理中に入力リビジョンが進んでいないか」を確かめ、違えば `fleet-status` を隠す。
- 表示側へは `window.showFleetStatus(timers, conditions, candidateConditions, verifiedFleet)` を eval で渡す。フック側が HWND を直接隠していると Tauri の `show()` だけでは再表示されないことがあるため、`ShowWindowAsync(SW_SHOWNOACTIVATE)` も呼ぶ。2 つの窓はフォーカスを取らない設定。
- 表示側（`nozaki-timer.html`）は、一覧の COND と画像確認済みのカード COND に 800ms の期限を付け、更新が途絶えれば自分で消す。画像未確認のカード COND には期限が無い。内容が同じ更新では DOM を作り直さない。

色分けは `condClass`: 50 以上 = `sparkle`、30 未満 = `red`、40 未満 = `tired`、それ以外 = `normal`。

## 参照データ

| 項目 | 内容 |
|---|---|
| 置き場所 | `<app_local_data_dir>/local/selector-templates.json`（8MB 未満） |
| 形式 | `schema` = 1、`client_md5`、`templates`（`group` / `value` / `samples`）、`pages`（`page` / `mask`） |
| 互換性の確認 | `client_md5` が `local/cache/kcs2/js/main.js` の MD5 と一致すること。真正性の保証ではなく版の識別 |
| 読み直し | 参照データか `main.js` の更新時刻が変わったとき。アプリの再起動は不要 |
| 読めない・不一致のとき | ログに `[ShipSelector] Missing/incompatible local image references; candidate COND hidden` を出し、画像に基づく表示をすべて止める |

ゲーム画像から作るデータなのでリポジトリには同梱しない。利用者ごとに自分の保存済みクライアントから生成する。

### 生成手順

1. [client-ui.md](client-ui.md) の手順でオフライン表示環境を起動する。
2. ローカルページで GAME START まで進める。
3. 「COND認識テンプレート生成」を押す。`scripts/offline/selector-templates.js` の `buildSelectorTemplates` が、元クライアントの UI 部品（`ShipChoiceView`、`ShipSortButton`、`DeckSelector`、`DeckIndexEmblem` など）を**オフライン環境の中だけで**描画して画素を採り、サーバーが `.offline-client/selector-templates.json` とアプリデータの両方へ書く。

ゲームクライアントが更新されると `main.js` の MD5 が変わり、表示は止まる。再解析と再生成が必要。

### 現在の参照データ（2026-12-20 に内容を確認）

`client_md5` = `a6e4de672b713f327ef8bccbdac3ea4f`（クライアント 6.3.8.1 のキャッシュと一致）。テンプレート 105 個、ページ数字 150 個。

| グループ | 個数 | 内訳 |
|---|---|---|
| `filter0`〜`filter7` | 各 4 | 日本語表示/アイコン表示 × ON/OFF |
| `sort` | 6 | 並び順 1〜6 |
| `tag` | 20 | 札ボタン非表示 1、「全艦娘」の発光 17 段階、札あり 1、札なし 1 |
| `guard` | 1 | |
| `fleet-selected` | 4 | 艦隊タブ 1〜4 |
| `fleet-slot0`〜`fleet-slot5` | 各 7 | 番号 1〜7 |

「全艦娘」の札ボタンは約 1.2 秒周期で発光する。発光なしの参照だけでは周期的に判定不能になるため、発光の強さ 17 段階を同じ値（`tag` = 1）の参照として持つ。判定の閾値は緩めていない。生成時に、参照に使っていない中間段階を含む 67 通りを照合して確かめる（パックの `validation.tagAnimationChecks` = 67）。

## 検証

| 種類 | 対象 | 必要なもの |
|---|---|---|
| 通常の単体テスト（`ship_selector::tests`） | 並び順と同値処理、フィルタ・ページ・端数ページ、同名同 Lv 23 隻の全 6 並び順 × 3 ページ、連続 2 回確定、期限切れ・入力での無効化、7 隻のずれ、番号の遮蔽と矛盾、暗転・サイズ違いの拒否 | なし |
| `offline_selector_reference_frames`（ignored） | オフライン環境で採取した一覧画像を認識し、元クライアントが持つ正解（状態と行の ID 列）と照合。縮小・拡大後は「同じ結果」か「判定不能」だけを許す。暗転は拒否。成功時に `selector-replay.json` を書く | `.offline-client/` の `selector-templates.json`、`data.json`、`ui-*.json` |
| `offline_fleet_scroll_reference_frames`（ignored） | パック内 `fleetFrames` 5 状態の艦隊番号・表示開始位置・行対応、暗転の拒否 | `.offline-client/selector-templates.json` |
| `live_fleet_arrow_and_smoke_frames` / `live_capture_with_stale_confirmation_navigation`（ignored） | 実画面（PREV 矢印、大破煙、画面推定が変更確認に残った一覧） | 2026-09-06 の全画面サンプル |
| `node scripts/offline/verify-cond-overlay.mjs` | 表示 HTML を実行し、6 枚→5 枚の置き換え、期限切れ・入力時の消去などを確認 | なし |
| `node scripts/offline/verify-overlay-continuity.mjs` | タイマー DOM の維持、認識表示の期限切れと復元 | なし |
| `http://127.0.0.1:19480/__offline/selector-preview` | 認識結果と実際の表示 HTML を重ねた目視確認 | オフラインサーバーと `selector-replay.json` |

`fleetFrames` は元クライアントの部品を組み合わせた合成画像で、実際の艦隊を操作して撮った画像ではない。矢印や煙のような重なりは含まれないので、その確認は `live_*` 側が担う。

### 現在確認できている範囲

- `.offline-client/selector-replay.json`（2026-12-13 生成）に 5 状態が残っている: 駆逐艦タブのみ ON、札 1、並び順 1 の 1・2・4 ページ目、並び順 2 と 3 の 4 ページ目。現行クライアント（6.3.8.1）の画像で、状態と行の ID 列が一致した記録である。
- 現行クライアントで採取した一覧画像は 9 枚（正解付き 5 枚）。全 6 並び順・全艦種タブ・札条件を画像で網羅した確認は、現行版では行っていない（並び順 4〜6 と札 2・3 は単体テストと元クライアントの比較関数の照合による）。
- `live_*` の 2 件は実行できない。参照する 2026-09-06 の全画面サンプルがこの PC に残っていない。
- 今回の照合ではテストを実行していない（資料更新のみ）。

## 対象外と制限

- macOS は対象外（観測ループが Windows のみ）。macOS では API の編成順に基づくカード COND だけが出る。
- 入渠・解体・近代化改修など、編成以外の艦娘選択一覧は対象外。
- 拡大率やフォント描画の差で判定不能になれば表示しない。縮小表示で常に出ることは保証しない。
- 一覧が空、艦種タブがすべて OFF、認識に使う領域が何かに覆われている、といった状態では非表示になる。
- 認識は描画フレームと同期していない。操作直後は一度消え、2 回一致するまで（最短で約 0.4 秒）出ない。
- 本番のゲームで 7 隻編成を実際に操作しての確認は未実施。
- クリックに基づく旧式の一覧状態（`nozaki_timer::ShipSelectionData` と `update_ship_selection`）は今も更新されているが、表示には使っていない（`candidate_conditions` はテスト専用）。
