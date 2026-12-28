# action log から画面遷移と操作を読み取る

最終照合: 2026-12-20 / 2cfd838

action log は、利用者のクリック・傍受した API・内部イベント・画面推定の変化を時刻順に 1 行ずつ残す記録である。これと dev ビルドの全画面サンプルを突き合わせて、「どの画面のどこを押すと何が起きるか」を調べ、クリック領域（`ui_event/mod.rs`）と [ui-regions.md](../KNOWLEDGE/ui-regions.md) を直す。

記録するのは**利用者が自分で行った操作の観測結果**だけである。ここで得た座標を使ってゲームへ操作を送ることはしない（[kantai-window.md](kantai-window.md) の「観測だけを行う」）。

## 記録の場所と形式

### action log（`action_log.rs`）

- 場所: `<app_local_data_dir>/local/action_logs/actions_YYYYMMDD.jsonl`（Windows では `%LOCALAPPDATA%\com.eo.kancolle-browser\local\action_logs\`）。
- リリースビルドでも記録する。日付が変わると新しいファイルへ切り替える。
- 保持: 起動時に 90 日より古いファイルと 200 個を超えた分を削除する（`RETENTION_DAYS`、`MAX_LOG_FILES`）。
- メモリ上にも直近 500 件を持ち（`MAX_ENTRIES`）、コマンド `get_action_log(limit)` で取得できる（既定 100 件）。
- 1 行 1 JSON。フィールド:

| フィールド | 内容 |
|---|---|
| `timestamp` | ローカル時刻 `YYYY-MM-DDTHH:MM:SS.mmm` |
| `session_id` | 起動ごとの ID（診断ログと共通。`diagnostics::session_id`） |
| `category` | 下表 |
| `action` | 操作名・endpoint・イベント名 |
| `detail` | 補足（無い行もある） |

### category と action

| category | action | detail | 記録元 |
|---|---|---|---|
| `Session` | `start` / `exit-requested` | `session_id=…` / 空 | `lib.rs` |
| `Click` | `game_canvas` | 下記の書式 | `mouse_hook::consume_clicks` |
| `Screen` | `click` / `api` | `Before -> After` / `Before -> After via <endpoint>` | `mouse_hook.rs` / `api/screen.rs` |
| `Fleet` | `click` | `Some(1) -> Some(2)` の形 | `mouse_hook.rs` |
| `Quest` | `period` / `category` | `None -> Some("Daily")` の形 | `mouse_hook.rs` |
| `API` | `/kcsapi/...` | `body_len=<応答の長さ>` | `api/mod.rs` |
| `API_PARSED` | `/kcsapi/...` | `variant=<解析結果の種別>` | `api/dispatch.rs` |
| `Event` | `proxy-ready` `port-data` `fleet-updated` `sortie-complete` `air-base-updated` | 件数など | `lib.rs`、`api/port.rs`、`api/fleet.rs`、`api/air_corps.rs` |
| `State` | `process_port` / `sortie_start` | `ships=<隻数>` / なし | `api/port.rs`、`api/battle.rs` |
| `Command` | `open_game_window` `close_game_window` `take_game_screenshot` `drive_login` `drive_logout` `drive_force_sync`、各ウィンドウの `show_*` `hide_*` `toggle_*` | 保存先など | 各コマンド |

`Click` の `detail` は次の 1 行（`event` は `UiEvent` の JSON）。

```
x=<0..1200> y=<0..720> screen=<クリック時の画面> screen_change=<true|false> target=<遷移先の表示名|-> event=<UiEvent>
```

- 座標は 1200x720 のゲーム座標。コントロールバーとゲーム領域外のクリックは記録されない。
- 500ms 以内の連続クリックは記録されない（`DEBOUNCE_MS`）。ホイールも記録されない。
- `screen` が `???` の行は、画面を推定できていない状態でのクリック。

応答本文は action log には入らない。本文が必要なときは保存済みの API ログ（`raw_api`。[battle-log.md](battle-log.md)、[api-intercept.md](api-intercept.md)）を時刻で突き合わせる。

### 全画面サンプル（dev ビルドのみ）

`mouse_hook::capture_full_screen` がクリックのたびにゲーム領域を撮影し、1200x720 に揃えて保存する（`cfg(debug_assertions)`）。リリースビルドでは作られない。

- 場所: `local/action_logs/screenshots/known/`（画面を推定できていたクリック）と `…/unknown/`（`???` でのクリック）。
- ファイル名: `<YYYYMMDD_HHMMSS_mmm>_<クリック時の画面>_<transition|action>_x<X>_y<Y>.png` と、同名の `.json`。
  - `transition` は画面が切り替わると判定したクリック、`action` は画面内操作。
  - `.json` は `id` `timestamp` `x` `y` `screen_before` `screen_after` `screen_change_click` `target_screen` `event` `image`。
- 撮影は `PrintWindow(PW_RENDERFULLCONTENT)` でゲームウィンドウだけを取り、コントロールバーを除いて切り出す。オーバーレイは別ウィンドウなので写らない。
- 撮影は**クリックを処理した直後**で、押した結果の画面とは限らない（遷移アニメーションの途中のことがある）。
- 自動削除は無い。2026-12-20 時点のこの PC では `known` に 6,924 ファイル（画像と JSON の合計）、`unknown` に 198 ファイルある。
- 件数と保存先は Debug タブの「全画面サンプル」に出る（`get_screen_sample_summary`）。

## 読み取りの手順

### 1. セッションで区切る

`category=Session action=start` が起動 1 回の先頭。`session_id` が同じ行が同じ起動の記録である。ゲームウィンドウの開閉は `Command` の `open_game_window` / `close_game_window`。

### 2. 画面の移り変わりを追う

`category=Screen` の行だけを抜き出すと、推定画面の履歴になる。`action=click` はクリックによる遷移、`action=api` は API による補正である。

- `click` の直後に同じ画面への `api` が続かない（＝行が出ない）のは正常。同じ画面なら記録しない。
- `click` で進んだ直後に `api` が**別の画面**へ直している箇所は、クリック領域か遷移先の定義が実際と違う疑いがある。
- `??? -> X via <endpoint>` は、クリックでは追えなかった画面を API で取り戻した箇所。その前のクリック行を調べる。

API がどの画面に対応するかは [kantai-window.md](kantai-window.md) の「API による補正」の表が現行の定義である。表に無い API は画面を変えない。

### 3. 追えていないクリックを洗い出す

`Click` 行のうち次のものが調査対象になる。

| 条件 | 意味 |
|---|---|
| `screen=???` | 画面を見失っている。直前の遷移の定義が足りない |
| `event={"UnknownClick":…}` で `screen` は既知 | その画面に未定義の領域がある（API を出さないタブ切替、一覧のページ送りなど） |
| `screen_change=true` なのに、後続の API や画像が別の画面を示す | 領域が広すぎる、または遷移先が違う |

各クリックについて次を確認する。

1. 直後（数秒以内）の `API` 行。API が出ていれば、その操作が API を伴うものだと分かる。出ていなければ画面内だけの切替。
2. 対応する全画面サンプル（ファイル名の時刻はクリック行の `timestamp` とミリ秒単位の差で対応する。別々に時刻を取っているので完全一致ではない）。押した位置に何があるかを目で確かめる。
3. 同じ画面・近い座標のクリックが複数あれば、まとめて領域の外周を決める。

### 4. 元クライアントの判定領域と照合する

押せる範囲の正確な矩形は、オフライン表示環境で元クライアントの表示ツリーから採取できる（[client-ui.md](client-ui.md) の「クリック領域の採取」）。実クリックの分布だけで外周を決めるより確実で、境界のずれ（艦隊タブの間隔、行の高さ）を防げる。採取済みの値は [ui-regions.md](../KNOWLEDGE/ui-regions.md) に載せている。

### 5. 反映する

- `ui_event/mod.rs`: `Screen` の追加、`detect_event` の分岐、`detect_<画面>` の領域。
- `mouse_hook.rs::screen_transition_from_event`: クリックで画面が変わる場合の遷移先。
- `api/screen.rs::from_api`: その画面を一意に示す API がある場合の対応。複数の画面で呼ばれる API は入れない。
- `api/screen.rs::has_fleet_tabs`: 艦隊タブを持つ画面を足した場合。
- テスト: `ui_event/tests.rs`（座標 → イベント）と `mouse_hook.rs` のテスト（実際のクリック列を再生して画面を見失わないこと）。期待値は実クリックと画像から決め、実装に合わせて作らない。
- 資料: [ui-regions.md](../KNOWLEDGE/ui-regions.md) の該当画面の表に、領域・イベント・出所を書く。Debug タブの日本語名表（`DebugTab.tsx` の `SCREEN_JA`）にも足す。

## 読むときの注意

- 推定画面がずれている間のクリックは、別の画面の領域で判定されている。`event` をそのまま信用せず、座標と画像で判断する。
- 母港の秘書艦へのクリックなど、API も画面遷移も伴わない操作は `UnknownClick` のまま残る。領域を定義する必要は無い。
- 遠征帰投や任務達成などの通知を閉じるクリックは、その下の画面の領域として判定されることがある。
- 一覧のページ送りやフィルタ変更はホイールでも行えるが、ホイールは記録されない。一覧の表示内容はクリック数からは復元できない（画像認識側はページ番号を画像から読む。[ship-selector-cond.md](ship-selector-cond.md)）。
- `Fleet` 行は艦隊タブのクリックで値が変わったときだけ出る。画面遷移で艦隊が `None` や第1艦隊に戻る変化は記録されない。

## 関連資料

- [kantai-window.md](kantai-window.md) — 画面状態の追跡の仕組み
- [ui-regions.md](../KNOWLEDGE/ui-regions.md) — 画面一覧とクリック領域（成果の反映先）
- [client-ui.md](client-ui.md) — オフライン表示環境での判定領域の採取
- [diagnostics.md](diagnostics.md) — 診断ログ（`session_id` を共有）
