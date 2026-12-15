<!-- AUTO-GENERATED from source code -->

# プラットフォーム基本設計

KanColle Browser における macOS / Windows のプラットフォーム差異を整理する。

---

## 1. アーキテクチャ概要

### macOS

```
┌───────────────┐     ┌──────────────────────────┐     ┌─────────────────┐
│ WKWebView     │     │ hudsucker MITM Proxy      │     │ KanColle Server │
│ (game-content)│────▶│ 127.0.0.1:19080           │────▶│ HTTPS (443)     │
│ proxy_url()   │     │ CA証明書で TLS 終端        │     │                 │
└───────────────┘     └──────────────────────────┘     └─────────────────┘
```

- WebView エンジン: **WKWebView** (macOS 14+ 必須)
- API 傍受方式: **hudsucker MITM プロキシ** (ポート 19080 固定)
- Tauri feature: `macos-proxy`, `macos-private-api`

### Windows

```
┌───────────────┐     ┌──────────────────────────┐     ┌─────────────────┐
│ WebView2      │     │ hudsucker MITM Proxy      │     │ KanColle Server │
│ (game-content)│────▶│ 127.0.0.1:19080           │────▶│ HTTPS (443)     │
│ proxy_url()   │     │ CA証明書で TLS 終端        │     │                 │
└───────────────┘     └──────────────────────────┘     └─────────────────┘
```

- WebView エンジン: **WebView2** (Chromium ベース)
- API 傍受方式: **hudsucker MITM プロキシ** (macOS と同一)
- ネイティブ API: `webview2-com 0.38`, `windows-core 0.61`

> 両プラットフォームとも hudsucker プロキシ経由で API を傍受する共通設計。差異は WebView エンジン固有の API やデータ永続化方式にある。

---

## 2. プラットフォーム差異比較表

| 項目 | macOS | Windows |
|------|-------|---------|
| WebView エンジン | WKWebView | WebView2 (Chromium) |
| プロキシ | hudsucker (ポート 19080) | hudsucker (ポート 19080) |
| CA 証明書確認 (SHA-1指紋で照合) | `security find-certificate -a -Z -c` | `certutil -verifystore Root <指紋>` |
| CA 証明書インストール | `security import` + `add-trusted-cert` (2段階) | `certutil -addstore Root` (PowerShell UAC 昇格) |
| CA インストール認証 | macOS パスワードダイアログ | UAC 昇格ダイアログ |
| データ永続化 | `data_store_identifier` (WKWebsiteDataStore) | `data_directory` (ファイルベース) |
| ミュート API | `objc2` で `_setPageMuted:` (Private API) | `webview2-com` で `ICoreWebView2_8::SetIsMuted` |
| ブラウザデータリセット | `clear_all_browsing_data()` + ファイル削除 | ゲーム画面を閉じてからファイル削除 |
| タイトルバー高さ | 28px (inner_size に含まれる) | 0px (inner_size に含まれない) |
| ブラウザキャッシュ場所 | `~/Library/Caches/<app>/WebKit/` | `local/game-webview/EBWebView/Default/Cache` 等 |
| 陣形ヒント座標補正 | `dx += 6*scale`, `dy += 30*scale` | 補正なし |
| DOM 初期化 | 即時注入可能 | `MutationObserver` で DOM 出現を待機 |
| プロキシバイパス | なし (全通信が hudsucker 経由) | DMM 系ドメインをバイパス (`--proxy-bypass-list`, ログインループ回避) |
| Cookie 復元 | ネイティブ `set_cookie` (WKHTTPCookieStore) | 期限付きは `data_directory` プロファイルが保持。セッション Cookie だけ CDP `Network.setCookie` で復元 |
| platform 固有依存 | `objc2 0.6`, `objc2-foundation 0.3` | `webview2-com 0.38`, `windows-core 0.61` |

---

## 3. CA 証明書管理 (`ca.rs`)

### 3.1 証明書の生成と永続化

両プラットフォーム共通。起動時に `load_or_generate_ca()` が呼ばれ、PEM ファイルが存在すればロード、なければ新規生成する。

- 保存先: `{local_data_dir}/kancolle-browser/`
  - `ca.key.pem` — 秘密鍵
  - `ca.cert.pem` — 証明書 (CN: "KanColle Browser CA")

### 3.2 証明書の確認 (`is_ca_installed`)

| プラットフォーム | コマンド |
|----------------|---------|
| macOS | `security find-certificate -a -Z -c "KanColle Browser CA"` の `SHA-1 hash:` 行 |
| Windows | `certutil -verifystore Root <SHA-1指紋>` |

`ca.cert.pem` の SHA-1 指紋を求め、信頼ストアにその証明書自体があるかを調べる。名前では照合しない。
データフォルダーを作り直すと認証局が再生成され、同名の古い証明書だけが信頼ストアに残る。
名前で照合するとこの状態を登録済みと誤り、ゲームは `ERR_CERT_AUTHORITY_INVALID` で真っ白になる (2026-12-13 に発生、修正)。
`ca.cert.pem` を読めない場合は未登録として扱う。古い同名の証明書は削除しない。

### 3.3 証明書のインストール (`install_ca_cert`)

#### macOS (2段階)

1. **Keychain にインポート**: `security import <pem> -k <login.keychain-db> -t cert`
2. **SSL 信頼設定**: `security add-trusted-cert -d -r trustRoot -k <login.keychain-db> <pem>`
   - macOS のパスワードダイアログが表示される (ユーザー操作必須)

#### Windows

1. **PowerShell UAC 昇格**: `Start-Process -FilePath certutil.exe -ArgumentList '-addstore','Root','<pem>' -Verb RunAs -Wait`
   - UAC ダイアログが表示される (ユーザー操作必須)
   - `CREATE_NO_WINDOW` フラグでコンソールウィンドウを非表示

---

## 4. ゲームウィンドウ管理 (`game_window/`)

### 4.1 ウィンドウサイズ計算

```
ウィンドウ高さ = GAME_HEIGHT (720) + CONTROL_BAR_HEIGHT (28) + MACOS_TITLEBAR_HEIGHT
```

| 定数 | macOS | Windows |
|------|-------|---------|
| `MACOS_TITLEBAR_HEIGHT` | 28.0 | 0.0 |

macOS では `tao/tauri` が `inner_size` にタイトルバーを含むため (tauri-apps/tauri#6333)、28px の補正が必要。

### 4.2 データ永続化方式

#### macOS: `data_store_identifier`

```rust
const GAME_DATA_STORE_ID: [u8; 16] = [...]; // "kancolle-browser" のバイト列
game_wv_builder = game_wv_builder.data_store_identifier(GAME_DATA_STORE_ID);
```

- `WKWebsiteDataStore` の固定 UUID で Cookie/セッション/キャッシュをネイティブ永続化
- macOS 14+ が必須

#### Windows: `data_directory`

```rust
let data_dir = app.path().app_local_data_dir()?.join("local").join("game-webview");
game_wv_builder = game_wv_builder.data_directory(data_dir);
```

- ファイルベースの WebView2 プロファイル (`EBWebView/` ディレクトリ)

### 4.3 ミュート制御 (`toggle_game_mute`)

#### macOS

```rust
use objc2::msg_send;
let _: () = msg_send![wk, _setPageMuted: muted_state]; // Private API
```

- `_WKMediaAudioMuted = 1 << 0` で WKWebView 全体をミュート
- `macOSPrivateApi: true` が `tauri.conf.json` で必要

#### Windows

```rust
use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
core8.SetIsMuted(muted);
```

- `ICoreWebView2_8` インターフェースの公式 API

---

## 5. Cookie 管理 (`cookie.rs`)

### 保存（両プラットフォーム共通）

`save_game_cookies` / `ExitRequested` ハンドラは `cookie::collect_dmm_cookies` を使用:

1. **全 Cookie を列挙**し、DMM ドメイン（`dmm.com` / `dmm.co.jp`）の後方一致フィルタで抽出
   - macOS: `cookies()`
   - Windows: CDP `Network.getAllCookies`（`game_window::browser_cookies`）。取得に失敗した回は保存せず、前回のファイルを残す。応答は全 Cookie の値を含むため、ログにもエラー文字列にも入れない
2. `local/dmm_cookies.json` に永続化（`name`/`value`/`domain`/`path`/`http_only`/`secure`。Windows はさらに `session`/`host_only`/`same_site`）

> **Windows で `cookies()` を使わない理由**: `cookie` クレートの `domain()` は先頭のドットを落とすため、「そのホスト限定」か「サブドメイン共有」かが保存データから分からなくなる。期限の有無（セッション Cookie かどうか）と合わせて CDP の値をそのまま保存する。

> **`cookies_for_url()` を使わない理由**: wry 0.54 の WKWebView 実装はドメインを**完全一致**でフィルタするため、`.dmm.com` スコープのログインセッション Cookie が `www.dmm.com` 等の URL 照会から漏れる（macOS 自動ログイン不能の根本原因だった）。

### 復元（プラットフォーム別）

| OS | 方式 |
|----|------|
| Windows | 期限付き Cookie は WebView2 の `data_directory` プロファイルが保持する。期限のないセッション Cookie は WebView2 が起動時に削除するため、`prepare_navigation` が DMM への最初の遷移前に CDP `Network.setCookie` で戻す（下記） |
| macOS | WKWebView はセッション Cookie を再起動間で保持せず、`document.cookie` 注入は `about:blank`（不透明オリジン）では無効・クロスドメイン/httpOnly 不可。そのため `restore_cookies_native` が **ネイティブ `set_cookie`（WKHTTPCookieStore）** で保存 Cookie を +365日期限に書き換えて DMM 遷移前に注入する |

### Windows のセッション Cookie 復元（2026-12-15、v0.5.8）

**症状**: 起動のたびに `play.games.dmm.com` から `accounts.dmm.com/service/login/password` へ飛ばされ、ログイン操作が必要だった（2026-12-13 の 9 回の起動すべて）。

**原因**: DMM のログイン状態は `INT_SESID`・`INT_SESID_SECURE`・`login_session_id` など期限のない Cookie が持つ。Chromium は前回のセッションを復元する設定でない限り、起動時にこれらを削除する。プロファイルの Cookie 台帳（`EBWebView/Default/Network/Cookies`）で、`secid`・`login_secure_id` は約1年の期限付き、上記は期限なしであることを確認した。「`data_directory` がセッション Cookie を再起動間で保持する」という従来の記載は誤り。

**復元の条件**（`cookie::session_cookie_cdp_params`）:

- 対象は保存時に `session: true` だった Cookie だけ。期限付きの Cookie はプロファイルに残っているので書き換えない
- 期限は付けない（復元後もセッション Cookie）。値は保存時のまま
- `host_only: true` は CDP の `url` 指定、それ以外は先頭ドット付きの `domain` 指定で、DMM が付けた適用範囲を保つ
- `SameSite` は保存値をそのまま渡す。`None` は `secure` のときだけ
- `session`/`host_only` を持たない保存データ（旧版、`cookies()` 経由）は復元しない
- 実行は起動後、DMM への最初の遷移の前に1回だけ。5秒で打ち切る
- Cookie の値はログへ出さない（名前と件数だけ）

**過去の失敗との違い**: 以前の `document.cookie` 注入は、全 Cookie を +365日の期限付きで書き直していた。失効した認証値が残り続け、全ページで実行した版ではログイン直後の新しい Cookie も上書きして、ログインループと 401 を起こした。今回は期限を延ばさず、遷移前の1回に限り、プロファイルに残っている Cookie には触れない。サーバー側でセッションが切れていれば DMM がログインページへ送り、ログイン後の値で保存し直される。

**確認**: 実アプリで、ログイン済みの状態から再起動し、ログに `Restored 7/7 DMM session cookies`、続いてログインページを経由せず `api_start2` の読み込みまで進むことを確認した。アプリを強制終了した場合は終了時の保存が走らないため、最後に DMM ドメインへ遷移した時点の値で復元する。サーバー側でセッションが失効した後の挙動は実機で確認していない。

### プラットフォーム固有の注意点

| 問題 | 説明 |
|------|------|
| WebView2 SameSite 制約 | ネイティブ `set_cookie` API は `SameSite=None` のドット付きドメイン Cookie を拒否する（Windows の復元が CDP を使う理由） |
| macOS ポート固定 | WKWebView はポート変更でオリジン不一致と判定し Cookie が消失するため、19080 に固定 |
| アプリ終了時保存 | `RunEvent::ExitRequested` ハンドラで Cookie を同期保存 (async 不可のためブロッキング) |

---

## 6. オーバーレイ実装 (`overlay.rs`)

### 共通設計

マルチ WebView 構成:

| WebView | 用途 | 配置 |
|---------|------|------|
| `game-content` | ゲーム本体 | 下層 |
| `game-overlay` | ミニマップ/大破警告 | 上層 (透明) |
| `formation-hint-content` | 陣形ヒント | 別ウィンドウ (click-through) |
| `expedition-notify-content` | 遠征通知 | 別ウィンドウ (click-through) |

### プラットフォーム固有の差異

#### 陣形ヒント座標補正 (`api/formation.rs`)

```rust
#[cfg(target_os = "macos")]
{
    dx += (6.0 * scale) as i32;
    dy += (30.0 * scale) as i32;
}
```

macOS ではウィンドウ装飾と座標系の違いにより、ヒントウィンドウの位置を補正する必要がある。Windows では補正不要。

#### 通知ウィンドウ位置

`MACOS_TITLEBAR_HEIGHT` がオフセット計算に含まれるため、macOS ではコントロールバーの Y 座標が 28px 下がる:

```rust
let top_offset = MACOS_TITLEBAR_HEIGHT + CONTROL_BAR_HEIGHT + margin;
```

---

## 7. ブラウザデータリセット (`commands.rs`)

### macOS

1. ゲームウィンドウが開いていれば `clear_all_browsing_data()` API を使用
2. ゲームウィンドウを閉じる
3. ファイルシステムから削除:
   - `~/Library/Caches/<app>/` (HTTP キャッシュ)
   - `~/Library/WebKit/<app>/` (WKWebsiteDataStore)
   - `~/Library/HTTPStorages/<app>/` (Cookie/HTTP ストレージ)
4. 保存済み Cookie ファイル削除

対象アプリ名: `kancolle-browser`, `com.eo.kancolle-browser`

### Windows

1. **前提条件**: ゲーム画面が閉じていること (EBWebView ディレクトリがロックされるため)
2. `local/game-webview/EBWebView/` ディレクトリを削除
3. 保存済み Cookie ファイル削除

### ブラウザキャッシュのみ削除 (`clear_browser_cache`)

| macOS | Windows |
|-------|---------|
| `~/Library/Caches/<app>/WebKit/` | `EBWebView/Default/Cache`, `Code Cache`, `GPUCache`, `ShaderCache` 等 8 ディレクトリ |

---

## 8. Cargo.toml ターゲット依存

### 共通依存

```toml
tauri = { features = ["macos-proxy", "macos-private-api", "unstable"] }
hudsucker = { features = ["rcgen-ca", "rustls-client"] }
```

### macOS 固有

```toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.6"
objc2-foundation = { version = "0.3", features = ["NSValue"] }
```

- WKWebView のミュート制御 (`_setPageMuted:`)

### Windows 固有

```toml
[target.'cfg(target_os = "windows")'.dependencies]
webview2-com = "0.38"
windows-core = "0.61"
```

- WebView2 のミュート制御 (`ICoreWebView2_8::SetIsMuted`)
- `webview2-com 0.38` は PascalCase API、out-ptr 文字列方式

---

## 9. Tauri 設定 (`tauri.conf.json`)

```json
{
  "app": {
    "macOSPrivateApi": true,
    "security": { "csp": null }
  }
}
```

- `macOSPrivateApi: true` — WKWebView の `_setPageMuted:` 等の Private API 使用に必須
- `csp: null` — Content Security Policy 無効化 (ゲーム iframe の制約回避)

---

## 10. 初期化スクリプト (`game_init.js`)

### 共通処理

- CSS 注入: スクロールバー非表示、DMM UI 隠蔽、ゲームフレーム固定
- コントロールバー挿入: ズーム選択、ミュートボタン、陣形/大破/MAP 切替

### WebView2 互換対策

```javascript
// MutationObserver で DOM (head/documentElement) 出現を待機
function injectStyle() {
    var target = document.head || document.documentElement;
    if (!target) return false;
    // ...
}
if (!injectStyle()) {
    var obs = new MutationObserver(function(mutations, observer) {
        if (injectStyle()) observer.disconnect();
    });
    obs.observe(document, { childList: true, subtree: true });
}
```

WebView2 では `initialization_script` 実行時に DOM が未構築の場合があるため、`MutationObserver` でフォールバックする。WKWebView では通常この問題は発生しない。

---

## 11. 既知の制約・注意点

### WebView2 デッドロック (Windows)

> **CAUTION.md より**: ウィンドウ生成は必ず `async fn` で行うこと。メインスレッドブロック等によるデッドロック/白画面が発生する。

`with_webview()` を同期コマンド内で呼ぶとデッドロックする。setup ハンドラや async コンテキストから使用すること。

### `additional_browser_args` の使用条件

wry は `additional_browser_args` 指定時に `proxy_url` を**無視する**。使用する場合は必ず `--proxy-server` を自前で含めること。

現行実装 (Windows, `game_window/windows.rs`): `--proxy-server=http://127.0.0.1:{port}` に加え `--proxy-bypass-list=*.dmm.com;*.dmm-corp.com;*.dmm.co.jp;*.dmmgames.com;*.dmmapis.com` を指定。DMM ドメインをプロキシバイパスすることで WebView2 の DMM ログインループを回避し、`kancolle-server.com` は引き続き傍受する。macOS はバイパスなし（全通信が hudsucker 経由）。

`--proxy-server` を含めない `additional_browser_args` の使用は禁止（プロキシが無効化され API 傍受が停止する）。スクロールバー消去等の見た目調整は CSS で対応すること。

### macOS ポート固定の必要性

WKWebView はプロキシポート変更でオリジン不一致と判定し、Cookie やセッションが揮発する。19080 ポートへの固定が必須 (使用中の場合は OS 割当にフォールバック)。

### macOS タイトルバー高さ

`tao/tauri` が `inner_size` にタイトルバーを含む macOS 固有の挙動 (tauri-apps/tauri#6333) により、28px の補正定数が全座標計算に影響する。

### Cookie の SameSite 制約

WebView2 のネイティブ Cookie API は `SameSite=None` のドット付きドメイン Cookie を拒否する。セッション Cookie の復元は CDP `Network.setCookie` で行う（5節）。`document.cookie` 注入は使わない。

### Windows ブラウザデータ削除の制約

WebView2 の `EBWebView/` ディレクトリはプロセス起動中はロックされる。リセット操作はゲーム画面を閉じた状態でのみ実行可能。

---

## 12. `cfg(target_os)` 使用箇所一覧

| ファイル | 用途 |
|---------|------|
| `ca.rs` | CA 証明書の確認・インストール (security / certutil) |
| `game_window/{windows,macos}.rs` | タイトルバー高さ定数、データ永続化方式、ミュート API |
| `commands.rs` | ブラウザデータリセット、ブラウザキャッシュ削除 |
| `api/formation.rs` | 陣形ヒント座標の macOS 補正 |
| `Cargo.toml` | objc2 (macOS) / webview2-com (Windows) 依存 |
