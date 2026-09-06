<!-- Updated: 2026-09-05 -->
# Dependencies

## Rust

- Tauri 2 with tray, macOS proxy/private API and unstable window features.
- `ideamans-hudsucker` 0.25 with `rcgen-ca` and `rustls-client` for the local MITM proxy.
- Tokio, Hyper, hyper-util, http-body-util, rustls and URL for async networking.
- Serde/serde_json/serde_urlencoded for wire and storage formats.
- google-drive3 7 and yup-oauth2 12 for Drive sync.
- chrono, flate2, brotli, md-5, base64, image, dirs, open, mime, log and env_logger.
- tauri-plugin-opener 2 and tauri-plugin-dialog 2.
- Windows: webview2-com 0.38, windows-core/windows-sys 0.61.
- macOS: objc2 0.6 and objc2-foundation 0.3.

## Frontend

- Runtime: React/React DOM 19, Tauri API/opener 2 and lz-string 1.5.
- Tooling: TypeScript 5.8, Vite 7, Vitest 4, React plugin 4 and Tauri CLI 2.

Versions in `package.json` use compatible ranges; `package-lock.json` is authoritative for installed JavaScript versions.

## External services

- KanColle/DMM endpoints through the embedded WebView and local proxy.
- Google OAuth and Drive API when sync is enabled.
- `kc.noro6.net` and `noro6.github.io` for explicitly requested event-formation reference resolution.

## Audit snapshot

`npm audit` on 2026-09-05 reports zero vulnerabilities after a compatible lockfile update. Notable resolved tooling versions are Vite 7.3.6, esbuild 0.28.2 and Browserslist 4.28.9. See [code-review.md](../code-review.md) for the review history.
