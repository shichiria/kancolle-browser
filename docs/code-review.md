# KanColle Browser コードレビュー検証結果

- 検証日: 2026-09-05
- 対象: v0.5.4、`develop` ブランチの作業ツリー
- 検証元: Geminiが出力したコードレビュー
- 対応結果: Rust 262件、Vitest 66件成功。`cargo check`、本番ビルド、`npm audit`、`git diff --check` 成功

## 判定

Geminiの主要な指摘は概ね妥当だった。指摘内容を現行コードに照らして再検証し、実装上の問題はすべて修正した。`get_quest_progress` のwrite lockだけは不具合ではなく、遅延マイグレーションに必要な設計であるため、コードコメントを補足した。

| 指摘 | 判定 | 状態 |
|---|---|---|
| READMEのWindows API傍受方式が実装と異なる | 妥当 | 修正済み |
| `process_api` の非同期適用順序が逆転し得る | 妥当 | 単一consumerキューで修正済み |
| `refreshBattleLogs` が初回に重複実行される | 妥当 | 重複呼び出しを削除済み |
| `get_quest_progress` がwrite lockを使う | 仕様上必要 | 理由をコメントで明記済み |
| プロキシの空きポート確認にTOCTOUがある | 妥当 | 確保済みlistenerの受け渡しで修正済み |
| npm依存関係に脆弱性がある | 妥当 | 更新済み。現在0件 |

## 確認済みの長所

- ゲーム操作の自動生成は行わず、WindowsではOSの低レベルマウスフックを入力状態の観測にのみ使用している。
- [sensitive-keys.json](../src/sensitive-keys.json) をRustとTypeScriptで共有し、APIトークン、Cookie、OAuth値などを診断ログへ保存する前にマスクしている。
- Google DriveのOAuthクライアント値はビルド環境から注入し、リポジトリへ直接記録していない。
- Mutex poison時の復旧、マウスフック内の非ブロッキング処理、Driveログアウト前のGameStateロック解放が実装されている。
- APIフィクスチャ、出撃シーケンス、画面座標、戦果、遠征、オーバーレイに対するテストが整備されている。

## 確認した指摘

### API傍受方式の記述

[game_window/windows.rs](../src-tauri/src/game_window/windows.rs) はWebView2へ `--proxy-server` を渡している。WindowsではDMM系ドメインを `--proxy-bypass-list` で直接接続し、艦これサーバーの通信をローカルMITMプロキシへ送る。macOSはWKWebViewの `proxy_url` を使う。

従来のREADMEにあった「WindowsはネイティブAPI傍受、プロキシ不要」という説明は誤りだったため、[README.md](../README.md) と関連SPEC/CODEMAPSを現行実装へ合わせた。

### API状態更新の順序

[api/mod.rs](../src-tauri/src/api/mod.rs) の旧 `process_api` は、呼び出しごとに独立した `tauri::async_runtime::spawn` を作成していた。コードコメントの「SINGLE async task」は各呼び出し内の説明であり、複数レスポンス全体を単一タスクへ直列化しているわけではなかった。

修正後は `ApiDispatcher` のFIFOキューへレスポンスを投入し、単一consumerが画面更新、解析、raw API保存、`dispatch::apply` を順番に処理する。ディスクI/O中はGameStateロックを解放するが、次のレスポンスは同じconsumer内で待機するため追い越さない。キューの投入順を検証する回帰テストも追加した。

### 戦闘ログの初回重複取得

[App.tsx](../src/App.tsx) では、`refreshBattleLogs` 依存のeffectとイベント登録用の初回effectの両方から初期取得していた。イベント登録用effect内の呼び出しを削除し、初回取得と日付変更時の取得を同じeffectへ一本化した。

### 任務進捗取得のwrite lock

[commands.rs](../src-tauri/src/commands.rs) の `get_quest_progress` は、単純な読み取りではない。[quest_progress/mod.rs](../src-tauri/src/quest_progress/mod.rs) の `get_active_progress` が旧形式の `area_counts` と `count_max` を必要に応じて移行し、状態とファイルを更新する。このためwrite lockは現在の設計では必要であり、その理由をコマンドのdoc commentへ明記した。

### プロキシポートのTOCTOU

[proxy/mod.rs](../src-tauri/src/proxy/mod.rs) は以前、一度 `TcpListener` でポートを確保した後にlistenerを破棄し、同じアドレスをhudsuckerが再度bindしていた。この間に別プロセスがポートを取得できた。

修正後は確保済みlistenerをhudsuckerの `with_listener` へそのまま渡す。返却するポートはすでにbind済みで、プロキシがlistenerを消費するまで解放されない。優先ポート使用中のフォールバックとポート保持を回帰テストで検証した。

### npm監査

修正前の `npm audit` は7件を報告した。

| 重要度 | 件数 | パッケージ |
|---|---:|---|
| High | 5 | `browserslist`, `nanoid`, `picomatch`, `postcss`, `vite` |
| Low | 2 | `@babel/core`, `esbuild` |

いずれも開発依存関係から到達していた。互換範囲内でロックファイルを更新し、主な解決バージョンをVite 7.3.6、esbuild 0.28.2、Browserslist 4.28.9へ更新した。更新後の `npm audit` は0件で、TypeScript型チェック、Vite本番ビルド、Vitest、`cargo check`、Rustテストが成功した。

## 前回レビューから修正済みの項目

- Drive同期後に戦果と陣形メモリを再読込し、戦果更新イベントを送る。
- Driveログアウト時はGameStateロックを解放してから終了コマンドを送る。
- 編成・装備変更時に直近の艦隊名と遠征情報を保持する。
- 編成展開画面との往復で選択中の艦隊を保持する。

## 対応後の検証

- `npm run build`: 成功（TypeScript型チェックとVite本番ビルド）
- `npx vitest run`: 66件成功
- `cargo check`: 成功
- `cargo test`: 262件成功
- `npm audit`: 脆弱性0件
