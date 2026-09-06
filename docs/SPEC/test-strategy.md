# テスト戦略仕様書

<!-- Updated: 2026-09-05 -->

## 目的

保存済みのAPIフィクスチャと純粋な判定ロジックを使い、艦これのゲーム操作を自動化せずに状態変換、戦闘解析、任務進捗、画面認識の回帰を検出する。

## 現在の状態

- Rust: 262テスト成功
- Frontend: Vitest 66テスト成功
- `npm test`: Vitest、`cargo check`、`cargo test` を順に実行
- APIサンプルは `src-tauri/tests/fixtures/` にサニタイズして保存
- 実ゲーム、Tauri IPC、WebView描画、プロキシ通信、Google Drive実接続は自動テストの対象外

## テスト層

| 層 | 主な対象 | 現状 |
|---|---|---|
| Deserialization | APIレスポンス・リクエストからDTOへの変換 | 実装済み |
| Transformation | Ship/Fleet/Port、装備、基地航空隊への変換 | 実装済み |
| Domain logic | 遠征、任務、戦果、改修、陣形、Cond・支援タイマー | 実装済み |
| Sequence | 複数戦闘、ゲージ、撤退、連合艦隊などの状態遷移 | 部分実装 |
| UI event model | 1200×720座標から画面固有イベントへの変換 | 実装済み |
| Frontend logic | format/color、所有編成、イベント編成、改修 | 実装済み |
| Runtime integration | WebView、OSフック、プロキシ、Drive、実描画 | 手動確認 |

## Rustテストの配置

```text
src-tauri/src/
├─ api/tests.rs                 APIフィクスチャ、変換、出撃シーケンス
├─ api/battle/tests.rs          退避・大破警告・ゲージ
├─ ui_event/tests.rs            画面座標と実測クリック列
├─ sortie_quest/tests.rs        任務・推奨編成
├─ senka/tests.rs               戦果集計と永続化
├─ nozaki_timer.rs              Cond・給糧・泊地修理タイマー
├─ battle_log/*                 戦闘ログとraw API保存
├─ game_window/*                ブラウザ識別、画面、スクリーンショット
└─ 各モジュール内 tests         遠征、改修、設定、診断など
```

既知の不具合は、可能な限り再現入力を固定した回帰テストとして追加する。APIの追加時はパース成功だけでなく、`GameStateInner` の更新結果と後続APIとの整合性を検証する。

## Frontendテストの配置

- `src/utils/*.test.ts`: 表示変換、色、所有装備・編成ロジック
- `src/components/event/EventTab.test.ts`: イベント編成データの適用
- `src/components/improvement/ImprovementTab.test.ts`: 改修表示ロジック

React/Tauriのイベント登録そのものは現在テストしていない。IPC呼び出し回数や購読解除に関わる変更は、必要に応じてロジックを小さな関数へ分離して検証する。

## フィクスチャ管理

```text
src-tauri/tests/fixtures/
├─ samples/       エンドポイント単位の最新サンプル
└─ sequences/     出撃など順序を持つAPI列
```

フィクスチャへ追加する前に `api_token`、Cookie、会員ID、提督名、コメントなどを除去または置換する。秘密値の一覧は `src/sensitive-keys.json` を基準にする。

更新手順:

1. 必要な範囲だけraw API保存を有効にして再現する。
2. `sync/raw_api/` から対象ログを選ぶ。
3. 機密値をサニタイズする。
4. `samples/` または時系列順の `sequences/` へ追加する。
5. パース結果、状態更新、最終状態を検証する。

## 実行方法

```bash
# 全体
npm test

# Frontend
npx vitest run
npx tsc --noEmit

# Rust（リポジトリルートから）
cd src-tauri
cargo check
cargo test

# 例: 特定モジュール
cargo test api::tests
cargo test ui_event::tests
cargo test senka::tests
```

## 手動確認が必要な変更

- Windows WebView2とmacOS WKWebViewのログイン・Cookie保持
- CA証明書のインストールとプロキシ起動
- ゲーム拡大率ごとのクリック座標と透明オーバーレイ位置
- スクリーンショット保存先とOSダイアログ
- Google OAuth、初回同期、競合解決、ログアウト
- 実イベント海域での陣形・基地航空隊・ゲージ表示

## 完了条件

- 変更範囲に対応した回帰テストがある、または手動確認理由が明記されている。
- `npm test` とTypeScript型チェックが成功する。
- フィクスチャとログに秘密値が含まれない。
- 画面座標の変更は根拠となるサンプルを `docs/KNOWLEDGE/ui-regions.md` に反映する。

## 既知の不足

- `process_api` のFIFO搬送は単体テスト済みだが、実プロキシからraw API保存と状態反映までを通す統合テストはない。
- プロキシとDriveの実サービス統合テストはない。
- Reactコンポーネントのマウント時IPC回数を検証するテストはない。
- カバレッジ率はCIで計測していないため、数値目標は設定しない。
