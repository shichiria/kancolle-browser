# 診断ログ（セッションログ / action log / raw API）

最終照合: 2026-12-20 / 2cfd838

ログは3系統ある。セッションログと action log は常時 ON で端末ローカル、raw API は既定 OFF で Drive 同期対象のディレクトリに置かれる。

## 1. 一覧

| 系統 | 保存先（`{data_dir}` 以下） | 既定 | 形式 | 保持 | 実装 |
|---|---|---|---|---|---|
| セッションログ | `local/logs/session_{YYYYMMDD_HHMMSS_mmm}_{pid}.log` | ON | テキスト1行1件 | 90日、最大200ファイル（起動時に整理） | `diagnostics.rs` |
| action log | `local/action_logs/actions_{YYYYMMDD}.jsonl` | ON | JSON Lines | 90日、最大200ファイル（起動時に整理） | `action_log.rs` |
| raw API | `sync/raw_api/{YYYYMMDD_HHMMSS_ナノ秒9桁}_{pid}_{連番6桁}_{エンドポイント}.json` | OFF | 1 API 1ファイル（整形 JSON） | 自動削除なし | `battle_log/raw.rs`, `battle_log/mod.rs` |
| クリック時スクリーンショット・画面サンプル | `local/action_logs/screenshots/` | — | PNG + JSON | `mouse_hook.rs` が管理 | [kantai-window.md](./kantai-window.md) |

共通の入出力は `log_io.rs`（`BufferedLogFile`、`cleanup_files`、`flush_all`、`start_periodic_flush`）。

## 2. セッションログ

- `diagnostics::init()` が `log` クレートのグローバルロガー（`SessionLogger`）と panic hook を登録する。最大レベルは `Debug`。
- 出力対象（`SessionLogger::enabled`）: `Info` 以上はすべて。`Debug` はターゲットが `kancolle_browser` で始まるものと `frontend` だけ。
- 1行の形式: `{時刻 %Y-%m-%dT%H:%M:%S%.3f%:z} {LEVEL} [{target}] [{スレッド名}] {本文}`。同じ行を stderr にも出す。
- `diagnostics::attach(data_dir)` までのログはメモリに最大 2000 行保持し（`MAX_EARLY_LINES`）、ファイルを開いた時点で書き出す。ファイルは `create_new` で開くので既存ファイルに追記しない。
- attach 直後に `Application start: version=... os=... arch=... pid=... debug=...` を記録する。
- セッション ID は `{YYYYMMDD_HHMMSS_mmm}_{pid}`。`diagnostics::session_id()` で取得でき、action log の各行に入る。
- 本文は書き込み前に `redact_sensitive` を通す（4章）。
- panic 時は `Unhandled panic: ...`（target `panic`）を error で記録し、`log_io::flush_all()` を呼んでから元の hook に渡す。

### フロントエンドのログ

`src/diagnostics.ts`（`src/main.tsx` が import）が `console.log / info / warn / error / debug` を差し替え、`window` の `error` と `unhandledrejection` も拾う。

| 項目 | 値 |
|---|---|
| まとめ送り | 100ms（`FLUSH_DELAY_MS`）、1回最大64件（`MAX_BATCH_ENTRIES`）。`error` と64件到達は即送信。`beforeunload` でも送信を試みる |
| コマンド | `log_frontend_events`（`{ level, message, source }` の配列） |
| source | `{ウィンドウ label}:{console | ファイル:行:列 | unhandledrejection}` |
| 秘匿 | 送信前に `redact`（`src/sensitive-keys.json` を使用） |
| Rust 側の制限 | 1件 16KiB で切り詰め（`MAX_FRONTEND_MESSAGE_BYTES`）、1回64件まで（`MAX_FRONTEND_BATCH_ENTRIES`）。target は `frontend` |

1件ずつ送る `log_frontend_event` は `game_init.js`（ゲームページ側のレイアウト診断、debug ビルドのみ有効）が使う。

## 3. action log

`action_log::record(category, action, detail)` / `action_log::log(category, action, detail)` で記録する。

- 1行: `{ timestamp, session_id, category, action, detail? }`。`timestamp` はローカル時刻（タイムゾーン表記なし、ミリ秒まで）。
- 直近 500 件（`MAX_ENTRIES`）をメモリにも保持し、`get_action_log` コマンド（既定 100 件）で返す。
- 日付が変わると次の記録時にファイルを切り替える。

使われているカテゴリ:

| category | 記録箇所の例 | ビルド |
|---|---|---|
| `Session` | `start`（session_id 付き）、`exit-requested`（`lib.rs`） | 全ビルド |
| `Command` | `open_game_window`、`close_game_window`、各 `*_window`、`drive_login` / `drive_logout` / `drive_force_sync` | 全ビルド |
| `Event` | `proxy-ready`、`port-data`、`fleet-updated`、`sortie-complete` | 全ビルド |
| `State` | `process_port`、`sortie_start` | 全ビルド |
| `Screen` | API による画面遷移（`api/screen.rs`） | 全ビルド |
| `API` | 傍受した全エンドポイント（`api::process_api`） | debug ビルドのみ |
| `API_PARSED` | パース結果の variant 名（`dispatch::apply`） | debug ビルドのみ |

上の表は基盤モジュール（`lib.rs`、`api/`、`window_toggle.rs`、`game_window/mod.rs`、`commands.rs`）を読んだ範囲。ソース全体を検索すると、ほかに `Click`、`Fleet`、`Quest` のカテゴリが使われている（画面認識・クリック追跡側）。それらの意味と読み方は [action-analysis.md](./action-analysis.md)。

## 4. 書き込みと flush

- セッションログと action log は `BufferedLogFile` 経由。64KiB たまるか（`BUFFER_FLUSH_BYTES`）、`log-flush` スレッドが 250ms ごと（`FLUSH_INTERVAL`）に `flush_all()` を呼んだときにディスクへ出る。
- セッションログの `Error` レベルは即 flush。action log に即 flush の経路は無い。
- `flush_all()` は `log::logger().flush()` と `action_log::flush()` を呼ぶ唯一の場所で、定期スレッド・panic hook・`diagnostics::shutdown()`（アプリ終了要求時）から使う。新しいログ出力先を足すときはここに加える。
- 強制終了や電源断では、最大 250ms 分の未 flush の行が失われる。

## 5. raw API

- 切替は `set_raw_api_enabled` コマンド。状態は `local/raw_api_enabled`（`true` / `false`）に保存し、次回起動時に `BattleLogger::new` が読む。ファイルが無ければ OFF。
- ファイル名は `BattleLogger::allocate_raw_api_filename` が `GameState` のロック内で確保し（連番は起動ごとに 0 から）、書き込みは `battle_log::save_raw_api_to_disk`（`raw::save_to_disk`）がロック外で行う。
- 1ファイルの内容:

| キー | 内容 |
|---|---|
| `endpoint` | `/kcsapi/...` |
| `timestamp` | 保存時刻（RFC 3339） |
| `request_body_length` / `request_body` | 元の長さ / 秘匿後のリクエストボディ |
| `response_body_length` | `svdata=` 除去後の長さ |
| `response_body_raw` | 復号後の JSON 文字列そのまま（パーサ修正時の再現用） |
| `response_body` | パースした JSON（パースできなければ文字列） |

- 保存に成功すると、Drive 同期が有効なら `raw_api/{ファイル名}` を `UploadChanged` で通知する。`raw_api` は `drive_sync::SYNC_TARGETS` に含まれる。
- 消去は `clear_raw_api` コマンド（ディレクトリごと削除して作り直す）。保持期間や件数上限による自動整理は実装されていない。
- raw API を OFF にしても、ディスパッチと状態更新は変わらない。

## 6. 秘匿

秘匿対象のキーは `src/sensitive-keys.json` の1か所で管理し、Rust（`sensitive.rs` が `include_str!`）とフロントエンド（`src/diagnostics.ts` が import）の両方が読む。現在の内容: `api_token`, `authorization`, `password`, `client_secret`, `access_token`, `refresh_token`, `cookie`, `rpctoken`, `st`。

| 対象 | 方法 |
|---|---|
| セッションログの全行 | `diagnostics::redact_sensitive`。キー名（大文字小文字を区別しない部分一致）の直後に `:` か `=` が続く箇所の値を `<redacted>` に置換。URL エンコード形式と JSON 風の両方を想定 |
| raw API の `request_body` | `raw::redact_request_body`。`serde_urlencoded` でキー単位に分解し、`sensitive::is_sensitive_key`（完全一致・大文字小文字無視）に当たる値を `<redacted>` に置換。分解できなければ `redact_sensitive` にフォールバック |
| フロントエンドのログ | `src/diagnostics.ts::redact`（同じキー一覧から正規表現を組む） |

秘匿していないもの:

- raw API の `response_body_raw` / `response_body`（提督名・艦隊・資源などのゲームデータを含む）。
- action log の `detail`（`port-data` の detail に提督名とレベルが入る）。
- `ParsedApi::Battle` のパース失敗時にセッションログへ出す JSON 先頭 200 文字（`redact_sensitive` は通る）。

`redact_sensitive` は部分一致なので、`st` が「`st` で終わる語 + `:` / `=`」にも一致する（例: `request: ...`、`host=...` の値が `<redacted>` になる）。ログを読むときはこの置換が秘密情報以外にも起きることに注意する。

## 7. テスト

| テスト | 確認内容 |
|---|---|
| `diagnostics::tests::redacts_url_encoded_and_json_secrets` | URL エンコードと JSON の両方で値が消え、無関係なパラメータが残る |
| `diagnostics::tests::leaves_non_secret_text_unchanged` | 秘密を含まない文は変わらない |
| `battle_log::raw::tests::request_redaction_keeps_non_secret_parameters` | `api_token` / `rpctoken` / `st` が消え、他のパラメータが残る |
| `battle_log::raw::tests::raw_dump_keeps_exact_response_text` | `response_body_raw` が入力と一致 |
| `battle_log::tests::raw_api_setting_survives_restart` | ON/OFF が再起動後も残る |
| `log_io::tests::flush_all_persists_buffered_action_tail` | `flush_all` で action log の末尾がディスクに出る |
| `sensitive::tests::canonical_registry_contains_game_tokens` | キー一覧に `api_token` / `rpctoken` / `st` がある |
