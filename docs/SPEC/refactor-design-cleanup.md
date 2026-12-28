# 設計クリーンアップ（未対応項目）

最終照合: 2026-12-20 / 2cfd838

2026-07-15 に策定した設計クリーンアップ計画のうち、現行コードで未実施の項目だけを残す。実施済みの項目（API 処理の分割、ウィンドウ切替の統合、設定永続化ヘルパー、イベント名の定数化、AppState のグループ化、`game_window/` の OS 別分割、Mutex の `lock_or_recover` 統一、基地航空隊 DTO、OAuth 値のビルド時注入、秘匿キーの一元化、ログのバッファ書き込み）の手順は削除した。経緯は Git 履歴（`7cb0965`〜`b70155e`）と監査記録 `.reports/design-audit-2026-07-15.md` にある。

## 進め方の原則

- 挙動を変えない。機能変更やバグ修正を混ぜない。
- 1項目を1コミットにし、単独で取り消せるようにする。
- 項目ごとに `npm test`、`npx tsc --noEmit`、`cargo clippy --lib --manifest-path src-tauri/Cargo.toml -- -D warnings` を通す。
- テストの修正は `use` パスの変更だけにする。期待値を変える必要が出たら挙動が変わっているので中断する。
- 画面に影響する項目は、利用者に起動の可否を確認してから実アプリで確かめる。

## 未対応項目と現状値

現状値は 2026-12-20 にリポジトリで計測した。

### プロセス基盤

| 項目 | 現状 | 内容 |
|---|---|---|
| CI のテストゲート | `.github/workflows/` は `release.yml` のみ | push / PR で `tsc`・Vitest・`cargo test`・clippy を走らせる |
| ESLint | 設定ファイルなし、`package.json` に lint スクリプトなし | flat config と react-hooks ルールを導入する。`console` は診断ログが捕捉する設計なので警告にとどめる |
| コンポーネントテスト基盤 | `vitest.config.ts` の対象は `src/**/*.test.ts` のみ。jsdom・Testing Library なし | jsdom 環境と Tauri API のモックを用意する。下の「フロントエンド構造」の前提 |

### フロントエンド構造

| 項目 | 現状 | 内容 |
|---|---|---|
| 型付き invoke レイヤー | `src/api.ts` なし。`invoke(` の直呼びが 16 ファイル 46 箇所 | コマンドのラッパーを1ファイルに集める |
| イベント購読の hook 化 | `src/hooks/` なし。`listen(` の直呼びが 6 ファイル 25 箇所 | `useTauriEvent` に集める |
| データ取得 hook の抽出 | `App.tsx` が全ウィンドウ共通で全状態と全購読を持つ（457 行） | `useNow` / `usePortData` / `useBattleLogs` / `useQuestProgress` に分ける |
| ウィンドウ別ルート | `src/windows/` なし。`App.tsx` がウィンドウラベルで表示だけを切り替えるため、任務・艦隊など単機能のウィンドウでも管理ウィンドウ用の購読・1秒タイマー・戦闘ログ取得が動く | ラベルごとにルートコンポーネントを分ける |
| 再描画の抑制 | `React.memo` と Context の利用は 0 箇所 | 1秒タイマーによる全体再描画を残り時間表示に限定する |
| チェッカー3種の統合 | `ExpeditionChecker` / `MapRecommendationChecker` / `SortieQuestChecker` が選択保存・自動チェックの定型を個別に持つ | `useChecker` と条件行コンポーネントに集める |
| `localStorage` キーの直書き | `QuestTab.tsx` の `pinned_quests` が `STORAGE_KEYS` を通らない | `src/constants.ts` に移す（キーの値は変えない） |

800 行を超えるフロントのファイルは `src/components/event/EventTab.tsx`（1,367 行）と `src/utils/ownedFormation.ts`（1,184 行）。計画策定後に追加されたもので、分割は未検討。

### CSS

| 項目 | 現状 | 内容 |
|---|---|---|
| デザイントークン | CSS 変数の定義は 0 件。基調7色（`#1a1a2e` `#16213e` `#0f3460` `#e94560` `#e0e0e0` `#4caf50` `#4fc3f7`）の直書きが CSS 19 ファイルに 171 箇所 | `:root` に変数を定義して置き換える |
| 共有クラス | `src/styles/` なし。複数コンポーネントが使うクラスが特定コンポーネントの CSS に定義されている | 共有クラス用のファイルへ移す |

### セキュリティ・Rust

| 項目 | 現状 | 内容 |
|---|---|---|
| ゲーム用 WebView の権限 | `src-tauri/capabilities/game-controls.json` が `game-content` / `game-overlay` に `core:default` を与えている | 実際に呼ぶコマンドだけに絞る。コントロールバーの全ボタンとオーバーレイ操作を実アプリで確認する必要がある |
| `dto/battle.rs` の未使用構造体 | `#[allow(dead_code)]` が 4 件 | 参照を調べ、用途を明記するか削除する |
| 保存パスの組み立て | `paths.rs` は存在しない。`.join("sync")` / `.join("local")` の直書きがテスト以外の 14 ファイルに 24 箇所 | 関数に集める。生成されるパスは変えない。CA 証明書の保存先も変えない（変えると既存利用者が証明書を入れ直すことになる） |

800 行を超える Rust のファイル（テスト以外）: `ui_event/mod.rs` 1,401、`mouse_hook.rs` 1,302、`nozaki_timer.rs` 1,278、`ship_selector.rs` 1,073、`equipment_bonus.rs` 848、`battle_log/mod.rs` 829、`game_window/mod.rs` 805、`api/battle.rs` 803。分割は未検討。

## 対象外としたもの

- Rust から TypeScript への型の自動生成（ts-rs / specta）
- CSP の見直し（ゲームとの互換のため現状維持）
- ログ3系統（セッション / action / raw API）の書式統合。用途が異なるため、書き込み基盤 `log_io.rs` の共有までとした
