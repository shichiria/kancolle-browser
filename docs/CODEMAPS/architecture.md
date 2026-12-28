# リポジトリ地図

最終照合: 2026-12-28 / v0.6.0

Tauri v2 アプリ。Rust がゲーム通信を読み取り、React が表示する。構成の説明は [../SPEC/architecture.md](../SPEC/architecture.md)。

```
src-tauri/            バックエンド（→ backend.md）
  src/                Rust。api/ battle_log/ game_window/ drive_sync/ quest_progress/ senka/ proxy/ ほか
  data/               静的データ: 任務条件・遠征・改修・海域おすすめ（JSON）
  capabilities/       Tauri の権限定義
  tests/fixtures/     API 応答のサンプルと連続シナリオ
  icons/
src/                  React フロントエンド（全 Tauri ウィンドウ共通のバンドル）
  App.tsx             ウィンドウ label で画面を切り替え、イベントを受ける
  components/         homeport kantai battle quests improvement ships equips event
                      overlay-settings settings debug common
  hooks/              管理タブと UI 倍率の共有
  types/  utils/      型と純粋関数（*.test.ts は Vitest）
  data/               イベント編成・kc-web 参照データ・edges.json
public/               重ね表示の素の HTML（ミニマップ・陣形・戦闘情報・大破警告・タイマー）、edges.json
scripts/              データ更新・監査（任務、改修、kc-web 参照、イベント装備）
  offline/            分離したオフラインクライアントからの表生成と検証
  ui-check/           DMM につながない隔離起動で画面を検査・撮影する道具
docs/SPEC/            設計（索引は SPEC.md）
docs/KNOWLEDGE/       ゲーム仕様・ドメイン知識
docs/CODEMAPS/        この地図
.github/workflows/    release.yml（v* タグで Draft リリース）
hooks/ skills/ references/ .claude/   開発支援ツールの設定と資料（アプリには含まれない）
```

追跡対象外の主なもの: `REF/`（参照用の外部リポジトリ）、`node_modules/`、`dist/`、`src-tauri/target/`、`LOG/`、`screenshot/`。

## 実行時データ

`%LOCALAPPDATA%\com.eo.kancolle-browser\`（Windows）。`sync/` は Google Drive 同期対象（出撃記録、全ログ、戦果、任務進捗など）、`local/` は端末固有（設定、Cookie、キャッシュ、ログ、WebView プロファイル）。

## どこを見るか

| 知りたいこと | 入口 |
|---|---|
| API の受信から画面まで | `proxy/mod.rs` → `api/mod.rs` → `api/parse.rs` → `api/dispatch.rs` |
| 起動手順とコマンド登録 | `src-tauri/src/lib.rs` |
| Rust と TS で共有するイベント名 | `src-tauri/src/events.rs`、`src/constants.ts` |
| 画面とコンポーネント | [frontend.md](./frontend.md) |
| 依存とコマンド | [dependencies.md](./dependencies.md) |
