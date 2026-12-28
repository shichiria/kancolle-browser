# テスト構成

最終照合: 2026-12-28 / v0.6.0

自動テストは「保存済みの API 応答と純粋な判定ロジック」を対象にする。ゲームの操作は自動化しない。実ゲーム・WebView 描画・プロキシ通信・OS フック・Google Drive の実接続は自動テストの対象外で、手動確認する。

本書の件数は v0.6.0 のソースを静的に数えた値である（数え方は 2 章）。2026-12-28 の実行結果は [usability.md](usability.md) の「結果」にある。

## 1. 実行方法

| コマンド | 内容 |
|---|---|
| `npm test` | `vitest run && cd src-tauri && cargo check && cargo test`（`package.json`） |
| `npx vitest run` | フロントエンドのみ。対象は `src/**/*.test.ts`（`vitest.config.ts`。`REF/` と `node_modules/` は除外） |
| `npx tsc --noEmit` | 型チェック（`npm run build` は `tsc && vite build`） |
| `cd src-tauri && cargo test` | Rust のみ。`cargo test api::tests` のようにモジュール指定可 |
| `node --test scripts/offline/akashi-bonus.test.mjs` | 装備ボーナス表コンパイラのテスト（`node:test`） |
| `node scripts/offline/verify-*.mjs` | オフライン検証スクリプト（5 章） |

CI（`.github/workflows/release.yml`）はリリースビルドだけで、テストは実行しない。

## 2. 件数の数え方

- Rust: `src-tauri/src` 以下の `#[test]` と `#[tokio::test]` の出現数。`grep -rh "#\[test\]\|#\[tokio::test\]" src-tauri/src --include=*.rs | wc -l`
- Vitest: `src/**/*.test.ts` の行頭 `it(` / `test(` の出現数。
- どちらも静的な数で、`cfg` で無効になるテスト（Windows 専用など）や `it.each` の展開は反映しない。実行時の件数とは一致しない場合がある。

| 対象 | 件数 |
|---|---|
| Rust | 351 |
| Vitest | 96 |
| `node:test`（`akashi-bonus.test.mjs`） | 6 |

`src-tauri/tests/` には `fixtures/` だけがあり、結合テスト用の `.rs` は無い。Rust のテストはすべて `src/` 内のユニットテストである。

## 3. Rust テストの配置

| ファイル | 件数 | 対象 |
|---|---|---|
| `api/tests.rs` | 84 | フィクスチャからの DTO 変換、状態更新、出撃シーケンス（7-2 / 7-5 のゲージ、複数戦闘）、`get_material`、`extract_senka_from_clearitemget` |
| `ui_event/tests.rs` | 63 | 画面座標 → UI イベントの対応 |
| `game_window/tests.rs` | 14 | ブラウザ識別、ウィンドウサイズとズーム、ポップアップ URL 判定 |
| `ship_selector.rs` | 13 | 艦選択画面の認識 |
| `map_layout.rs` | 12 | マップ配置の生成 |
| `mouse_hook.rs` | 12 | クリック追跡・画面遷移 |
| `api/formation.rs` | 11 | 陣形記憶・ヒント位置 |
| `nozaki_timer.rs` | 11 | Cond・給糧・泊地修理タイマー |
| `sortie_quest/tests.rs` | 10 | 出撃任務・推奨編成 |
| `cookie.rs` | 9 | DMM Cookie の抽出・復元パラメータ |
| `equipment_bonus.rs` | 8 | 装備ボーナス表示 |
| `api/screen.rs` | 7 | API からの画面推定、艦隊タブの引き継ぎ |
| `api/battle/tests.rs` | 13 | 退避艦の解決、大破の判定（退避・第2旗艦・ダメコン・連合艦隊）、ゲージ暫定値 |
| `battle_log/parser/tests.rs` | 7 | 戦闘後の HP（随伴艦・航空戦 2 回目・ダメコン）。うち 2 件は実記録との照合で `--ignored` |
| `window_layout.rs` | 5 | 窓の復元（画面外・最小化・倍率の違うモニター） |
| `minimap_window.rs` | 4 | 初期位置がボタンと数字を隠さないこと、範囲の制限、旧設定の引き継ぎ |
| `window_toggle.rs` | 4 | 開く・前に出す・閉じるの判断、前回のタブ |
| `api/battle_info.rs` / `ca.rs` / `game_window/webview_diagnostics.rs` / `improvement/mod.rs` / `practice_alert.rs` / `senka/tests.rs` | 各 5 | 各モジュールの判定 |
| `equipment_bonus_tests.rs` / `equipment_selector.rs` | 各 4 | 装備ボーナス規則、装備選択の並び |
| `expedition/mod.rs` / `game_window/screenshot.rs` | 各 3 | 遠征判定、スクリーンショット設定 |
| `api/parse.rs` / `battle_log/mod.rs` / `battle_log/raw.rs` / `diagnostics.rs` | 各 2 | mapinfo・難易度選択のパース、ログ |
| `api/fleet.rs` | 2 | 遠征情報の引き継ぎ、帰投時刻の反映 |
| `api/dispatch.rs` / `api/dto/battle.rs` / `control_bar.rs` / `overlay.rs` / `commands.rs` / `events.rs` / `log_io.rs` / `proxy/mod.rs` / `sensitive.rs` / `settings.rs` | 各 1 | 改修時の在庫更新、煙幕種別、遠征情報の引き継ぎ、編成共有 URL の検証、イベント名の同期、flush、ポートのフォールバック、秘匿キー、設定既定値 |

テストの無い基盤モジュール: `lib.rs`（起動手順）、`api/mod.rs`（`ApiDispatcher`）、`api/port.rs` と `api/ship.rs`（`api/tests.rs` から間接的に検証）、`api/quest.rs`、`api/air_corps.rs`、`api/minimap.rs`、`action_log.rs`（`log_io` のテストから間接的に使用）、`migration.rs`、`window_toggle.rs`、`overlay.rs`、`commands/cache.rs`、`drive_sync/`、`battle_log/parser.rs` と `storage.rs`、`quest_progress/`。

### 環境に依存するテスト

- `ship_selector.rs` のテストには、リポジトリ外のファイル（`.offline-client/` 以下、`%LOCALAPPDATA%/com.eo.kancolle-browser/local` 以下のテンプレートや保存済みスクリーンショット）を読むものがある。それらが無い環境での挙動（スキップか失敗か）は未確認。
- `events.rs` のテストは `CLICK_SCREENSHOT` を参照するが、この定数は `#[cfg(debug_assertions)]` 付きで定義されている。
- 一時ディレクトリ（`std::env::temp_dir()`）に書くテスト: `log_io`、`battle_log/raw.rs`、`battle_log/mod.rs`。

## 4. フロントエンドのテスト

| ファイル | 件数 | 対象 |
|---|---|---|
| `src/utils/format.test.ts` | 25 | 時間・数値の表示変換 |
| `src/utils/color.test.ts` | 20 | HP・Cond の色 |
| `src/components/event/EventTab.test.ts` | 10 | イベント編成データの適用 |
| `src/utils/mapLayout.test.ts` | 9 | マップ配置 |
| `src/utils/ownedFormation.test.ts` | 9 | 所持装備への編成の当てはめ |
| `src/utils/typeGroups.test.ts` | 8 | 絞り込みボタンのまとめ方 |
| `src/utils/text.test.ts` | 4 | 名前検索 |
| `src/hooks/hooks.test.ts` | 5 | 管理タブと UI 倍率の値の検査 |
| `src/utils/gameClientOrdering.test.ts` | 4 | ゲームクライアントと同じ並び順 |
| `src/components/improvement/ImprovementTab.test.ts` | 2 | 改修表示ロジック |

React コンポーネントの描画、Tauri イベントの購読・解除、invoke の呼び出し回数を確認するテストは無い。`src/diagnostics.ts`（ログ転送・秘匿）のテストも無い。

## 5. scripts の検証スクリプト

`scripts/offline/` はゲームクライアントを隔離環境で解析・再生するためのツール群で、その中に検証用のスクリプトがある。いずれも `npm test` には含まれず、手で実行する。

| スクリプト | 方式 | 確認内容 | 前提 |
|---|---|---|---|
| `akashi-bonus.test.mjs` | `node:test` | 装備ボーナス表のコンパイル（`akashi-bonus.mjs::compilePage`） | なし |
| `verify-cond-overlay.mjs` | `node:assert` + `node:vm` | 本番のオーバーレイ用スクリプトを最小 DOM で実行して Cond 表示を検証 | 未確認（読み込むファイルは冒頭 14 行より後で指定） |
| `verify-overlay-continuity.mjs` | 同上 | オーバーレイ表示の連続性 | 同上 |
| `verify-ordering.mjs` | 同上 | `src/utils/gameClientOrdering.ts` をゲームクライアントの元モジュールと突き合わせる | `.offline-client/decoder-bootstrap.js`、`.offline-client/original-modules.json` |
| `verify-server.mjs` | `node:assert` + 子プロセス | `scripts/offline/server.mjs` をポート 19481 で起動し、応答ヘッダ（CSP など）を検証 | `server.mjs` が配信する素材 |

`scripts/` 直下のデータ整備スクリプト（`audit-akashi-improvements.mjs`、`sync-improvements-from-akashi.mjs`、`report-improvement-cost-diff.mjs` など）は検証ではなくデータ生成・監査用。一覧は [../CODEMAPS/architecture.md](../CODEMAPS/architecture.md)。

### 画面の検査（`scripts/ui-check/`）

DMM につながない隔離起動で実際のアプリを動かし、記録済みの API 応答と画面を再生して検査する。ゲームへの入力は送らない。使い方と検査の一覧は `scripts/ui-check/README.md`。

## 6. フィクスチャ

```
src-tauri/tests/fixtures/
├── samples/       エンドポイント単位の応答（75 ファイル）
└── sequences/     順序を持つ API 列
    ├── sortie_7-2_gauge1/   _meta.json と mapinfo.json のみ（出撃データなし）
    ├── sortie_7-2_gauge2/   map_start 〜 port（15 ファイル）+ mapinfo.json
    ├── sortie_7-5_gauge1/, sortie_7-5_gauge2/, sortie_7-5_gauge3/
    └── sortie_multi_battle/
```

- 形式: `{ "endpoint", "request_body", "response_body" }`。raw API ログ（[diagnostics.md](./diagnostics.md) 5 章）から必要なキーだけ残したもの。
- 追加手順: raw API 保存を必要な間だけ ON にして再現 → `sync/raw_api/` から対象を選ぶ → 秘密値と個人情報（`api_token`、会員 ID、提督名、コメントなど）を除去 → `samples/` か、時系列順に番号を付けて `sequences/` へ → パース結果・状態更新・最終状態を検証するテストを足す。秘匿対象キーの基準は `src/sensitive-keys.json`。
- API を追加するときは、パース成功だけでなく `GameStateInner` の更新結果と後続 API との整合まで検証する。

## 7. 手動確認が必要な範囲

- Windows WebView2 / macOS WKWebView でのログインと Cookie 保持
- CA 証明書の導入とプロキシ起動、ポート 19080 が使用中のときのフォールバック
- ゲームのズームごとのクリック座標、cond・★ の位置（ミニマップと陣形の枠は `scripts/ui-check` で検査する）
- スクリーンショット保存先と OS ダイアログ
- Google OAuth、初回同期、競合解決、ログアウト
- イベント海域での陣形・基地航空隊・ゲージ表示

## 8. 未整備の範囲

- プロキシで受けた応答が raw 保存・状態反映・emit まで通ることを確認する結合テストは無い。`ApiDispatcher` の FIFO 動作を直接検証するテストも無い（旧資料は「FIFO 搬送は単体テスト済み」としていたが、現行ソースに該当するテストは見つからない）。
- `process_port` 以降の emit 内容（イベント名・ペイロード）を検証するテストは無い。`AppHandle` を必要とする処理はテストから呼べない構造になっている。
- Drive 同期、データディレクトリ移行（`migration.rs`）のテストは無い。
- カバレッジは計測していない。
