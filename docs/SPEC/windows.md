# ウィンドウ構成

最終照合: 2026-12-28 / v0.6.0

起動するとゲームウィンドウ (`game`) が開き、前回開いていた React ウィンドウが同じ位置・大きさで戻る。React ウィンドウ 6 枚は非表示で事前生成され、ゲームウィンドウ上部のコントロールバーのボタンで開閉する。ゲームウィンドウを閉じるとアプリ全体が終了する。

関連: [usability.md](usability.md)（操作性の指示・判断・検証結果）、[overlay.md](overlay.md)（重ね表示）、[platform.md](platform.md)（OS 差異）、[dmm-page-shim.md](dmm-page-shim.md)（DMM ページへの注入）

---

## 1. ウィンドウと WebView の一覧

### 1.1 React ウィンドウ（`tauri.conf.json` の `app.windows`、起動時に生成・すべて `visible: false`）

| ラベル | タイトル | 初期サイズ | 最小サイズ | 表示内容（`src/App.tsx` の `VIEW_MODE`） |
|---|---|---|---|---|
| `management` | KanColle Browser | 1400x900 | 800x600 | 母港 / 戦闘 / 装備 / 重ね表示 / 設定 のタブ。Debug タブは設定で ON にしたときだけ |
| `kantai` | KanColle Browser - 艦隊 | 600x900 | 400x600 | 艦隊のみ |
| `quests` | KanColle Browser - 任務 | 800x800 | 400x400 | 任務のみ |
| `improvement` | KanColle Browser - 改修 | 1100x800 | 600x400 | 改修のみ |
| `ships` | KanColle Browser - 艦娘 | 1200x800 | 600x400 | 艦娘一覧のみ |
| `event` | KanColle Browser - イベント | 1100x760 | 700x500 | イベント進行のみ |

- 6 枚とも同じ React アプリを読み込み、`getCurrentWindow().label` で表示を切り替える。
- 一覧は `window_toggle::AUXILIARY_WINDOWS` と一致する。
- 位置・サイズ・最大化・開閉を保存し、次の起動で戻す（5.1 節）。上の表のサイズは保存が無いときの値。
- 非表示の間も WebView は生きており、React の状態は保持される。

### 1.2 ゲームウィンドウ（`game_window::open_game_window` が生成）

| ウィンドウ | WebView | 内容 | サイズ |
|---|---|---|---|
| `game`（タイトル `KanColle`） | `game-content` | DMM のゲームページ（プロキシ経由）。`game_init.js` を注入 | ウィンドウ全面 |
| 同上 | `game-overlay` | `overlay.html`（大破進撃警告）。透明 | 通常 1x1、警告中だけウィンドウ全面 |

### 1.3 重ね表示用の別ウィンドウ（`game_window::create_auxiliary_windows`）

| ウィンドウ | WebView | HTML | 生成時サイズ |
|---|---|---|---|
| `formation-hint` | `formation-hint-content` | `formation-hint.html` | 200x170 |
| `battle-info` | `battle-info-content` | `battle-info.html` | 520x140 |
| `minimap` | `minimap-content` | `minimap.html` | 260x156 |
| `nozaki-timer` | `nozaki-timer-content` | `nozaki-timer.html` | 1200x720 |
| `fleet-status` | `fleet-status-content` | `nozaki-timer.html` | 1200x720 |

共通の属性（`create_clickthrough_window`）: 装飾なし・影なし・透明・非表示で生成・タスクバーに出さない・`set_ignore_cursor_events(true)`（クリックを通す）・`focused(false)`。`nozaki-timer` と `fleet-status` だけ `focusable(false)`。Windows では `game` をオーナーにする。常に `game` の上に出て、`game` を最小化すると一緒に消え、ほかのアプリの上には残らない。macOS では従来どおり常に最前面 (`always_on_top`)。各ウィンドウの表示条件と位置は [overlay.md](overlay.md)。

### 1.4 ポップアップ（`open_requested_window`）

ゲームページが新しいウィンドウを要求したときに `game-popup-{連番}` を生成する（タイトル `DMM`、1000x800）。

- `https` 以外の URL は拒否する（`is_allowed_popup_url`）。遷移も `https` と `about:blank` のみ許可。
- `window_features(features)` を渡し、Windows では開いた側の WebView2 環境（Cookie・プロキシ設定）を引き継ぐ。
- ページのタイトルをウィンドウタイトルへ反映する。
- DMM ポイント購入からの戻り URL を読み込んだら自動で閉じる（`is_point_charge_return_url`）: `https://point.dmm.com/window/close`、`/close.html`、`/close?basket_service_type=freegame`。

---

## 2. 起動シーケンス（`lib.rs` の `run`）

```
run()
 ├─ diagnostics::init / データフォルダー解決 / migration / action_log / GameState 生成
 ├─ Builder: plugin(opener, dialog) / manage(GameState, AppState) / invoke_handler
 │    └─ この時点で React ウィンドウ 6 枚が非表示で生成され、読み込みを始める
 ├─ setup
 │    ├─ api::ApiDispatcher::start
 │    ├─ local/ から設定を復元（settings::restore_flag / restore_json）
 │    ├─ local/cache を作成
 │    ├─ window_toggle::intercept_close_as_hide（6 枚の閉じるを非表示に置き換え）
 │    ├─ window_layout::restore_auxiliary（6 枚を前回の位置・大きさへ。まだ非表示）
 │    ├─ window_layout::start_autosave（15 秒周期の保存）
 │    ├─ spawn: proxy::start_proxy
 │    │    ├─ 成功 → AppState.runtime.proxy_port に保存、イベント `proxy-ready` (ポート番号) を emit
 │    │    │    ├─ ensure_ca_installed（3 節）→ false なら終了済みなので中断
 │    │    │    ├─ game_window::open_game_window（4 節）
 │    │    │    └─ window_layout::reopen（前回開いていた窓を表示）
 │    │    └─ 失敗 → エラーログのみ（ウィンドウは 1 枚も表示されない）
 │    └─ spawn: Google Drive 同期の自動復元
 └─ run ループ: RunEvent::ExitRequested で終了処理（5 節）
```

`open_game_window` が失敗した場合もエラーログのみで、表示中のウィンドウが無い状態になる。

## 3. 起動時の CA 証明書確認（`lib.rs` の `ensure_ca_installed`）

プロキシ起動後・ゲームウィンドウ生成前に必ず行う。CA が信頼されていない状態でゲームウィンドウを作らない。

1. `ca::is_ca_installed` が真ならそのまま進む。
2. 偽なら「CA証明書のインストール」ダイアログ（はい/いいえ、`tauri-plugin-dialog`）を出す。
   - いいえ → `app.exit(0)`
   - はい → `ca::install_ca_cert` を `spawn_blocking` で実行。成功で続行。失敗時は「CA証明書インストール失敗」ダイアログを出して `app.exit(1)`

確認とインストールの方法は [platform.md](platform.md) 3 節。管理 UI に CA インストールのボタンは無い（コマンド `is_ca_installed` / `install_ca_cert` は登録されているがフロントからの呼び出しは無い）。

## 4. ゲームウィンドウ

### 4.1 生成手順（`open_game_window`）

1. `game` が既にあればフォーカスして終わる。
2. プロキシのポートが 0 ならエラー `Proxy is not ready yet. Please wait and try again.`
3. `create_game_window`: ラベル `game`、`focused(false)`、内側サイズ・最小サイズは 4.2。サイズ変更は可能。`window_layout::restore_game` が前回の位置へ動かす（大きさは倍率で決まるので戻さない）。
4. `create_game_webview`: `game-content` を `about:blank` で生成。User-Agent、`game_init.js`（`build_game_init_script` でプレースホルダー展開）、OS 別設定（`platform::configure_webview`）、遷移フック（URL に `dmm.com` を含む遷移の 3 秒後に Cookie を保存）、新規ウィンドウフックを付ける。Windows ではさらに CDP で Edge の識別情報を上書きし、診断を取り付ける。
5. `add_overlay_webview`: `game-overlay` を (0,0) に 1x1 で追加。
6. `create_auxiliary_windows`: 1.3 の 5 枚。
7. `register_window_events`: 4.3。
8. `navigate_to_game`: `platform::prepare_navigation`（保存 Cookie の復元）→ 500ms 待機 → `https://play.games.dmm.com/game/kancolle` へ遷移。
9. `platform::install_input_tracking`: Windows のみ。マウスフック、艦娘選択の認識、装備ボーナスの認識を開始する。macOS は何もしない。

### 4.2 サイズとズームの式

定数（`game_window/mod.rs`）: `GAME_WIDTH = 1200`、`GAME_HEIGHT = 720`、`CONTROL_BAR_HEIGHT = 28`、`MACOS_TITLEBAR_HEIGHT`（macOS 28 / Windows 0）、`MIN_GAME_ZOOM = 0.5`。

```
game_window_inner_size(zoom) = ( 1200 * zoom, (720 + 28) * zoom + MACOS_TITLEBAR_HEIGHT )
```

| ズーム | Windows の内側サイズ（論理 px） |
|---|---|
| 50%（最小サイズと同じ） | 600 x 374 |
| 67% | 804 x 501.16 |
| 75% | 900 x 561 |
| 100%（初期） | 1200 x 748 |
| 125% | 1500 x 935 |
| 150% | 1800 x 1122 |
| 200% | 2400 x 1496 |

- ページのズームは CSS ピクセル全体に掛かるので、コントロールバーも `zoom` 倍になる。バーの実高さは `28 * zoom`。
- `set_game_zoom(zoom)`: `AppState.overlay.game_zoom` に保存 → `game-content` の `set_zoom` → ウィンドウと `game-content` を上の式のサイズに変更 → `reposition_overlays`（重ね表示 5 枚の再配置）。
- ズーム値は Rust 側では永続化しない。`game_init.js` が `localStorage` の `kc-game-zoom` に保存し、ページ読み込みのたびに 1 以外なら `set_game_zoom` を呼び直す。
- `game-overlay` はズーム変更で拡大しない（拡大すると入力を奪うため、表示時だけ必要な大きさにする）。
- スクリーンショット（`capture_game_image`）とクリック座標の正規化（`mouse_hook::game_content_rect`）は、ゲーム領域を「クライアント領域の下端に接する、幅に対して 5:3 の矩形」として求める。ウィンドウを手で縦に広げるとこの前提が崩れる。
- 倍率 50%・67%・150%・200% で、バーが 1 行に収まり、ミニマップが追従することを実アプリで確認した（[usability.md](usability.md)）。

### 4.3 ウィンドウイベント（`register_window_events`）

| イベント | 処理 |
|---|---|
| `Resized` | `game-content` を新サイズに合わせる。大破進撃警告の表示中はそれも全面に合わせる。`reposition_overlays` |
| `Moved` | `reposition_overlays`（陣形ヒント・戦闘情報・ミニマップ・`nozaki_timer` の 2 枚） |
| `CloseRequested` | `window_layout::save` → `app.exit(0)`。終了イベントの時点では `game` が既に消えていて位置を読めないため、ここで保存する |

最小化のときに重ね表示を隠す処理は書いていない（Windows はオーナー関係で OS が隠す）。

### 4.4 検証用の起動

debug build だけ、環境変数 `KANCOLLE_BROWSER_TEST_URL`（`http://127.0.0.1…` のみ）で DMM の代わりにローカルの確認用ページを開ける（`game_window::game_url`）。このときは HTTPS の復号をしないので CA の確認も飛ばす（`is_ui_check`）。使い方は `scripts/ui-check/README.md`。

## 5. 閉じる・終了の挙動

| 操作 | 挙動 |
|---|---|
| React ウィンドウ 6 枚の × | `prevent_close` して `hide()`（`intercept_close_as_hide`）。アプリは終了しない |
| React ウィンドウの最小化 | OS 既定の最小化。特別な処理は無い |
| `game` の × | `app.exit(0)` |
| アプリ終了（`RunEvent::ExitRequested`） | `window_layout::save` → `mouse_hook::uninstall` → `game-content` から DMM の Cookie を集めて `local/dmm_cookies.json` に保存（0 件なら書かない）→ `diagnostics::shutdown` |
| ポップアップの × | 通常どおり閉じる |

重ね表示用の 5 枚はゲームウィンドウの終了＝アプリ終了でまとめて消える。

### 5.1 位置・大きさ・開閉の保存（`window_layout.rs`）

`local/window_layout.json` に、React ウィンドウ 6 枚と `game` の外側の位置（物理 px）・内側の大きさ（論理 px）・最大化・開閉を保存する。位置はモニターの並びと同じ物理 px で、大きさは倍率の違うモニターへ移しても変わらない論理 px で持つ。戻すときは先に動かしてから大きさを決める（`restore_window`）。

- 保存の時機: 15 秒周期（変化があったときだけ書く）、`game` を閉じるとき、アプリ終了時。
- 前回開いていた窓を戻し終えるまで（`reopen` が済むまで）は保存しない。起動途中の「まだ何も開いていない」状態で上書きしないため。
- 最小化・最大化中は OS が返す座標が元の大きさではないので、直前の通常時の値を残す（`merge`）。
- 戻すのは、タイトルバーが横 120px 以上・縦 32px 分、どれかのモニターに入るときだけ（`reachable`）。モニターを外した後に画面外へ出るのを防ぐ。
- 戻した窓は `show()` だけで、フォーカスは移さない。
- `save` は全部の窓を読み終えてから `SAVED` をロックする。窓の読み取りはメインスレッドの応答を待つので、ロックを持ったまま読むと、自動保存中に `game` を閉じたとき互いに待ち合って止まる。

## 6. コントロールバー（`game_init.js` の `addControlBar`）

DMM のトップフレームに `#kc-control-bar` を挿入する。位置は画面上端、高さ 28 CSS px、`z-index: 99999`、背景 `#16213e`。ログインページなど DMM のどのトップページにも出る。左から順に次のとおり。

| 順 | ID・属性 | 表示 | 押したとき |
|---|---|---|---|
| 1 | `kc-zoom` | 50% / 67% / 75% / 100% / 125% / 150% / 200% | `localStorage['kc-game-zoom']` に保存し `set_game_zoom { zoom }`。保存が無ければ 100% を選んだ状態 |
| 2 | `kc-mute` | 🔊 / 🔇 | `toggle_game_mute { muted }` |
| 3 | `kc-screenshot` | 📷 撮影 | `take_game_screenshot`。1.5 秒間「✓ 保存」か「⚠ 失敗」を出す |
| 4 | `kc-minimap` | 🗺 ミニマップ | `set_minimap_enabled` で ON/OFF |
| 5 | `kc-display` | 👁 重ね表示（押している間は「← 戻る」） | 6 の列を切替の列（`#kc-switches`）に入れ替える。もう一度押すか、マウスがバーを離れて 5 秒たつと戻る。ミニマップの位置調整中は戻らない |
| 6 | `data-view`（`#kc-views` の中） | 📊 母港・⚔ 戦闘・🔫 装備（管理ウィンドウのタブ）、📜 任務・⚓ 艦隊・👧 艦娘・🔧 改修・🎪 イベント（別の窓） | `toggle_view { view }`（7 節） |
| 7 | `kc-notices` | 知らせ（右寄せ） | — |
| 8 | `data-view="options"` | ⚙ 設定 | `toggle_view { view: "options" }` |
| 9 | `kc-reload` | ↻ | `window.location.reload()`。出撃中は 1 回目で「出撃中 もう一度押すと再読込」に変わり、3 秒以内の 2 回目で実行する |

切替の列: 陣形候補・戦闘情報・Cond・装備★・修理タイマー・大破警告（`data-overlay`、それぞれの `set_*_enabled`）、`kc-adjust`（「ミニマップを動かす」/ 調整中は「位置を決定」）、`kc-adjust-reset`（「元の位置へ」。調整中だけ出る）。ゲーム画面の上にメニューを広げないので、ゲームを隠さず、クリックの観測にも混ざらない。

4 と 5 は入れ替わる列の左に置く。列の幅が変わっても動かないので、「重ね表示」を同じ場所でもう一度押せば閉じる。調整中の「位置を決定」は黄色にして、ON の青と区別する。

状態の表示:

- 1 秒ごとと操作の直後に `get_control_bar_state`（`control_bar.rs`）を呼び、ボタンに状態を出す（`aria-pressed="true"`）。ON の重ね表示は明るい青の塗り、開いている画面は黄色の下線で、2 つを見分けられるようにしている。
- `kc-notices` に出すもの: 操作の失敗（5 秒）、大破艦（赤）、演習の締切（黄）、遠征ごとの残り時間。大破艦がいる間はそれだけを出す。大破の知らせは進撃した後も残り、次の戦闘結果か母港で更新する。状態の取得に 3 回続けて失敗したら「アプリの状態を取得できません」を出す。残り 1 分以内と帰投後の遠征は「帰投」（黄）。残り時間は 1 時間未満が「45分」、以上が「3:20」。
- 遠征の帰投時刻は母港の応答と、遠征を出した直後の `api_get_member/deck` から取る（`fleet::apply_expeditions`）。
- 演習の締切を出す時間帯は [overlay.md](overlay.md) 1.1 節。
- 幅が足りないときは、先頭の知らせを残して右側から切れる。

バーの文字は 12px で、ページのズームと一緒に拡縮する。50% では 6px 相当になる。

基地航空隊の補給警告 `#kc-airbase-supply-warning` も同じ関数が挿入する（[overlay.md](overlay.md)）。

## 7. 画面の開閉（`window_toggle.rs`）

`toggle_view { view }` の 1 コマンドで開閉する。`view` は窓 5 枚（`kantai` / `quests` / `improvement` / `ships` / `event`）か、管理ウィンドウのタブ（`homeport` / `battle` / `equips` / `overlay` / `options` / `debug`）。

| 押したときの状態 | 動作 |
|---|---|
| 非表示・最小化・管理が別のタブ・ゲームの後ろに隠れている | 表示して前に出す（最小化は解除、管理は該当タブへ） |
| 見えている | 閉じる（`hide()`） |

- 「ゲームの後ろに隠れている」は、窓の面積の半分以上が `game` に重なり、`game` が 700ms より前から最前面にあること（`covered_by_game`）。バーを押すとその瞬間に `game` が前に出るため、押した後の前後関係では判定できない。最前面になった時刻は `watch_foreground` が 200ms ごとに記録する。フォーカスのイベントは WebView 単位で、ほかの窓が前に出たことを知らせないため使わない。
- 管理ウィンドウのタブは React が持つ。Rust からはイベント `management-tab-requested` で切り替えを頼み、React は切り替わったタブを `report_management_tab { tab }` で返す（`src/hooks/useManagementTab.ts`）。選んだタブは `local/management_tab.json` に残る。
- 操作は `action_log::record("Command", "toggle_view", …)` に残る。

## 8. その他のゲームウィンドウ用コマンド

| コマンド | 内容 | 呼び出し元 |
|---|---|---|
| `open_game_window` | 4.1 | 起動時の自動実行のみ |
| `close_game_window` | マウスフック解除 → 重ね表示 5 枚を close → Cookie 保存 → `game` を close | 呼び出し元なし（9 節） |
| `set_game_zoom { zoom }` | 4.2 | `kc-zoom` |
| `toggle_game_mute { muted }` / `get_game_mute` | `local/game_muted` に保存し、OS 別 API でミュート | `kc-mute` |
| `take_game_screenshot` ほか | [platform.md](platform.md) 7 節 | `kc-screenshot`、設定タブ |

## 9. ウィンドウ役割入れ替え時の既知の副作用・課題の現状

v0.6.0 で廃止した旧計画書「ウィンドウ役割入れ替え」に残っていた項目を、現行コードで確認した結果。

| 項目 | 現状 |
|---|---|
| `reset_browser_data` が使えない（Windows） | 未解消。`commands/cache.rs` の `reset_browser_data` は `game` が存在するとエラー「ゲーム画面を閉じてから実行してください」を返す。`game` を閉じるとアプリが終了するため、設定タブの「ブラウザデータ全削除」は Windows では常にこのエラーになる |
| 同（macOS） | 未解消。データ消去後に `game` を `close()` する。`CloseRequested` で `app.exit(0)` が走るため、リセット操作でアプリが終了する。実機では未確認 |
| `close_game_window` が未使用 | 未解消。`invoke_handler` に登録されたままで、フロント・`game_init.js` からの呼び出しは無い。呼ぶと `game` が閉じてアプリが終了する |
| 管理ウィンドウの最小化の扱い | 最小化は OS 既定の動作。バーのボタンで元に戻せる（7 節） |
| ゲーム読み込み中の表示 | 未対応。読み込み画面は無い |
| macOS の Cmd+Q | 専用の処理は無い。終了処理は `RunEvent::ExitRequested` に集約されている。実機では未確認 |
| ゲームウィンドウ生成中の競合の排他（AtomicBool） | 未実装。`open_game_window` は `game` の有無だけを見る |

## 10. 権限（`src-tauri/capabilities/`）

| ファイル | 対象 | 権限 |
|---|---|---|
| `default.json` | `windows`: `management` `kantai` `quests` `improvement` `ships` `event` | `core:default` `core:event:default` `opener:default` |
| `game-controls.json` | `windows`: `game-content` `game-overlay` | `core:default` `core:event:default` |

- `game-controls.json` は WebView のラベルを `windows` キーに書いている（ウィンドウのラベルは `game`）。この指定が実際に適用されているかは未確認。
- `build.rs` は `tauri_build::build()` のみで、アプリ独自コマンドの許可リストを定義していない。`game_init.js` や重ね表示の HTML が呼ぶコマンドはすべてアプリ独自コマンドである。
