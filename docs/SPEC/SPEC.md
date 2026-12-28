# kancolle-browser SPEC Index

## 基本設計

| ドキュメント | 概要 |
|-------------|------|
| [architecture.md](./architecture.md) | システム構成・技術スタック・モジュール構成・通信フロー・デプロイ構成 |
| [data-flow.md](./data-flow.md) | API傍受→パース→GameState→UI表示の全体データフロー |
| [platform.md](./platform.md) | macOS/Windows プラットフォーム差異・CA証明書・既知の制約 |
| [diagnostics.md](./diagnostics.md) | セッション/action/raw APIログの責務・保持・I/O・redaction |

## 詳細設計

| ドキュメント | 概要 |
|-------------|------|
| [api-intercept.md](./api-intercept.md) | API傍受・process_api()ディスパッチ・DTO・イベント発行 |
| [battle-log.md](./battle-log.md) | BattleLogger状態管理・戦闘データ解析・ファイルI/O |
| [expedition.md](./expedition.md) | 遠征定義・大成功判定・残り時間 |
| [quest-progress.md](./quest-progress.md) | 任務進捗追跡・リセットロジック・永続化 |
| [sortie-quest.md](./sortie-quest.md) | 出撃任務条件チェッカー・海域ルート推奨 |
| [improvement.md](./improvement.md) | 装備改修データ・曜日別表示・改修履歴 |
| [senka.md](./senka.md) | 戦果計算・ランキング復号・チェックポイント |
| [air-corps.md](./air-corps.md) | 基地航空隊追跡・攻撃波記録・損失比例配分 |
| [drive-sync.md](./drive-sync.md) | Google Drive同期・OAuth2認証・競合解決 |
| [overlay.md](./overlay.md) | ゲームに重ねる表示の一覧・位置・切り替え |
| [frontend.md](./frontend.md) | Reactコンポーネント階層・状態管理・型定義・CSS設計 |
| [action-analysis.md](./action-analysis.md) | action_logs からの画面遷移・アクション抽出手法 |
| [windows.md](./windows.md) | ウィンドウ構成・起動と終了・コントロールバー・画面の開閉・位置の保存 |
| [usability.md](./usability.md) | 操作性の指示・判断の根拠・合格基準・検証結果 |
| [dmm-page-shim.md](./dmm-page-shim.md) | DMM ページへ注入するスクリプトの担当範囲 |
| [client-ui.md](./client-ui.md) | 元クライアントを手元で動かして座標を測る方法 |
| [ship-selector-cond.md](./ship-selector-cond.md) | 艦娘選択画面の認識と cond 表示 |
| [equipment-bonus-stars.md](./equipment-bonus-stars.md) | 装備選択画面の認識と装備ボーナス ★ |
| [kantai-window.md](./kantai-window.md) | 艦隊 window + クリック/API ベース画面状態追跡 + Debug タブ |
| [test-strategy.md](./test-strategy.md) | テスト方針・カバレッジ・リアル click ログ検証 |

## 改善計画

| ドキュメント | 概要 |
|-------------|------|
| [refactor-design-cleanup.md](./refactor-design-cleanup.md) | 設計クリーンアップ計画 (2026-07-15策定、Phase 1-7 / 30項目)。監査: `.reports/design-audit-2026-07-15.md` |
