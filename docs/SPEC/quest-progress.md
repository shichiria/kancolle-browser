# 任務進捗の追跡

最終照合: 2026-12-20 / 2cfd838

受注中の出撃任務・演習任務について、戦闘結果からアプリ側で回数を数え、手動で直せるようにする。ゲームの API は進捗を 50%・80% の段階でしか返さないため、数えた値はアプリ独自の推定値である。任務定義と編成条件は [sortie-quest.md](sortie-quest.md)、ゲーム仕様は [../KNOWLEDGE/quest.md](../KNOWLEDGE/quest.md) を参照。

## 構成

| 役割 | 場所 |
|---|---|
| 進捗の型、戦闘・演習での加算、手動更新、表示用の集計 | `src-tauri/src/quest_progress/mod.rs` |
| 読み書きとリセット | `src-tauri/src/quest_progress/storage.rs` |
| 受注中任務の把握 | `src-tauri/src/api/quest.rs` の `process_questlist`、`src-tauri/src/api/dispatch.rs` の `QuestStart` / `QuestStop` / `QuestClear` |
| 出撃戦闘からの呼び出し | `src-tauri/src/api/battle.rs`（`battleresult` の処理） |
| 演習からの呼び出し | `src-tauri/src/api/battle/exercise.rs` の `process_exercise_result` |
| Tauri コマンド | `src-tauri/src/commands.rs` の `get_quest_progress` / `update_quest_progress` / `clear_quest_progress` / `get_active_quest_ids` |
| 表示と手動更新 | `src/components/homeport/SortieQuestChecker.tsx`、`QuestProgressDisplay.tsx`、`src/components/quests/QuestTab.tsx` |
| フロント型 | `src/types/quest.ts` の `QuestProgressSummary` |

状態は `GameStateInner.history`（`UserHistory`）に置く。

| フィールド | 内容 |
|---|---|
| `active_quests: HashSet<i32>` | 受注中（または達成済み未受領）の任務の API 番号 |
| `active_quest_details: HashMap<i32, ActiveQuestDetail>` | 上記の題名とカテゴリ |
| `sortie_quest_defs: Vec<SortieQuestDef>` | 起動時に読んだ任務定義 |
| `quest_progress: QuestProgressState` | 進捗 |

## 受注中任務の把握

| API | 処理 |
|---|---|
| `api_get_member/questlist` | `api_list` の各要素を見て、`api_state` が 2 か 3 なら `active_quests` と `active_quest_details` に追加、1 なら両方から削除。最後に `quest-list-updated` を送る |
| `api_req_quest/start` | `active_quests` に追加し `quest-started` を送る。題名は分からないので `active_quest_details` には入れない |
| `api_req_quest/stop` | 両方から削除し、`quest-list-updated` と `quest-stopped` を送る |
| `api_req_quest/clearitemget` | 両方から削除し、`quest-list-updated` と `quest-stopped` を送る。戦果ボーナスがあれば戦果側に加算する |

任務一覧はゲーム側がページ単位で返すので、開いたページに載っている任務だけが更新される。アプリ起動直後は `active_quests` が空で、ゲームの任務画面を開くまで進捗は数えられない。受注中の集合はファイルに保存していない。

任務を受領（`clearitemget`）しても進捗エントリは消さない。次のリセット境界で初期化される。

## 進捗データ

`QuestProgressState` は `quests: HashMap<i32, QuestProgressEntry>`（キーは API 番号）と `last_reset_check` を持つ。`last_reset_check` は記録用で、リセット判定には使っていない。

`QuestProgressEntry` のフィールド:

| フィールド | 内容 |
|---|---|
| `quest_id` / `quest_id_str` | API 番号 / 文字列 ID（例 `Bd7`） |
| `area_counts: HashMap<String, i32>` | 海域ごと、またはサブ目標ごとの回数 |
| `count` | カウンタ型任務の回数 |
| `count_max` | 目標回数。任務定義の `count` に毎回そろえる |
| `completed` | アプリが達成と判断したか |
| `last_updated` | 最終更新時刻（JST）。リセット判定の基準 |
| `area_cleared: HashMap<String, bool>` | 旧形式。読み込みと移行のためだけに残っている |

### 進捗パターン

`quest_pattern` が任務定義から3つに振り分ける。

| パターン | 条件 | 数え方 | 達成 |
|---|---|---|---|
| `sub_goals` | `sub_goals` が空でない | `area_counts[サブ目標名]` をサブ目標ごとに加算 | 全サブ目標が各自の `count` に到達 |
| `area` | 上記以外で `area` が「任意」「演習」以外 | `area_counts[海域]` を海域ごとに加算 | **全海域**が `count_max` に到達 |
| `counter` | `area` が「任意」または「演習」 | `count` を加算 | `count >= count_max` |

`area` パターンは、`area` を `/` で区切った各海域を別々に数え、全部がそろって達成とする。「どれかの海域で合計 N 回」という任務はこの形では表せない。該当する任務と影響は [sortie-quest.md](sortie-quest.md) の「複数海域の判定」に書いた。

エントリは `ensure_entry` が必要になった時点で作る。あわせて次の補正をする。

- `area` パターンで `area_counts` が空なら、海域ごとのキーを作る。旧 `area_cleared` が真の海域は 1（任務定義の `count` が 0 なら 0）、それ以外は 0。
- `sub_goals` パターンで不足しているサブ目標名のキーを 0 で足す。
- `count_max` を任務定義の `count` にそろえる。

## 出撃戦闘での加算

`api_req_sortie/battleresult` と `api_req_combined_battle/battleresult` を受けたとき、進行中の出撃記録から次を作って `on_battle_result` に渡す。戦闘結果ごとに1回呼ばれる。

| 引数 | 作り方 |
|---|---|
| `map_area_str` | `<海域>-<番号>` に、ゲージ番号が 1〜3 のとき `(1st)` `(2nd)` `(3rd)` を付ける。例 `7-2(2nd)` |
| `rank` | 最後のノードの戦闘ランク。空なら加算処理そのものを行わない |
| `is_boss` | 最後のノードの `event_id == 5` |
| `sunk_enemy_stypes` | 戦闘後 HP が 0 以下の敵艦の艦種。マスターに無い敵艦は除く |

受注中の任務のうち定義があるものだけを対象にし、`area` が「演習」の任務は飛ばす。達成済みのエントリは加算しない。

### 戦闘が任務に合うかの判定（`does_battle_match`）

`sub_goals` 以外のパターンで使う。

1. `boss_only` が真でボス戦でなければ不一致。
2. `rank` が空でなく、実際のランクが下回れば不一致。ランクの大小は `rank_value`（S=5, A=4, B=3, C=2, D=1, E=0、それ以外は -1）で比べる。
3. `area` が「任意」なら一致。「演習」なら不一致。
4. それ以外は `/` 区切りの海域のどれかに `area_matches` で合えば一致。

`area_matches` は完全一致を先に見て、だめならゲージ表記を外した海域（`7-2(2nd)` → `7-2`）で比べる。任務側が `7-2` と書いてあればどのゲージでも合い、`7-2(2nd)` と書いてあれば第2ゲージだけが合う。

### パターン別の加算

- `sub_goals`: サブ目標ごとに、海域（指定があれば）、`boss_only`、`rank` を個別に判定し、合えば上限 `count` まで 1 加算する。
- `area`: `area_counts` のキーを完全一致、次にゲージ表記なしの順で探して 1 加算する。上限は `count_max`。
- `counter`: `enemy_type` があれば、撃沈した敵艦のうち `match_enemy_type` に合う隻数を加算する。無ければ 1 加算する。上限は `count_max`。

`match_enemy_type` の対応:

| `enemy_type` | 対象の艦種 |
|---|---|
| `carrier` | 7, 11, 18 |
| `transport` | 15 |
| `submarine` | 13, 14 |

加算では編成条件を見ていない。条件を満たさない艦隊で出撃しても、海域・ランク・ボスが合えば数える。

## 演習での加算

`api_req_practice/battle_result` を受けると `on_exercise_result` が、受注中で `area` が「演習」の任務について、`rank` の条件を満たせば `count` を 1 加算する。演習任務はすべて `counter` パターンである。

## 変更後の通知

`on_battle_result` / `on_exercise_result` は変更があればその場で `save_progress` し、真を返す。呼び出し側はそのとき次を行う。

1. `notify_sync(state, vec!["quest_progress.json"])` で Google Drive 同期に知らせる。
2. `get_active_progress` で受注中任務の集計を作り、`quest-progress-updated` で送る。

## 手動更新

`update_quest_progress(quest_id, area, count)` が `manual_update` を呼ぶ。任務定義が見つからなければ偽を返して何もしない。

| 引数 | 動作 |
|---|---|
| `area` あり・`count` あり | その海域（またはサブ目標）の回数を、0 以上・上限以下に丸めて設定 |
| `area` あり・`count` なし | 上限が 1 以下なら 0 と 1 を切り替え、それ以外は 1 加算して上限を超えたら 0 に戻す |
| `area` なし・`count` あり | `count` を 0 以上・`count_max` 以下に丸めて設定 |

上限は、`sub_goals` パターンではサブ目標の `count`、それ以外では `count_max`。更新後に達成判定をやり直し、保存する。コマンド側は変更があれば `quest-progress-updated` を送る。

現行の UI はすべて `count` を指定して呼ぶ。`count` なしの切り替え動作を使う画面は無い。

手動更新と `clear_quest_progress` は `notify_sync` を呼ばない。この変更が Google Drive に上がるのは、次に戦闘か演習で進捗が動いたときである。

## フロントへの集計

`get_active_progress` が受注中の任務ごとに `QuestProgressSummary` を作る。`area` が空の定義は対象外。

| フィールド | 内容 |
|---|---|
| `quest_id` / `quest_id_str` | API 番号 / 文字列 ID |
| `area_progress[]` | `{ area, cleared, count, count_max }`。`sub_goals` はサブ目標ごと、`area` は海域ごと、`counter` は空 |
| `count` / `count_max` | カウンタ値と目標 |
| `completed` | 達成フラグ |

エントリがまだ無い任務は 0 で埋めた集計を返す。この関数は旧形式の移行と `count_max` の補正も行い、変更があれば保存する。そのため `get_quest_progress` コマンドは読み取りでも書き込みロックを取る。

## リセット

境界はすべて JST 05:00。`last_reset_time(reset, now)` が直近の境界を返し、エントリの `last_updated` がそれより前ならリセットする。

| `reset` | 直近の境界 |
|---|---|
| `daily` | 今日の 05:00（現在が 05:00 より前なら昨日の 05:00） |
| `weekly` | 上記の日を含む週の月曜 05:00 |
| `monthly` | その月の1日 05:00 |
| `quarterly` | 3・6・9・12月のうち直近の1日 05:00。1〜2月は前年12月 |
| `yearly` | 直近の4月1日 05:00 |
| `once` / `limited` / その他 | リセットしない |

`check_resets` は記録のある全任務を見て、次の順で処理する。任務定義が見つからない ID は `once` として扱う。

1. 通常のリセット: `reset` の境界より古ければ、`count`、`area_counts`、`area_cleared`、`completed` を初期化し、`last_updated` を現在にする。
2. カウンタのリセット: 定義に `counter_reset` があり、未達成で、その境界より古ければ、`count` と `area_counts` だけを初期化する。達成済みなら触らない。

呼ばれるのは次の2か所。

- 起動時（`GameState::new`）
- `api_port/port` を処理するたび（`src-tauri/src/api/port.rs`）

`check_resets` は変更があれば保存するが、`quest-progress-updated` の送信と `notify_sync` は行わない。画面が新しい値になるのは、次に進捗が動いたとき、任務一覧が更新されたとき、または同期データを受け取ったときである。

`yearly` は全任務を4月1日で区切る。ゲームの年次任務は任務ごとに更新月が違うが、その区別は定義データに無い。

## 永続化

- 保存先: アプリのローカルデータフォルダの `sync/quest_progress.json`。パスは `GameStateInner.quest_progress_path` に持つ。
- 形式: `QuestProgressState` を `serde_json::to_string_pretty` で書く。
- `load_progress`: ファイルが無ければ既定値。パースに失敗したら警告を出して既定値に戻す（壊れたファイルは次の保存で上書きされる）。
- `save_progress`: 親フォルダが無ければ作る。失敗はログに出すだけで呼び出し元には返さない。
- 旧配置（データフォルダ直下の `quest_progress.json`）は `src-tauri/src/migration.rs` が `sync/` 配下へ移す。
- Google Drive 同期の対象（`src-tauri/src/drive_sync/mod.rs` の同期対象一覧に `quest_progress.json`）。リモートから受け取ったあとは `drive_sync/engine.rs` の `reload_game_state` が `load_progress` で読み直し、フロントは `drive-data-updated` を受けて `get_quest_progress` を呼び直す。

`clear_quest_progress` は状態を既定値に戻して保存し、空の配列で `quest-progress-updated` を送る。設定タブ（`src/components/settings/SettingsTab.tsx`）から呼ぶ。

## フロントエンド

`App.tsx` が `questProgress: Map<number, QuestProgressSummary>` を持ち、次のときに更新する。

- 起動時に `get_quest_progress`
- `quest-list-updated` を受けたら `get_quest_progress`
- `quest-progress-updated` の内容をそのまま反映
- `drive-data-updated` を受けたら `get_quest_progress`

表示する場所は3つある。

| 場所 | 内容 |
|---|---|
| `SortieQuestChecker` | 選択中の任務の海域別進捗。海域ごとにプルダウン（0〜上限）で直せる |
| `QuestProgressDisplay` | `sub_goals` はサブ目標ごとのプルダウン、`counter` は1つのプルダウン。`area` パターンは何も出さない（`SortieQuestChecker` 側で出すため） |
| `QuestTab`（任務ウィンドウ） | 進捗バーと `count / count_max`、サブ目標の回数。表示だけで編集はできない |

## テスト

`quest_progress` モジュールに単体テストは無い。リセット境界、パターン別の加算、手動更新はいずれも自動テストで確認されていない。

## 未対応・既知の差

- `area` パターンは全海域の達成を求める。合計回数で達成する任務（Bd7、Bw6、Bw7）は海域ごとに目標回数が必要な扱いになる。
- 「出撃」回数を数えるサブ目標（あ号作戦の「出撃」）は、出撃ではなく戦闘結果ごとに加算される。
- 1-6 のゴールは戦闘が無いため、1-6 を含む任務の該当分は自動では進まない。
- `QuestTab` は `area` パターンの任務でも `count / count_max` を出すため、常に 0 のままになる。
- リセット直後に画面へ通知しない（「リセット」の節を参照）。
