# 依存とコマンド

最終照合: 2026-12-28 / v0.6.0

## Rust（`src-tauri/Cargo.toml`）

| クレート | 用途 |
|---|---|
| `tauri` 2（`tray-icon` `macos-proxy` `macos-private-api` `unstable`） | アプリ基盤。`unstable` は 1 窓に複数 WebView |
| `tauri-build` 2（build） | `build.rs` |
| `tauri-plugin-opener` / `-dialog` | 外部リンク / ダイアログ・保存先選択 |
| `serde` `serde_json` `serde_urlencoded` | JSON とフォーム本文 |
| `tokio` | 非同期ランタイム |
| `ideamans-hudsucker`（`hudsucker` として） | MITM プロキシ |
| `rustls` `hyper-rustls` `hyper-util` `hyper` `http` `http-body-util` | TLS と HTTP |
| `url` | URL の解析 |
| `dirs` | OS の標準ディレクトリ |
| `chrono` | 日時 |
| `flate2` `brotli` | 応答・キャッシュの展開 |
| `log` | ログ出力の窓口 |
| `env_logger` | 宣言のみ。`src/` から参照なし |
| `google-drive3` `yup-oauth2` `mime` `open` `md-5` | Drive 同期（API、OAuth、MIME、ブラウザ起動、差分判定） |
| `sha1` | CA 証明書の指紋 |
| `base64` | data URI、PEM の復号 |
| `image`（png） | 画面照合と撮影画像 |
| macOS: `objc2` `objc2-foundation` | WKWebView の操作（`objc2-foundation` は `src/` に直接参照なし） |
| Windows: `webview2-com` `windows-core` `windows-sys` | WebView2 と Win32 |

## npm（`package.json`）

| パッケージ | 用途 |
|---|---|
| `react` `react-dom` | UI |
| `@tauri-apps/api` | コマンド呼び出しとイベント |
| `@tauri-apps/plugin-opener` | 外部リンク |
| `lz-string` | 艦隊データの圧縮・展開（`utils/ownedFormation.ts`） |
| 開発: `@tauri-apps/cli` `vite` `@vitejs/plugin-react` `typescript` `vitest` `@types/react*` | 起動・ビルド・型検査・テスト |

## コマンド

| 目的 | コマンド | 内容 |
|---|---|---|
| 開発起動 | `npm run tauri dev` | Vite（1420 固定）と Rust を起動 |
| 配布ビルド | `npm run tauri build` | `npm run build` の後に Tauri でバンドル |
| フロントのみ | `npm run dev` / `build` / `preview` | `build` は `tsc && vite build` |
| テスト一式 | `npm test` | `vitest run` → `cargo check` → `cargo test` |
| 改修データ | `npm run audit:improvements` / `sync:improvements` / `report:improvement-cost-diff` | 明石工廠データの監査・取込・差分 |

- 版は `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` の 3 か所（現在 0.6.0）。
- リリースは `v*` タグの push（`.github/workflows/release.yml`、Node 22、macOS universal と Windows）。
- 1420 が使用中なら、そのプロセスを `taskkill` する。起動中のアプリを再起動させる操作は先に利用者へ確認する。
