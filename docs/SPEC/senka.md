# 戦果の追跡 設計

最終照合: 2026-12-20 / 2cfd838

当月のランキング戦果を、提督経験値・EO 海域のボーナス・任務のボーナスから積み上げて表示する。ゲーム内のランキング画面を開いて自分の順位が載ったページを見ると、その値を復号して基準にし、以後は基準時刻より後の増分だけを足す。

計算式や締切時刻などゲーム側の仕様と出所は [../KNOWLEDGE/senka.md](../KNOWLEDGE/senka.md)。

| ファイル | 役割 |
|---|---|
| `src-tauri/src/senka/mod.rs` | `SenkaTracker`、記録と集計、ボーナス値の表 |
| `src-tauri/src/senka/support.rs` | ランキング月・更新時刻・締切の判定、ファイルの読み書き |
| `src-tauri/src/senka/ranking.rs` | ランキング API の復号（`decrypt_ranking`） |
| `src-tauri/src/senka/tests.rs` | 非戦闘 exp の補完と再読込のテスト |
| `src-tauri/src/api/dto/ranking.rs` | `ApiRankingResponse` / `ApiRankingEntry` |
| `src-tauri/src/api/port.rs` / `battle.rs` / `battle/exercise.rs` / `dispatch.rs` / `parse.rs` | 記録の呼び出し元 |
| `src/components/homeport/HomeportTab.tsx` | 表示 |
| `src/types/senka.ts` | `SenkaSummary` |

`SenkaTracker` は `GameStateInner.senka` に置かれ、`SenkaTracker::new(&data_dir)` が `{data_dir}/sync/senka_log.json` を読む。時刻はすべて JST（`JST_OFFSET = 9 * 3600`）で扱う。

## 1. 保存データ `SenkaData`

`sync/senka_log.json` の中身。

| キー | 内容 |
|---|---|
| `month` | ランキング月。`"2026-12"` の形 |
| `month_start_exp` | その月で最初に見た提督経験値 |
| `last_exp` | 最後に見た提督経験値 |
| `eo_bonus` | 月内の EO ボーナス合計 |
| `quest_bonus` | 月内の任務ボーナス合計 |
| `last_checkpoint` | 最後に通過を記録したランキング更新時刻 |
| `confirmed_senka` | ランキング画面から復号した自分の戦果 |
| `confirmed_cutoff` | その戦果が反映している時刻 |
| `entries` | 記録の一覧（`SenkaLogEntry`） |
| `pending_battle_exp` | 戦闘・演習で記録済みで、まだ母港の経験値と突き合わせていない exp |

`SenkaLogEntry` は `timestamp`（RFC 3339）、`type`、`exp_gain`、`bonus`、`detail` を持つ。値の無いキーは書き出さない。

| `type` | 意味 | 記録する関数 | 集計 |
|---|---|---|---|
| `exp` | 提督経験値の増分 | `add_battle_exp`、`update_experience` | 足す |
| `eo` | EO ボーナス | `add_eo_bonus` | 足す |
| `quest` | 任務ボーナス | `add_quest_bonus` | 足す |
| `eo_cutoff` | 月末 22:00 以降の EO（無効） | `add_eo_bonus` | 足さない |
| `quest_late` | 月末 14:00 以降の任務 | `add_quest_bonus` | 足さない |
| `checkpoint` | ランキング更新時刻の通過 | `check_checkpoint` | 足さない |
| `ranking_confirmed` | ランキング画面での確認 | `confirm_ranking` | 足さない |

## 2. 集計

### 2.1 合計 `total_senka`

- 確認済み（`confirmed_senka` と `confirmed_cutoff` の両方がある）:
  `confirmed_senka + (cutoff より後の exp 合計) × 7 / 10000 + (cutoff より後の eo 合計) + (cutoff より後の quest 合計)`
- 未確認:
  `(last_exp − month_start_exp) × 7 / 10000 + eo_bonus + quest_bonus`

「cutoff より後」は `gains_after_cutoff` が `entries` の `timestamp` を `confirmed_cutoff` と文字列のまま比べて決める。

### 2.2 フロントへ渡す `SenkaSummary`

| フィールド | 確認済みのとき | 未確認のとき |
|---|---|---|
| `total` | 2.1 の合計 | 2.1 の合計 |
| `exp_senka` | cutoff 後の exp × 7 / 10000 | 月間 exp × 7 / 10000 |
| `eo_bonus` | cutoff 後の EO | `eo_bonus` |
| `quest_bonus` | cutoff 後の任務 | `quest_bonus` |
| `monthly_exp_gain` | cutoff 後の exp | 月間 exp |
| `tracking_active` | `month_start_exp` があるか | 同左 |
| `next_checkpoint` | 次の 03:00 か 15:00（RFC 3339） | 同左 |
| `checkpoint_crossed` | 今回の更新で更新時刻を越えたか | 同左 |
| `eo_cutoff_active` | 月末日の 22:00 以降か | 同左 |
| `quest_cutoff_active` | 月末日の 14:00 以降か | 同左 |
| `confirmed_senka` / `confirmed_cutoff` | 保存値 | `null` |
| `is_confirmed_base` | `true` | `false` |

## 3. 記録の入口

### 3.1 母港 `api_port/port` → `update_experience(hq_exp)`

`api_basic.api_experience` が数値ならその値、配列なら先頭を使う。0 より大きいときだけ呼ぶ。戻り値は `(changed, checkpoint_crossed)`。

1. 現在のランキング月が `month` と違えば `reset_month` で新しい月を始めて終わる（`month_start_exp` と `last_exp` を現在値にし、他は空にする）。
2. `month_start_exp` が無ければ現在値を基準にし、`pending_battle_exp` を 0 にして終わる。
3. `delta = current_exp − last_exp` を出し、`last_exp` を更新する。
4. `non_battle = delta − pending_battle_exp`。`delta > 0` かつ `non_battle > 0` なら、`exp` の記録を `non_battle` で足す（`detail` は `非戦闘 提督exp+N (遠征・任務等)`）。`non_battle < 0` なら警告ログだけ出す。
5. `pending_battle_exp` を 0 にする。
6. `check_checkpoint` で更新時刻の通過を調べる。
7. 変化（`delta > 0` か、消した `pending_battle_exp` が 0 でない）か通過があれば保存する。

呼び出し元は必ず `summary_with_checkpoint(checkpoint_crossed)` を `senka-updated` で emit し、変化か通過があれば同期を通知する。

### 3.2 戦闘 `battleresult` → `add_battle_exp` / `add_eo_bonus`

`api/battle.rs` が `api_data` から読む。

- `api_get_exp > 0`: `add_battle_exp(exp, "{map_area}-{map_no}")`。
- `api_get_exmap_rate > 0`: `add_eo_bonus(rate, "{map_area}-{map_no}")`。値は数値でも数字の文字列でも読む。

`add_battle_exp` は `exp` の記録を足し、`pending_battle_exp` に加える。現在のランキング月が `month` と違うときは記録しない（次の母港で月が切り替わり、その時点の経験値が新しい月の基準になる）。

`add_eo_bonus` は月末日の 22:00 以降なら `eo_cutoff` の記録だけを残す。それ以外は `eo_bonus` に加えて `eo` の記録を足す。

### 3.3 1-6 のゴール `api_req_map/next`

1-6 は戦闘結果を経ずにクリアするので、`api_event_id == 9` かつ出撃中の海域が 1-6 のとき、`eo_bonus_for_map(1, 6)`（75）を `add_eo_bonus` に渡す。`eo_bonus_for_map` の他の海域の値は、現在どこからも参照されていない。

### 3.4 演習 `api_req_practice/battle_result`

`api_get_exp > 0` なら `add_battle_exp(exp, "演習")`（`api/battle/exercise.rs`）。

### 3.5 任務 `api_req_quest/clearitemget` → `add_quest_bonus`

`parse.rs` の `extract_senka_from_clearitemget` が `api_bounus` の各要素を見て、`api_type == 18` のものについて `senka_item_bonus(api_item.api_id) × api_count`（`api_count` が無ければ 1）を合計する。合計が正なら `dispatch.rs` が `add_quest_bonus(bonus, quest_id)` を呼ぶ。`quest_id` はリクエストの `api_quest_id`。

`senka_item_bonus` の対応表:

| ID | 値 | ID | 値 | ID | 値 |
|---|---|---|---|---|---|
| 895 | 440 | 903 | 300 | 910 | 400 |
| 896 | 50 | 904 | 165 | 911 | 250 |
| 897 | 11 | 905 | 175 | 912 | 315 |
| 898 | 800 | 907 | 210 | 913 | 340 |
| 900 | 200 | 908 | 215 | 914 | 160 |
| 901 | 350 | 909 | 330 | | |
| 902 | 180 | | | | |

表に無い ID は警告ログを出して 0 とする。

`add_quest_bonus` は月末日の 14:00 以降なら `quest_late` の記録だけを残す。それ以外は `quest_bonus` に加えて `quest` の記録を足す。

### 3.6 ランキング `api_req_ranking/mxltvkpyuklh` → `confirm_ranking`

1. 提督名を `sortie.last_port_summary.admiral_name` から取る。空なら復号しない。
2. `decrypt_ranking(&ranking_data, &admiral_name)` で復号する（4章）。
3. 自分の行が見つかれば `confirm_ranking(senka)` を呼ぶ。見つからなければ何も変えない。

`confirm_ranking` は `confirmed_senka` に戦果、`confirmed_cutoff` に `ranking_data_cutoff(now)` を入れ、`ranking_confirmed` の記録を足す。

| 確認した時刻 | `confirmed_cutoff` |
|---|---|
| 15:00 以降 | 当日 14:00 |
| 03:00〜14:59 | 当日 02:00 |
| 00:00〜02:59 | 前日 14:00 |

自分の順位が載っているページを開かない限り、確認済みにはならない。

## 4. ランキングの復号（`ranking.rs`）

`ApiRankingEntry` のキーと意味:

| キー | 意味 |
|---|---|
| `api_mxltvkpyuklh` | 順位 |
| `api_mtjmdcwtvhdr` | 提督名 |
| `api_wuhnhojjxmke` | 暗号化された戦果 |
| `api_itslcqtmrxtf` | 暗号化された甲種勲章数 |
| `api_itbrdpdbkynm` | コメント |

手順:

1. 各行の鍵を `POSSIBLE_RANK[順位 % 13]` で決める。
   `POSSIBLE_RANK = [8931, 1201, 1156, 5061, 4569, 4732, 3779, 4568, 5695, 4619, 4912, 5669, 6586]`
2. ユーザー鍵の候補を絞る。最初の有効な行（順位と戦果値がともに正）で 10〜99 を試し、`戦果値 / 鍵 / ユーザー鍵 − 91` が 0 以上の整数（誤差 1e-6 以内）になるものを残す（`check_rate`）。以後の行で同じ条件を満たさない候補を外す。
3. 候補が無ければ空の結果を返す。残っていれば最後の候補（最大値）を使う。
4. 各行を復号する。
   - 戦果 = `floor(戦果値 / 鍵 / ユーザー鍵) − 91`
   - 甲種勲章数 = `勲章値 / (鍵 + 1853) − 157`
   - どちらも負なら 0 にする。
5. 提督名が一致した行の戦果を自分の戦果として返す。

フィクスチャ `src-tauri/tests/fixtures/samples/api_req_ranking_mxltvkpyuklh.json`（81〜90位の10行）では、手順2 のあと候補が3つ残る。

## 5. 時刻の判定（`support.rs`）

| 関数 | 判定 |
|---|---|
| `current_ranking_month` | 月末日の 22:00 以降は翌月、それ以外は当月 |
| `get_recent_checkpoints` | 前日 15:00、当日 03:00、当日 15:00 |
| `next_checkpoint_iso` | 当日 03:00、当日 15:00、翌日 03:00 のうち、現在より後で最初のもの |
| `ranking_data_cutoff` | 3.6 の表 |
| `is_eo_cutoff` | 月末日かつ 22 時以降 |
| `is_quest_cutoff` | 月末日かつ 14 時以降 |

`check_checkpoint` は `get_recent_checkpoints` の3時刻を古い順に見て、`last_checkpoint` より後で現在以前のものがあれば、それを `last_checkpoint` にして `checkpoint` の記録を足す。1回の呼び出しで記録するのは1件。呼ばれるのは母港（`update_experience`）のときだけ。

## 6. 保存と同期

- `save_senka_data` が整形した JSON でファイル全体を書き直す。書くのは `update_experience`（変化か通過があるとき）、`add_battle_exp`、`add_eo_bonus`、`add_quest_bonus`、`confirm_ranking`、`reset_month`。
- `load_senka_data` は、ファイルの `month` が現在のランキング月と違うとき、読めないとき、ファイルが無いときに、空のデータで始める。
- `SYNC_TARGETS` に `senka_log.json` がある。記録の呼び出し元が `notify_sync(state, vec![SenkaTracker::sync_path()])` を呼ぶ。
- Drive からのダウンロード後は `drive_sync/engine.rs` が `state.senka.reload()` で読み直し、`senka-updated` を emit する。詳細は [drive-sync.md](./drive-sync.md)。

## 7. イベント

| イベント | ペイロード | 発火 |
|---|---|---|
| `senka-updated`（`events::SENKA_UPDATED`） | `SenkaSummary` | 母港、戦闘結果（exp か EO があるとき）、1-6 ゴール、演習結果、任務達成（戦果があるとき）、ランキング確認、同期後の再読込 |

`checkpoint_crossed` が真になるのは母港からの emit だけ。戦果用の Tauri コマンドは無く、フロントはイベントで初めて値を受け取る。

## 8. 表示（`HomeportTab.tsx`）

`App.tsx` が `senka-updated` を受けて保持し、`checkpoint_crossed` が真なら10秒間だけ通知を出す。

- `tracking_active` が偽のあいだは何も出さない。
- 確認済み: `戦果:{total}` と内訳 `({confirmed_senka}+{exp_senka}+EO{eo_bonus}+任{quest_bonus})`。EO と任務は 0 より大きいときだけ出す。ツールチップに確認値と反映時刻、追加経験値、追加 EO、追加任務。
- 未確認: `戦果:ランキング画面で確認してください`。推計値（`total`）は計算しているが表示しない。
- 通知: 確認済みで更新時刻を越えたとき `ランキング更新を通過しました - ランキング画面で戦果を再確認してください`。

`eo_cutoff_active`、`quest_cutoff_active`、`next_checkpoint` は `SenkaSummary` に入っているが、画面では使っていない。

## 9. テスト（`senka/tests.rs`）

- 戦闘 exp と母港の増分が同じなら、追加の記録を作らない。
- 母港の増分が戦闘 exp より多ければ、差を非戦闘 exp として記録する。
- 戦闘の記録が無い母港の増分は、全額を記録する。
- 母港の増分が戦闘 exp より少なくても、負の記録を作らず `pending_battle_exp` を 0 に戻す。
- `reload` が、同期で書き換えられたファイルの値を読む。

復号（`decrypt_ranking`）、月境界、締切、更新時刻の通過にはテストが無い。`api/tests.rs` の `test_parse_ranking` はフィクスチャが読めることだけを確かめる。
