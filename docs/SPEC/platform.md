# プラットフォーム差異（macOS / Windows）

最終照合: 2026-12-20 / 2cfd838

対応 OS は Windows と macOS のみ（`game_window/platform.rs` がそれ以外で `compile_error!`）。両 OS とも、ゲーム用 WebView の通信をローカルの hudsucker MITM プロキシ（`127.0.0.1:19080`）に通して API を傍受する。OS で異なるのは WebView エンジンに依存する部分で、`game_window/windows.rs` と `game_window/macos.rs` が同じ関数名で実装を分けている。

関連: [windows.md](windows.md)（ウィンドウ構成）、[dmm-page-shim.md](dmm-page-shim.md)、[../KNOWLEDGE/dmm-connection.md](../KNOWLEDGE/dmm-connection.md)

---

## 1. OS 別実装の入口（`game_window/platform.rs`）

`platform::*` として次の関数・定数を OS ごとに提供する。

| 名前 | Windows (`windows.rs`) | macOS (`macos.rs`) |
|---|---|---|
| `TITLEBAR_HEIGHT` | 0.0 | 28.0 |
| `initialization_script` | 受け取ったスクリプトをそのまま返す | 同じ |
| `configure_webview` | `data_directory` + `additional_browser_args`（プロキシとバイパスを含む） | `proxy_url` + `data_store_identifier` |
| `prepare_navigation` | 保存したセッション Cookie を CDP で戻す（5 節） | `cookie::restore_cookies_native`（5 節） |
| `apply_browser_identity` | CDP `Emulation.setUserAgentOverride` | 何もしない |
| `install_diagnostics` | `webview_diagnostics::install`（9 節） | 何もしない |
| `install_input_tracking` | マウスフック、艦娘選択の認識、装備ボーナスの認識を開始 | 何もしない |
| `set_muted` | `ICoreWebView2_8::SetIsMuted` | `_setPageMuted:` |
| `save_screenshot` | `PrintWindow` で取得して切り抜き | `screencapture` で取得して切り抜き |
| `all_cookies_by_cdp` / `capture_game_image` | あり | なし |

## 2. 差異の一覧

| 項目 | Windows | macOS |
|---|---|---|
| WebView エンジン | WebView2 (Chromium) | WKWebView |
| プロキシの指定 | `--proxy-server=http://127.0.0.1:{port}`（`additional_browser_args`） | `proxy_url` |
| プロキシのバイパス | `*.dmm.com;*.dmm-corp.com;*.dmm.co.jp;*.dmmgames.com;*.dmmapis.com` | なし（全通信がプロキシを通る） |
| ブラウザデータの保存 | `{データフォルダー}/local/game-webview/`（`EBWebView/`） | `data_store_identifier`（16 バイトの固定 ID、ASCII で `kancolle-browser`） |
| User-Agent | インストール済み WebView2 の版から作った Edge の文字列 | 同じ書式で版は固定値 `132.0.0.0`（`FALLBACK_EDGE_VERSION`） |
| Client Hints の上書き | CDP で上書き | なし |
| CA の確認 | `certutil -verifystore Root <SHA-1>` | `security find-certificate -a -Z -c "KanColle Browser CA"` |
| CA の登録 | PowerShell で `certutil -addstore Root` を昇格実行（UAC） | `security import` → `security add-trusted-cert`（パスワード入力） |
| Cookie の保存 | CDP `Network.getAllCookies` | `Webview::cookies()` |
| Cookie の復元 | セッション Cookie だけ CDP `Network.setCookie` | 全件をネイティブ `set_cookie`（+365 日） |
| ミュート | `ICoreWebView2_8::SetIsMuted` | `_setPageMuted:`（Private API） |
| スクリーンショット | `PrintWindow` | `/usr/sbin/screencapture` |
| タイトルバーの補正 | 0 | 28（内側サイズにタイトルバーが含まれる） |
| 重ね表示の位置補正 | なし | 陣形ヒント・タイマー・バッジに `(+6s, +30s)`（[overlay.md](overlay.md) 8 節） |
| クリックの監視・画面推定 | あり（`mouse_hook.rs`） | なし |
| 艦娘選択の COND・装備ボーナス ★ | あり | なし |
| 基地航空隊の補給警告 | あり | 出ない（判定に使う画面 `SortieSelectEvent` はマウスフックが設定する） |
| CDP 診断ログ | あり | なし |
| ブラウザデータ全削除 | 常にエラー（8 節） | 消去後にアプリが終了する（8 節） |

データフォルダーは Tauri の `app_local_data_dir()`（識別子 `com.eo.kancolle-browser`）。

## 3. CA 証明書（`ca.rs`、`proxy/mod.rs`）

### 3.1 生成と保存

`proxy::start_proxy` が `load_or_generate_ca` を呼ぶ。データフォルダー直下の `ca.key.pem`・`ca.cert.pem` があれば読み込み、無ければ生成する。どちらも無いとき、旧版の保存先 `{OS のローカルデータ}/kancolle-browser/` に両方あればコピーして引き継ぐ。

### 3.2 確認（`is_ca_installed`）

`ca.cert.pem` の SHA-1 指紋（`certificate_thumbprint`）を求め、信頼ストアにその証明書自体があるかを調べる。名前では照合しない。

- Windows: `certutil -verifystore Root <指紋>` の終了コード（`CREATE_NO_WINDOW`）。
- macOS: `security find-certificate -a -Z -c "KanColle Browser CA"` の `SHA-1 hash:` 行に同じ指紋があるか（`keychain_lists_thumbprint`）。

データフォルダーを作り直すと認証局が再生成され、同名の古い証明書だけが信頼ストアに残る。名前で照合するとこの状態を登録済みと誤り、ゲームは `ERR_CERT_AUTHORITY_INVALID` で真っ白になる（2026-12-13 に発生、修正）。`ca.cert.pem` を読めない場合は未登録として扱う。古い同名の証明書は削除しない。

### 3.3 登録（`install_ca_cert`）

- Windows: `powershell.exe -NoProfile -Command` で `Start-Process certutil.exe -ArgumentList '-addstore','Root','"<pem>"' -Verb RunAs -Wait -PassThru` を実行し、終了コードを返す。UAC のダイアログが出る。
- macOS: `security import <pem> -k ~/Library/Keychains/login.keychain-db -t cert`（既にある場合は続行）→ `security add-trusted-cert -d -r trustRoot -k <keychain> <pem>`。パスワードの入力が要る。

起動時の確認ダイアログの流れは [windows.md](windows.md) 3 節。

## 4. ゲーム用 WebView の設定

- 両 OS とも `game-content` を `about:blank` で作り、Cookie を復元してから DMM へ遷移する（[windows.md](windows.md) 4.1 節）。
- Windows の `additional_browser_args` は `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --proxy-server=http://127.0.0.1:{port} --proxy-bypass-list=…`。wry はこの引数を指定すると `proxy_url` を無視するため、プロキシの指定を必ず自前で含める（[../KNOWLEDGE/dmm-connection.md](../KNOWLEDGE/dmm-connection.md)）。
- プロキシのポートは 19080 固定。使用中のときだけ OS が割り当てたポートになる（`proxy::bind_proxy_listener`）。固定の理由は、WKWebView がポートの変化を別オリジンと扱い Cookie・セッションを失うため（`proxy/mod.rs` のコメント）。
- macOS の `data_store_identifier` が要求する OS の版は今回確認していない（旧資料は macOS 14 以上と記載）。
- `tauri.conf.json`: `macOSPrivateApi: true`（`_setPageMuted:` などに必要）、`security.csp: null`。

## 5. Cookie の保存と復元（`cookie.rs`）

DMM のログイン状態を再起動後も保つための仕組み。保存先は `{データフォルダー}/local/dmm_cookies.json`（`cookie_file_path`）。

### 5.1 保存

対象は DMM のドメイン（`dmm.com`・`dmm.co.jp` とそのサブドメイン、`is_dmm_domain` の後方一致）。

| 契機 | 処理 |
|---|---|
| `game-content` が URL に `dmm.com` を含むページへ遷移 | 3 秒後に `save_game_cookies`（`game_window::schedule_cookie_save`） |
| アプリ終了（`RunEvent::ExitRequested`） | `collect_dmm_cookies` → `write_cookie_file`（同期実行） |
| コマンド `save_game_cookies` | 同じ処理。フロントからの呼び出しは無い |

0 件のときはファイルを書き換えない。

- **Windows**: CDP `Network.getAllCookies`（`game_window::browser_cookies` → `windows::all_cookies_by_cdp`、3 秒で打ち切り）の結果を `entries_from_cdp` で保存形式にする。項目は `name`・`value`・`domain`・`path`・`http_only`・`secure`・`session`・`host_only`（ドメインが `.` で始まらない）・`same_site`。取得に失敗した回は 0 件として扱い、前回のファイルを残す。応答は全 Cookie の値を含むため、ログにもエラー文字列にも入れない。
- **macOS**: `Webview::cookies()` で全件を列挙し、自前のフィルタで絞る。項目は `name`・`value`・`domain`・`path`・`http_only`・`secure`。

`cookies()` と `cookies_for_url()` を使い分ける理由:

- Windows で `cookies()` を使わない: `cookie` クレートの `domain()` は先頭のドットを落とすため、「そのホスト限定」か「サブドメイン共有」かが分からなくなる。期限の有無と合わせて CDP の値をそのまま保存する。
- `cookies_for_url()` を使わない: wry 0.54 の WKWebView 実装はドメインを完全一致で絞るため、`.dmm.com` の Cookie が漏れる（macOS で自動ログインできなかった原因）。

### 5.2 復元（Windows）: セッション Cookie だけを期限なしで戻す

`windows::prepare_navigation` が、DMM への最初の遷移の前に 1 回だけ実行する。

1. `cookie::saved_session_cookie_params` がファイルを読み、`session_cookie_cdp_params` で CDP 用の引数を作る。
2. 1 件ずつ CDP `Network.setCookie` を呼ぶ（`set_cookie_by_cdp`）。全体を 5 秒で打ち切る。
3. ログは `Restored {成功数}/{総数} DMM session cookies`。Cookie の値は出さない（名前と件数だけ）。

`session_cookie_cdp_params` の条件:

- 対象は保存時に `session: true` だった Cookie だけ。期限付きの Cookie は WebView2 のプロファイルに残っているので書き換えない。
- 期限（`expires`）を付けない。復元後もセッション Cookie のまま。値は保存時のまま。
- `host_only: true` は `url`（`https://{host}{path}`）指定、それ以外は先頭ドット付きの `domain` 指定で、DMM が付けた適用範囲を保つ。
- `SameSite` は `Strict`・`Lax` をそのまま渡す。`None` は `secure` のときだけ渡す。それ以外は付けない。
- `session`・`host_only` を持たない保存データ（旧版、`cookies()` 経由）は復元しない。推測で補わない。
- 名前が空、DMM 以外のドメインは飛ばす。`/` で始まらない `path` は `/` にする。

`ICoreWebView2CookieManager`（ネイティブの `set_cookie`）を使わない理由: `SameSite=None` でドット付きドメインの Cookie を拒否する。

**経緯（2026-12-15、v0.5.8）**: 起動のたびに `play.games.dmm.com` から `accounts.dmm.com/service/login/password` へ飛ばされ、ログイン操作が必要だった（2026-12-13 の 9 回の起動すべて）。DMM のログイン状態は `INT_SESID`・`INT_SESID_SECURE`・`login_session_id` など期限のない Cookie が持つ。Chromium は前回のセッションを復元する設定でない限り、起動時にこれらを削除する。プロファイルの Cookie 台帳（`EBWebView/Default/Network/Cookies`）で、`secid`・`login_secure_id` は約 1 年の期限付き、上記は期限なしであることを確認した。「`data_directory` がセッション Cookie を再起動間で保持する」という以前の理解は誤り。

### 5.3 禁止: 全 Cookie を期限付きで書き直す方式（Windows）

以前の `document.cookie` 注入は、全 Cookie を +365 日の期限付きで書き直していた。失効した認証値が残り続け、全ページで実行した版ではログイン直後の新しい Cookie も上書きして、ログインループと 401 を起こした。Windows では次を守る。

- 期限を延ばさない。
- 復元は遷移前の 1 回に限る。
- プロファイルに残っている（期限付きの）Cookie に触れない。
- `document.cookie` 注入を使わない（`about:blank` は不透明オリジンで無効、クロスドメイン・HttpOnly も書けない）。

サーバー側でセッションが切れていれば DMM がログインページへ送り、ログイン後の値で保存し直される。

### 5.4 復元（macOS）: ネイティブ `set_cookie`

`macos::prepare_navigation` → `cookie::restore_cookies_native`。保存した全件を `build_restore_cookies` で +365 日の期限付きに作り直し、`Webview::set_cookie`（WKHTTPCookieStore）で入れる。

- WKWebView はセッション Cookie を再起動間で保持しない。
- `document.cookie` 注入は 5.3 と同じ理由で使えない。`set_cookie` には不透明オリジン・クロスドメイン・HttpOnly の制限が無い。
- ドメインの無い Cookie は飛ばす（wry の WKWebView 実装が NSHTTPCookie を作れず panic するため）。
- 保存データに `secure` が無いときは `true` として扱う。
- macOS の復元は全件を期限付きで書き直している。5.3 の禁止は Windows の失敗から決めたもので、macOS で同じ問題が起きるかは確認していない。

### 5.5 確認状況

- Windows: 実アプリで、ログイン済みの状態から再起動し、ログに `Restored 7/7 DMM session cookies`、続いてログインページを経由せず `api_start2` の読み込みまで進むことを確認した（2026-12-15）。
- アプリを強制終了した場合は終了時の保存が走らないため、最後に DMM ドメインへ遷移した時点の値で復元する。
- サーバー側でセッションが失効した後の挙動は実機で確認していない。
- macOS は今回確認していない。

### 5.6 削除

- `clear_cookies`: `dmm_cookies.json` を削除するだけ。WebView 内の Cookie は消さない（設定タブ「Cookie」）。
- `reset_browser_data`: 8 節。

## 6. ミュート（`toggle_game_mute` / `get_game_mute`）

- 状態は `AppState.prefs.game_muted` と `local/game_muted` に保存し、起動時に復元する。
- 適用は OS 別の `set_muted`。Windows は `ICoreWebView2_8::SetIsMuted`、macOS は `_setPageMuted:` に `1`（`_WKMediaAudioMuted`）/ `0`。
- ページを読み込むたびに `game_init.js` が `get_game_mute` で状態を取り、ミュート中なら `toggle_game_mute { muted: true }` を呼び直す。

## 7. スクリーンショット（`game_window/screenshot.rs`）

コントロールバーの「📷 撮影」から `take_game_screenshot` を呼ぶ。戻り値は保存したファイルのパス。

| 項目 | 内容 |
|---|---|
| 保存先の初期値 | 実行ファイルのあるフォルダーの `screenshot/`（`default_screenshot_directory`） |
| ファイル名の初期値 | `kancolle_{timestamp}.png` |
| 置換子 | `{timestamp}` = `%Y%m%d_%H%M%S_%3f`、`{date}` = `%Y%m%d`、`{time}` = `%H%M%S`（ローカル時刻） |
| 検証 | フォルダー・ファイル名とも空は不可。ファイル名に制御文字と `<>:"/\|?*` は不可。`.`・`..` は不可。`.png` で終わらなければ付ける。相対フォルダーは実行ファイルのフォルダー基準 |
| 同名があるとき | `_1`〜`_9999` を付ける |
| 設定の保存先 | `local/screenshot_settings.json` |
| 設定の画面 | 管理ウィンドウ「設定」タブの「スクリーンショット」（`src/components/settings/SettingsTab.tsx`）。`get_screenshot_settings` / `set_screenshot_settings` / `get_default_screenshot_settings` / `choose_screenshot_directory`（フォルダー選択ダイアログ） |

取得方法:

- **Windows**（`capture_game_image`）: `PrintWindow(hwnd, PW_RENDERFULLCONTENT)` でウィンドウ全体を取り、クライアント領域の下端に接する「幅 × 720 / 1200」の高さの矩形を切り抜く。対象は `game` の HWND だけなので、別ウィンドウの重ね表示は写らない。`game-overlay`（ミニマップ）が写るかは未確認。
- **macOS**: `/usr/sbin/screencapture -x -o -l <windowNumber> <path>` で保存した画像を読み直し、下端から同じ比率で切り抜いて上書きする。

Windows の `capture_selector_image`（認識用）は同じ画像を使う。最小化・非表示のとき、600x360 未満のとき、縦横比が 5:3 から 0.01 を超えて外れるときはエラーにし、1200x720 に縮尺を合わせて返す。

## 8. ブラウザデータの削除（`commands/cache.rs`）

設定タブの「データクリア」から呼ぶ。

| コマンド（設定タブの表記） | Windows | macOS |
|---|---|---|
| `clear_browser_cache`（ブラウザキャッシュ） | `game-content` があれば `clear_all_browsing_data()`。無ければ `EBWebView/` 配下のキャッシュ 8 フォルダーを削除 | `game-content` があれば同じ。無ければ `~/Library/Caches/{kancolle-browser, com.eo.kancolle-browser}/WebKit/` を削除 |
| `clear_cookies`（Cookie） | `dmm_cookies.json` を削除 | 同じ |
| `reset_browser_data`（ブラウザデータ全削除） | `game` があるとエラー「ゲーム画面を閉じてから実行してください」。無ければ `local/game-webview/EBWebView/` と `dmm_cookies.json` を削除 | `clear_all_browsing_data()` → `game` を close → `~/Library/{Caches, WebKit, HTTPStorages}/{kancolle-browser, com.eo.kancolle-browser}/` と `dmm_cookies.json` を削除 |

- アプリの実行中は `game` が常に存在するので、`clear_browser_cache` は常に `clear_all_browsing_data()` の経路になる。この API が Cookie まで消すかは未確認。
- `reset_browser_data` は、Windows では常にエラーになり、macOS では `game` を閉じることでアプリが終了する（[windows.md](windows.md) 9 節）。

## 9. Windows 専用の機能

- **Edge としての識別**（`BrowserIdentity`）: `tauri::webview_version()` の版から User-Agent・`brands`・`fullVersionList` を作り、CDP `Emulation.setUserAgentOverride` で HTTP ヘッダーの Client Hints も上書きする。版が取れないときは `132.0.0.0`。詳細は [../KNOWLEDGE/dmm-connection.md](../KNOWLEDGE/dmm-connection.md)。
- **CDP 診断**（`game_window/webview_diagnostics.rs`）: `Runtime`・`Log`・`Network`・`Page` を有効にし、例外・コンソール・リクエスト・応答・読み込み失敗・フレーム遷移・ダイアログのイベントを要約して `webview_cdp` のログに出す。読み取りのみで、ページに JavaScript を評価しない。デバッグビルドに限定する条件は無い。
- **マウスフック**（`mouse_hook.rs`）: `WH_MOUSE_LL` で `game` 上の左クリックとホイールを受動的に監視し、画面の推定と操作記録に使う。入力は生成しない。
- **認識**: `ship_selector::start`・`equipment_bonus::start`。
- **重ね表示の再表示**: `fleet-status` は入力フックが HWND を直接隠すため、`ShowWindowAsync(SW_SHOWNOACTIVATE)` で戻す（[overlay.md](overlay.md) 6 節）。

## 10. 依存（`src-tauri/Cargo.toml`）

| 対象 | クレート |
|---|---|
| 共通 | `tauri 2`（features: `tray-icon`・`macos-proxy`・`macos-private-api`・`unstable`）、`tauri-plugin-dialog`、`tauri-plugin-opener`、`hudsucker`（パッケージ名 `ideamans-hudsucker` 0.25、features: `rcgen-ca`・`rustls-client`） |
| macOS | `objc2 0.6`、`objc2-foundation 0.3`（`NSValue`） |
| Windows | `webview2-com 0.38`、`windows-core 0.61`、`windows-sys 0.61` |

## 11. 既知の制約

- **Windows のウィンドウ生成は `async fn` で行う**。メインスレッドを塞ぐとデッドロックや白画面になる（`CAUTION.md`）。`open_game_window` は `async`。
- **`--proxy-server` を含まない `additional_browser_args` は禁止**。プロキシが無効になり API の傍受が止まる（`CLAUDE.md` の禁止事項）。スクロールバーの消去などの見た目は CSS で行う。
- **プロキシのポート固定**（4 節）。19080 が使用中だと別のポートになり、macOS では Cookie・セッションが失われる。
- **macOS のタイトルバー**: 内側サイズにタイトルバー 28px が含まれる（旧資料は tauri-apps/tauri#6333 を出典としている。今回は未確認）。`MACOS_TITLEBAR_HEIGHT` がウィンドウサイズと遠征・演習通知の位置の計算に入る。
- **ウィンドウを手で縦に広げた場合**: スクリーンショットとクリック座標はゲームを下端基準で探すため、位置がずれる（[windows.md](windows.md) 4.2 節）。
- **ページ遷移で `localStorage` は引き継がれない**（オリジンごと）。ミュートなどの状態は Rust 側に持ち、注入スクリプトが `invoke` で取り直す（`CAUTION.md`）。ズームだけは `localStorage` の `kc-game-zoom` に保存している。
- **macOS の実機確認は今回行っていない**。この資料の macOS の記述はコードから読み取ったもの。

## 12. `cfg(target_os)` の使用箇所

| ファイル | 用途 |
|---|---|
| `game_window/platform.rs`・`windows.rs`・`macos.rs` | 1 節の OS 別実装 |
| `game_window/mod.rs` | `webview_diagnostics`、`browser_cookies`、`capture_selector_image`、`current_browser_identity`（Windows） |
| `ca.rs` | CA の確認・登録 |
| `cookie.rs` | 保存方法の切り替え、Windows の復元引数、macOS のネイティブ復元 |
| `commands/cache.rs` | ブラウザデータ・キャッシュの削除 |
| `api/formation.rs`・`nozaki_timer.rs` | 重ね表示の macOS 位置補正、Windows の `SW_SHOWNOACTIVATE` |
| `mouse_hook.rs`・`ship_selector.rs`・`equipment_bonus.rs` | Windows 専用の入力監視と認識 |
| `lib.rs` | CA 確認ダイアログ（Windows / macOS のみ） |
