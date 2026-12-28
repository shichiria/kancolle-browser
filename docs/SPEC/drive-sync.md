# Google Drive 同期

最終照合: 2026-12-20 / 2cfd838

アプリデータの `sync/` 配下を、利用者の Google Drive 上のフォルダ `KanColle Browser Sync` と双方向に同期する。実装は `src-tauri/src/drive_sync/`（`mod.rs` / `auth.rs` / `engine.rs` / `files.rs`）、入口のコマンドは `src-tauri/src/commands.rs`、画面は設定タブ（`src/components/settings/SettingsTab.tsx`）。

照合に使った PC のアプリデータには `google_drive_token.json` も `sync_manifest.json` も無く、この資料は実機での同期動作ではなくコードの読解に基づく。

## 1. 構成

| 要素 | 場所 | 役割 |
|---|---|---|
| 同期対象の定義 | `mod.rs` の `SYNC_TARGETS` | 対象ファイル・ディレクトリの一覧 |
| マニフェスト | `mod.rs` の `SyncManifest` / `load_manifest` / `save_manifest` | 前回同期時の状態を `sync_manifest.json` に保存 |
| 認証 | `auth.rs` | OAuth2 の実行、トークンの保存・復元・削除 |
| エンジン | `engine.rs` の `start_sync_engine` / `run_sync_loop` | tokio タスク 1 本。コマンド受信と定期ポーリング |
| Drive API | `files.rs` | フォルダ確保、一覧、アップロード、ダウンロード |
| 通知口 | `api/mod.rs` の `notify_sync`、`GameStateInner.sync_notifier` | 保存直後のアップロード依頼 |

エンジンへの指示は `mpsc` チャネル（容量 64）で送る `SyncCommand`:

| コマンド | 送る側 | 動作 |
|---|---|---|
| `UploadChanged(Vec<String>)` | `notify_sync`、`ApiDispatcher`（生 API ダンプ） | 指定ファイルだけアップロード |
| `FullSync` | `drive_force_sync` | 全対象の双方向同期 |
| `Shutdown` | `drive_logout` | ループ終了 |

## 2. 認証

- 方式: `yup_oauth2::InstalledFlowAuthenticator`、`InstalledFlowReturnMethod::HTTPRedirect`（リダイレクト先 `http://localhost`）。同意画面は `BrowserFlowDelegate` が `open::that(url)` で既定ブラウザに開く。
- スコープ: `https://www.googleapis.com/auth/drive.file`（このアプリが作成したファイルだけにアクセス）。`auth.rs` と `files.rs` の両方に同じ定数 `DRIVE_SCOPE` がある。
- クライアント ID / シークレット: ソースには書かない。ビルド時の環境変数 `KANCOLLE_GOOGLE_CLIENT_ID` / `KANCOLLE_GOOGLE_CLIENT_SECRET` を `option_env!` で埋め込む。未設定または空なら `client_credentials()` が `None` を返し、`drive_login` は「Google Drive sync is not available in this build.」で失敗、起動時の自動復元も行わない。
- トークン: `<データディレクトリ>/google_drive_token.json`（`persist_tokens_to_disk`。更新も `yup_oauth2` が行う）。`sync/` や `local/` の外、データディレクトリ直下に置かれる。
- ログアウト: `auth::logout` がトークンファイルを削除する。`sync_manifest.json` と `sync/` のデータは残す。

| 関数 | 用途 |
|---|---|
| `client_credentials()` | 埋め込み済みの資格情報を返す |
| `authenticate(client_id, client_secret, data_dir)` | ブラウザを開いて認証し、トークン取得まで待つ |
| `try_restore_auth(...)` | トークンファイルがあれば対話なしで復元。失敗したら `None` |
| `logout(data_dir)` | トークンファイルを削除 |

## 3. 同期が始まる契機

| 契機 | 場所 | 内容 |
|---|---|---|
| 起動時 | `lib.rs` の `setup` | 資格情報があり `try_restore_auth` が成功したらエンジンを起動し `sync_notifier` に登録 |
| ログイン | `drive_login` | 認証後にエンジンを起動 |
| エンジン起動直後 | `run_sync_loop` | フォルダ確保 → 全対象の同期を 1 回 |
| 定期 | `POLL_INTERVAL` = 300 秒 | 全対象の同期 |
| 手動 | 設定タブ「手動同期」→ `drive_force_sync` | `FullSync` を送る |
| データ保存時 | `notify_sync` など | `UploadChanged` を `try_send`（下表） |

`UploadChanged` を送る箇所:

| 対象 | 送るタイミング | 場所 |
|---|---|---|
| `battle_logs/<id>.json` | 出撃後に母港へ戻り記録を確定したとき | `api/port.rs` の `process_port` |
| `senka_log.json` | 母港更新、戦闘結果、1-6 ゴール、演習、任務報酬など戦果が変わったとき | `api/port.rs`、`api/battle.rs`、`api/battle/exercise.rs`、`api/dispatch.rs` |
| `quest_progress.json` | 戦闘・演習で進捗が変わったとき | `api/battle.rs`、`api/battle/exercise.rs` |
| `formation_memory.json` | 陣形の記憶を更新したとき | `api/battle.rs` |
| `improved_equipment.json` | 改修を記録したとき | `api/dispatch.rs` |
| `raw_api/<ファイル名>` | 生 API ダンプを 1 件保存するたび（全ログ保存が ON のとき） | `api/mod.rs` の `ApiDispatcher::start` |

送らない操作: 画面からの進捗手動変更（`update_quest_progress`）と設定タブの各クリア。これらは次回の全対象同期で拾われる。

`try_send` はチャネルが満杯だと依頼を捨てる。捨てられた分も次回の全対象同期でハッシュ差分として検出される。

## 4. 同期対象

`sync/` からの相対パス。上から順に処理する。

| 対象 | 種別 | 中身 |
|---|---|---|
| `quest_progress.json` | ファイル | 任務進捗 |
| `improved_equipment.json` | ファイル | 改修履歴 |
| `battle_logs` | ディレクトリ | 出撃記録（1 出撃 1 ファイル） |
| `raw_api` | ディレクトリ | 生 API ダンプ |
| `senka_log.json` | ファイル | 戦果ログ |
| `formation_memory.json` | ファイル | 陣形の記憶 |

ディレクトリは直下のファイルだけを対象にする（再帰しない）。対象を増やすときは `SYNC_TARGETS` に 1 行足す。`local/` 配下（設定フラグ、Cookie、キャッシュ、ログ）は同期しない。全ファイルの一覧は [../CODEMAPS/data.md](../CODEMAPS/data.md)。

Drive 側の構造:

```
KanColle Browser Sync/        ← ensure_sync_folder（名前で検索、無ければ作成）
├── quest_progress.json
├── improved_equipment.json
├── senka_log.json
├── formation_memory.json
├── battle_logs/              ← ensure_subfolder
└── raw_api/
```

## 5. マニフェスト

`<データディレクトリ>/sync_manifest.json`。

| フィールド | 内容 |
|---|---|
| `files` | 相対パス → `SyncFileEntry { drive_file_id, remote_modified, local_modified, content_hash }` |
| `drive_folder_id` | ルートフォルダの ID |
| `subfolder_ids` | `battle_logs` / `raw_api` → フォルダ ID |
| `last_full_sync` | 全対象同期が最後に成功した時刻（UTC） |

`content_hash` はローカルファイルの MD5。読み込みに失敗したマニフェストは空として扱う（`unwrap_or_default`）。保存の失敗は無視される。

## 6. 全対象同期と競合解決

`full_sync` は対象ごとに `sync_single_file` または `sync_directory` を呼ぶ。1 ファイルの判定:

| 状態 | 判定方法 |
|---|---|
| ローカル変更 | 現在の MD5 がマニフェストの `content_hash` と違う。マニフェストに無ければ変更扱い |
| リモート変更 | Drive の `modifiedTime` がマニフェストの `remote_modified` より新しい。マニフェストに無ければ変更扱い |

| ローカル | リモート | 動作 |
|---|---|---|
| あり・変更 | あり・変更 | 競合。ローカルの更新時刻 > リモートの `modifiedTime` ならアップロード、それ以外はダウンロード |
| あり・変更 | あり・未変更 | アップロード（上書き） |
| あり・未変更 | あり・変更 | ダウンロード（上書き） |
| あり | なし | アップロード（新規作成） |
| なし | あり | ダウンロード |
| なし | なし | 何もしない |

- 競合は内容の統合をせず、ファイル単位でどちらか一方を採る。負けた側の内容は失われる。
- リモートのハッシュ（`md5Checksum`）は取得しているが比較に使っていない（`RemoteFile.md5` は未使用）。
- 削除は同期しない。`files::delete_file` は未使用。片側で消したファイルは、もう片側に残っていれば次回の同期で復活する。設定タブの「戦闘ログ」「生APIダンプ」のクリアはローカルのディレクトリを空にするだけなので、Drive 側に残っていれば再ダウンロードされる。

### ダウンロード後の再読み込み

ある対象でダウンロードが 1 件でも起きると、その対象の直後に `reload_game_state` を呼び、`drive-data-updated` を発火する（対象ごと。重い `raw_api` を待たずに画面へ反映するため）。

`reload_game_state` が読み直すもの: 任務進捗、改修履歴、出撃記録（`BattleLogger::reload_from_disk`）、戦果（`SenkaTracker::reload`）、陣形の記憶。最後に `senka-updated` を発火する。メモリ上の値を残すと、次のローカル保存でダウンロード結果を上書きしてしまうため全部読み直している。

フロント側は `drive-data-updated` で任務進捗と戦闘ログを取り直し、`portDataVersion` を進める（`App.tsx`）。

### 個別アップロード

`upload_single_file` はファイルが無ければ何もしない。MD5 がマニフェストと同じなら送らない。マニフェストに `drive_file_id` があれば上書き、無ければ新規作成する。リモート側の変更は確認しない（確認は全対象同期で行う）。

## 7. 状態通知とエラー時の挙動

エンジンは `drive-sync-status` で `SyncStatus { authenticated, email, syncing, last_sync, error }` を送る。`email` は常に `None`（Drive API から取っていない）。`last_sync` は RFC 3339 の UTC 文字列。

| 失敗箇所 | 挙動 |
|---|---|
| フォルダ確保（起動直後） | `error` 付きの状態を送ってエンジンのタスクを終了する。`sync_notifier` は登録されたまま残る |
| 起動直後の全対象同期 | `error` 付きの状態を送り、ループは続ける |
| 手動同期 | `error` 付きの状態を送る |
| 定期同期 | ログに警告を出すだけ。状態は `error` なしで送る |
| 個別アップロード | ログに警告を出すだけ |
| 全対象同期の途中 | 失敗した対象で打ち切り、後続の対象は処理しない。`last_full_sync` は更新しない |

- 自動リトライは無い。次の契機（300 秒後の定期同期か手動同期）まで待つ。
- `get_drive_status` はエンジンに問い合わせず、`sync_notifier` の有無を `authenticated`、マニフェストの `last_full_sync` を `last_sync` として返す。`syncing` は常に `false`、`error` は常に `None`。直前のエラーを後から取得する手段は無い。
- 画面に出るエラーは `drive-sync-status` の `error` と、`drive_login` が返した文字列だけ。手動同期・ログアウトの失敗は `console.error` のみ。

## 8. コマンド

| コマンド | 動作 |
|---|---|
| `drive_login` | 資格情報の確認 → `authenticate` → エンジン起動 → `sync_notifier` に登録。操作ログに記録 |
| `drive_logout` | `sync_notifier` を取り出してから `Shutdown` を送り、トークンを削除。チャネルの空き待ちの間は `GameState` のロックを持たない |
| `get_drive_status` | 上記の簡易状態を返す |
| `drive_force_sync` | `FullSync` を送る。未接続なら「Not connected to Google Drive」 |

## 9. 画面（設定タブ「Google Drive 同期」）

| 状態 | 表示 |
|---|---|
| 未認証 | 説明文、エラー文（あれば）、「Googleでログイン」（処理中は「認証中」で無効） |
| 認証済み | アカウント欄（`email` が無いので常に「認証済み」）、状態（同期中 / エラー: … / 変更待機中）、「手動同期」（同期中は無効）、「ログアウト」、最終同期（`last_sync` の文字列をそのまま表示） |

`driveStatus` と `driveLoading` は `App.tsx` が持ち、`drive-sync-status` を常時購読する。設定タブを開いていなくても状態は更新されるが、設定タブ以外に同期状態やエラーを示す表示は無い。

## 10. 秘密情報の扱い

- クライアント ID / シークレットはビルド環境から渡す。リポジトリと資料には値を書かない。
- トークンは `google_drive_token.json` に平文で保存される。資料・ログ・報告へ転記しない。
- `drive.file` スコープのため、Drive 上の他のファイルは読めない。

## 11. 未対応・制約

- 削除の同期（6 章）。
- 競合時の内容統合。同じ JSON を 2 台で更新すると片方が負ける。
- ログアウト時にマニフェストを消さない。別アカウントでログインし直した場合に、前アカウントのフォルダ ID・ファイル ID を持ったままエンジンが動く（その場合の挙動は未確認）。
- 複数端末を同時に起動したときの整合性の実測は未実施。
