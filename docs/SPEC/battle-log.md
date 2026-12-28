# 出撃記録（戦闘ログ）設計

最終照合: 2026-12-28 / v0.6.0

出撃1回を1件の `SortieRecord` として記録する。`api_req_map/start` で作り、戦闘結果のたびに最終マスへ `BattleDetail` を付け、`api_port/port` で閉じる。記録は出撃開始・マス移動・戦闘結果・帰投の各時点で JSON に書き出す。

戦闘情報オーバーレイ・大破警告・陣形ヒント・ミニマップの表示位置とウィンドウ構成は [overlay.md](./overlay.md) に書く。本書は「どの API のどの値から何を作るか」までを扱う。API 値の意味は [../KNOWLEDGE/battle.md](../KNOWLEDGE/battle.md)。

## 1. 構成

| ファイル | 役割 |
|---|---|
| `src-tauri/src/battle_log/mod.rs` | 型定義、`BattleLogger`、出撃開始・マス移動・帰投、基地空襲の読み取り |
| `src-tauri/src/battle_log/parser.rs` | 昼戦・夜戦・戦闘結果の処理、敵の HP 計算 |
| `src-tauri/src/battle_log/friendly_hp.rs` | 味方の HP 計算とダメコンの消費 |
| `src-tauri/src/battle_log/storage.rs` | 出撃記録の保存・読み込み・日付検索・中断記録の修復 |
| `src-tauri/src/battle_log/raw.rs` | 全 API の生ログ書き出しと秘匿項目の伏せ字 |
| `src-tauri/src/api/battle.rs` | 戦闘系エンドポイントの振り分けと副作用（`process_battle`） |
| `src-tauri/src/api/battle/escape.rs` | 退避艦の特定（`ship_ids`） |
| `src-tauri/src/api/battle/exercise.rs` | 演習結果（`process_exercise_result`） |
| `src-tauri/src/api/dto/battle.rs` | `ApiBattleResponse` / `ApiMapNextResponse` / `ApiBattleResultResponse` |
| `src/components/battle/` | 出撃記録タブ（一覧・詳細・経路図） |
| `src/types/battle.ts` | フロント側の型 |

`BattleLogger` は `GameStateInner.sortie.battle_logger`（`api/models/mod.rs` の `SortieState`）に置かれる。`GameState::new` が次の引数で生成する。

```
BattleLogger::new(
    sync_dir.join("battle_logs"),
    sync_dir.join("raw_api"),
    data_dir.join("local").join("raw_api_enabled"),
)
```

`data_dir` は `dirs::data_local_dir()` に `tauri.conf.json` の `identifier`（`com.eo.kancolle-browser`）を足したもの（`lib.rs`）。Windows では `%LOCALAPPDATA%\com.eo.kancolle-browser`。

## 2. BattleLogger の状態

| フィールド | 内容 |
|---|---|
| `active_sortie: Option<SortieRecord>` | 進行中の出撃。無ければ出撃していない |
| `pending_battle: Option<PendingBattle>` | 戦闘 API を受けてから結果が届くまでの中間データ |
| `completed: Vec<SortieRecord>` | 完了済みの記録。新しい順、メモリ上は最大200件 |
| `save_dir` | 出撃記録の保存先（`sync/battle_logs`） |
| `raw_dir` | 生ログの保存先（`sync/raw_api`） |
| `raw_enabled_path` | 生ログ ON/OFF の保存ファイル（`local/raw_api_enabled`） |
| `raw_enabled` | 生ログ保存の ON/OFF |
| `raw_seq` | 生ログの連番。プロセス起動時に 0 から始まり、出撃をまたいでも戻さない |

状態は3つ。

| 状態 | 条件 | 次へ進む API |
|---|---|---|
| 待機 | `active_sortie = None` | `api_req_map/start` → 出撃中 |
| 出撃中 | `active_sortie = Some`、`pending_battle = None` | 昼戦・夜戦 API → 戦闘中、`api_req_map/next` → 出撃中のまま、`api_port/port` → 待機 |
| 戦闘中 | `pending_battle = Some` | 夜戦 API → 戦闘中のまま、`battleresult` → 出撃中 |

`active_sortie` が `None` のとき、`on_battle` / `on_midnight_battle` / `on_battle_result` / `on_map_next` は何もしない。アプリを出撃の途中で起動した場合、その出撃は記録されない。

## 3. エンドポイントの振り分け

`api/parse.rs` は `battle::is_battle_endpoint` に当たる API を `ParsedApi::Battle` にし、`api/dispatch.rs` が `battle::process_battle` を呼ぶ。`is_battle_endpoint` は次の接頭辞で判定する。

- `/kcsapi/api_req_map/`
- `/kcsapi/api_req_sortie/`
- `/kcsapi/api_req_battle_midnight/`
- `/kcsapi/api_req_combined_battle/`

`api_req_map/select_eventmap_rank` は接頭辞が一致するが、`parse.rs` で先に別の分岐へ入るので `process_battle` には来ない。

| 分類 | エンドポイント | 呼ぶ処理 |
|---|---|---|
| 出撃開始 | `api_req_map/start` | `on_sortie_start` |
| マス移動 | `api_req_map/next` | `on_map_next` |
| 昼戦 | `api_req_sortie/{battle, airbattle, ld_airbattle, ld_shooting, night_to_day}` | `on_battle` |
| 昼戦（連合） | `api_req_combined_battle/{battle, battle_water, each_battle, each_battle_water, ec_battle, airbattle, ld_airbattle, ld_shooting}` | `on_battle` |
| 夜戦 | `api_req_battle_midnight/{battle, sp_midnight}` | `on_midnight_battle` |
| 夜戦（連合） | `api_req_combined_battle/{midnight_battle, sp_midnight, ec_midnight_battle, ec_night_to_day}` | `on_midnight_battle` |
| 退避の確定 | `api_req_sortie/goback_port`、`api_req_combined_battle/goback_port` | 退避艦の確定（5.4） |
| 戦闘結果 | `api_req_sortie/battleresult`、`api_req_combined_battle/battleresult` | `on_battle_result` |
| 帰投 | `api_port/port`（`api/port.rs` の `process_port`） | `on_port` |

上記以外の戦闘系 API はログに `Unhandled battle endpoint` と出すだけ。演習の `api_req_practice/battle` と `api_req_practice/midnight_battle` は `parse.rs` で `ParsedApi::LogOnly` にしており、出撃記録には入らない。演習結果 `api_req_practice/battle_result` だけを `process_exercise_result` が処理する（7章）。

## 4. 出撃記録の組み立て

### 4.1 出撃開始 `on_sortie_start`

| 作る値 | 元の値 |
|---|---|
| `map_area` / `map_no` | リクエストの `api_maparea_id` / `api_mapinfo_no`（無ければ 0） |
| `fleet_id` | リクエストの `api_deck_id`（無ければ 1） |
| `map_display` | `"{map_area}-{map_no}"` |
| `ships` | `profile.fleets[fleet_id - 1]` の各艦。`ShipInfo` の名前・`ship_id`・`lv`・`stype`、装備は `PlayerSlotItem` の `slotitem_id`（`id`）・`level`（`rf`）・`alv`（`mas`）。補強増設は `slot_ex` |
| 最初のマス | レスポンスの `api_no` / `api_color_no` / `api_event_id`。`api_no > 0` のときだけ追加 |
| `gauge_num` | レスポンスの `api_eventmap.api_gauge_num`。無ければ `mapinfo_gauges[map_area * 10 + map_no]` |
| `is_combined` | `profile.combined_flag > 0` かつ第1艦隊での出撃。連合を組んだまま第3・第4艦隊で出たときは偽 |
| `id` | 出撃開始時刻の `%Y%m%d_%H%M%S` |

- `ships` は出撃した1艦隊分だけを持つ。連合艦隊でも第2艦隊の艦は入らない。
- `mapinfo_gauges` は `api_get_member/mapinfo` の各海域の `api_gauge_num`（1以上）を持つ（`parse.rs`）。保存済みの出撃記録24件（1-5、6-5、7-1）はすべて `gauge_num = 1` で、ゲージが1本の海域でも値が入る。
- 生成直後に保存し、`pending_battle` を空にする。

### 4.2 マス移動 `on_map_next`

`ApiMapNextResponse` の `api_no` / `api_color_no` / `api_event_id` から `BattleNode` を追加する。`api_no <= 0` なら追加しない。レスポンスに `api_destruction_battle` があれば基地空襲の結果を `base_air_defense` に入れる（`parse_base_air_defense`）。

| `BaseAirDefenseResult` | 元の値 |
|---|---|
| `occurred_at` | 受信時刻 |
| `air_superiority` | `api_stage1.api_disp_seiku` |
| `friendly_plane_count` | `[api_stage1.api_f_count, api_stage1.api_f_lostcount]` |
| `enemy_plane_count` | `[api_stage1.api_e_count, api_stage1.api_e_lostcount]` |
| `lost_kind` | `api_destruction_battle.api_lost_kind` |

`api_stage1` は `find_air_stage1` が `api_destruction_battle` の中を再帰的に探し、`api_disp_seiku` を持つ最初のものを使う。マスを追加したら、その場で保存する。

### 4.3 昼戦 `on_battle`

`PendingBattle` を新しく作り、それまでの中間データを置き換える。

| 作る値 | 元の値 |
|---|---|
| `formation` | `api_formation` の先頭3要素 |
| `friendly_hp_before` | `api_f_nowhps` と `api_f_maxhps` を組にしたもの |
| `enemy_hp_before` | `api_e_nowhps` と `api_e_maxhps` |
| `enemy_ship_ids` | `api_ship_ke` のうち 0 より大きい値 |
| `enemy_ship_levels` | `api_ship_lv` そのまま |
| `enemy_ship_slots` | `api_eSlot` の各艦から 0 以下を除いたもの |
| `air_battle` | `api_kouku.api_stage1` の `api_disp_seiku`、`[api_f_count, api_f_lostcount]`、`[api_e_count, api_e_lostcount]`（`extract_air_battle`）。`api_kouku` が無いか null なら `None` |
| `midnight_flag` | `api_midnight_flag == 1` |
| `friendly_hp_after` / `enemy_hp_after` | 4.6 の計算結果。0 未満は 0 にする |
| `raw_battle_json` | レスポンスの `api_data` 全体 |

### 4.4 夜戦 `on_midnight_battle`

- `pending_battle` が無いとき（夜戦から始まる戦闘）は、陣形・戦闘前 HP・敵艦 ID・敵レベルを夜戦レスポンスから作る。この経路では `api_eSlot` を読まないので、敵装備は空になる。
- `had_night_battle = true` にする。
- 夜戦レスポンスの `api_f_nowhps` / `api_e_nowhps` を起点に `api_hougeki` のダメージを引き、`friendly_hp_after` / `enemy_hp_after` を置き換える。
- `raw_midnight_json` に `api_data` を入れる。

### 4.5 戦闘結果 `on_battle_result`

`pending_battle` を取り出し（無ければ空の既定値）、`BattleDetail` を作って最終マスの `battle` に入れ、保存する。

| `BattleDetail` | 元の値 |
|---|---|
| `rank` | `api_win_rank`。無ければ `"-"` |
| `enemy_name` | `api_enemy_info.api_deck_name` |
| `mvp` | `api_mvp`（1始まり） |
| `base_exp` | `api_get_base_exp` |
| `ship_exp` | `api_get_ship_exp` そのまま（先頭と空き枠に `-1` が入る） |
| `drop_ship` / `drop_ship_id` | `api_get_flag[1] == 1` のとき、`api_get_ship.api_ship_name` / `api_ship_id`。名前が無ければマスターの艦名 |
| `enemy_ships` | `enemy_ship_ids` の順に、レベル・マスター艦名・装備を合わせる。レベル配列や装備配列のほうが長いときは、差の分だけ先頭をずらして読む |
| `friendly_hp` / `enemy_hp` | 戦闘前と戦闘後を同じ添字で組にした `HpState { before, after, max }` |
| `night_battle` | `had_night_battle || midnight_flag` |
| `raw_battle` | 昼夜両方あれば `{ "day": …, "night": … }`、片方だけならその `api_data` |
| `raw_result` | 戦闘結果レスポンスの `api_data` |

`night_battle` は「夜戦をした」か「夜戦へ進めた」のどちらかで真になる。夜戦を選ばずに終えた戦闘でも真になる。

### 4.6 HP 計算

**味方**（`FriendlyHp`）: 開始 HP は `api_f_nowhps` と、連合艦隊なら `api_f_nowhps_combined`。攻撃を戦闘の順に当て、HP が 0 になるたびにダメコンを 1 個使って復活させる（手順は [../KNOWLEDGE/overlay.md](../KNOWLEDGE/overlay.md)）。戦闘前の装備は `load_damage_control` で受け取り、残りを昼戦から夜戦へ引き継ぐ。昼戦・夜戦とも同じ処理で、あるキーだけを引く。

| キー | 読む値 | 添字の扱い |
|---|---|---|
| `api_injection_kouku`・`api_kouku`・`api_kouku2` | `api_stage3.api_fdam`、随伴艦は `api_stage3_combined.api_fdam` | 0 から。随伴艦は +6 |
| `api_opening_atack`・`api_raigeki` | `api_fdam` | 0 から。随伴艦は 6 から続く |
| `api_opening_taisen`・`api_hougeki1`〜`3`・`api_hougeki`・`api_n_hougeki1`〜`2` | 砲撃形式 | 随伴艦は 6 から |

本隊が 6 隻未満でも随伴艦の番号は 6 から始まる。記録（`friendly_hp`）には空きを詰めて、本隊・随伴艦の順に並べる。

実記録との照合（2026-12-28、`battle_log/parser/tests.rs`）: 次の応答でゲームが返した HP と比べ、手元の出撃 437 隻は全部一致。ElectronicObserver の試験データの出撃 1912 隻（うち随伴艦 380 隻）は、応急修理で復活した 1 隻（同じ戦闘が 2 回収録）を除いて一致した。

**敵**（`calculate_enemy_hp_after`）: 次の順で引く。

| 順 | キー | 読む値 | 添字の扱い |
|---|---|---|---|
| 1 | `api_kouku`・`api_kouku2` | `api_stage3.api_edam` | 0 から |
| 2 | `api_kouku_combined` | 同上 | +6 |
| 3 | `api_opening_atack` | `api_edam` | 0 から |
| 4 | `api_opening_taisen` | 砲撃形式 | 下記 |
| 5〜7 | `api_hougeki1` 〜 `api_hougeki3` | 砲撃形式 | 下記 |
| 8 | `api_raigeki` | `api_edam` | 0 から |
| 9 | `api_raigeki_combined` | 同上 | +6 |

砲撃形式（`Fleet::shelling` / `apply_hougeki_damage_enemy`）:

- `api_at_eflag` があるとき: `1` の行は味方が受ける攻撃、`0` の行は敵が受ける攻撃。`api_df_list[i][k]` を 0 始まりの添字として `api_damage[i][k]` を引く。
- `api_at_eflag` が無いとき: 添字 1〜6 を味方、7〜12 を敵として読む（1始まり）。
- ダメージは小数を切り捨てて整数にする。添字が HP 配列の範囲外なら無視する。

敵の夜戦は `api_hougeki` だけを同じ砲撃形式で引く。

計算に入れていないもの（コードに処理が無い）:

- 敵: `api_air_base_attack` / `api_air_base_injection`（基地航空隊）、`api_injection_kouku`（噴式）、`api_support_info` / `api_n_support_info`（支援艦隊）、`api_friendly_battle` / `api_friendly_kouku`（友軍艦隊）、`api_n_hougeki1` / `api_n_hougeki2`、敵連合艦隊の随伴（`api_e_nowhps_combined`、`api_stage3_combined`）

これらが発生した戦闘では、記録上の敵の戦闘後 HP が実際より多く残る。影響は 11章。

## 5. 戦闘結果の副作用（`api/battle.rs` の `process_battle`）

### 5.1 出撃開始時

- `pending_escape_ship_ids` と `escaped_ship_ids` を空にする。
- 基地航空隊の攻撃履歴を消す（[air-corps.md](./air-corps.md)）。
- `sortie-start`（`{ "in_sortie": true }`）と `sortie-update` を emit する。
- ミニマップを更新し、最初のマスに記憶済みの陣形があれば陣形ヒントを出す（表示は [overlay.md](./overlay.md)）。

### 5.2 マス移動時（大破進撃の判定）

設定 `taiha_alert_enabled` が ON のとき、`on_map_next` の前に判定する。

- 対象の艦隊: 連合艦隊なら `profile.fleets[0]` と `[1]`、通常は `fleet_id - 1`。
- 大破: `maxhp > 0` かつ `hp / maxhp <= 0.25` かつ `hp > 0`。
- 対象から外す艦: 連合艦隊の第2艦隊旗艦（`is_taiha_warning_exempt`）、`escaped_ship_ids` に入っている艦、装備または補強増設にマスターの `icon_type == 14` を持つ艦。
- 該当艦が1隻でもあれば、`game-overlay` に艦名の配列を渡して警告を出す（表示は [overlay.md](./overlay.md)）。警告を出したマスでは陣形ヒントを出さない。

判定に使う `hp` は `profile.ships` の値で、5.3 の反映か、その後に届く艦データ API の値になる。

そのあと `pending_escape_ship_ids` を空にする（退避を選ばずに進んだ扱い）。`on_map_next` のあと `sortie-update` を emit する。`api_event_id == 9` かつ 1-6 のときは EO 戦果を加える（[senka.md](./senka.md)）。

### 5.3 昼戦・夜戦時

- `api_data` を `BattleAirBaseAttacks` として読み、基地航空隊の攻撃波を反映する（[air-corps.md](./air-corps.md)）。昼戦のみ。
- `api_formation[0] > 0` なら、選んだ陣形と `api_smoke_type` を `formation_memory` に保存し、`formation_memory.json` の同期を通知する。昼戦のみ。
- 陣形ヒントを消し、戦闘情報オーバーレイを出す。昼戦は `api_formation[2]`・`api_kouku.api_stage1.api_disp_seiku`・基地航空隊の波を渡す。夜戦はエンドポイント名に `sp_midnight` か `ec_night_to_day` を含むときだけ、`api_formation[2]` を渡す。

### 5.4 戦闘結果時

順に行う。

1. `on_battle_result` で `BattleDetail` を付ける。
2. 退避候補を求める。`api_escape.api_escape_idx` と `api_tow_idx` の値（1始まりの位置）を艦の ID に直し、`pending_escape_ship_ids` に入れる（`escape::ship_ids`）。連合艦隊では各艦隊を6枠として数える。`goback_port` が届いたら `escaped_ship_ids` へ移す。
3. 戦闘後 HP を `profile.ships` に書く。通常は `friendly_hp[i]` を出撃艦隊の i 番艦へ。連合艦隊では第2艦隊の i 番艦に `friendly_hp[第1艦隊の隻数 + i]` を当てる。
4. `last_port_summary` の艦 HP も同じ規則で書き換え、`port-data` を再 emit する。
5. 任務進捗を更新する。海域は `"{map_area}-{map_no}"` に `gauge_num` が 1〜3 のとき `(1st)` `(2nd)` `(3rd)` を付けた文字列、ボス判定は最終マスの `event_id == 5`、ランクは `BattleDetail.rank`。撃沈艦種は `enemy_hp[i].after <= 0` の敵艦の `stype`。変化があれば `quest_progress.json` の同期を通知し `quest-progress-updated` を emit する（詳細は [quest-progress.md](./quest-progress.md)）。
6. イベント海域ゲージの暫定値を出す（`apply_provisional_event_gauge`）。`gauge_type == 2` かつ最終マスの `event_id == 5` のとき、`enemy_hp[0]` の減少分を `event_map_statuses` の `current_hp` から引き、`provisional = true` にして `event-map-updated` を emit する。輸送ゲージ（`gauge_type == 3`）は対象外。次の `mapinfo` で正しい値に置き換わる。
7. 戦果を記録する。`api_get_exp` が正なら提督経験値、`api_get_exmap_rate` が正なら EO 戦果（[senka.md](./senka.md)）。
8. `sortie-update` を emit し、ミニマップを更新する。

### 5.5 帰投時（`api/port.rs` の `process_port`）

出撃中なら `on_port` を呼ぶ。`end_time` を入れて保存し、`completed` の先頭へ入れて200件に切り詰める。`battle_logs/{id}.json` の同期を通知し、`sortie-complete` を emit し、ミニマップと戦闘情報オーバーレイを隠す。

## 6. イベントとコマンド

| イベント | 発火 | ペイロード |
|---|---|---|
| `sortie-start` | 出撃開始 | `{ "in_sortie": true }` |
| `sortie-update` | 出撃開始、マス移動、戦闘結果 | `SortieRecordSummary` |
| `sortie-complete` | 帰投 | `SortieRecordSummary` |
| `port-data` | 戦闘結果（HP 反映後） | 母港サマリー |

`sortie-start` は `battle.rs` に文字列で直接書かれており、`events.rs` と `src/constants.ts` の一覧には無い。フロントに購読箇所は無い。

`SortieRecordSummary` は `SortieRecord` から `is_combined` を除き、`raw_battle` / `raw_result` を外し（`BattleNode::without_raw`）、時刻を `%Y-%m-%d %H:%M:%S` の文字列にしたもの。

| コマンド（`commands.rs`） | 引数 | 動作 |
|---|---|---|
| `get_battle_logs` | `limit?` `offset?` `date_from?` `date_to?` | 日付が両方あればディスクを検索（`get_records_by_date_range`）。無ければメモリの `completed` から `limit`（既定50）件。戻り値は `{ records, total }` |
| `clear_battle_logs` | なし | `completed` を空にし、`sync/battle_logs` を消して作り直す |
| `set_raw_api_enabled` | `enabled` | 生ログの ON/OFF を保存して切り替える |
| `get_raw_api_enabled` | なし | 現在の ON/OFF |
| `clear_raw_api` | なし | `sync/raw_api` を消して作り直す |

## 7. 演習結果（`process_exercise_result`）

`api_req_practice/battle_result` で次を行う。出撃記録には入れない。

- `practice_alert::record_exercise` で演習の実施時刻を記録する。
- `api_get_exp > 0` なら `senka.add_battle_exp(exp, "演習")` を呼び、`senka-updated` を emit する。
- `quest_progress::on_exercise_result` に `api_win_rank` を渡し、変化があれば `quest-progress-updated` を emit する。

## 8. 保存

### 8.1 出撃記録

- 場所: `{data_dir}/sync/battle_logs/{id}.json`（例 `20261219_214025.json`）。整形した JSON で、毎回ファイル全体を書き直す。
- 保存する時点: 出撃開始、マス移動、戦闘結果、帰投、中断記録の修復。
- 時刻は RFC 3339（例 `2026-12-19T21:40:25.570231800+09:00`）。出撃中は `end_time` が `null`。
- 装備の `rf` は 0 のとき、`mas` と `slot_ex` と `base_air_defense` は値が無いとき、キーごと省く。
- `raw_battle` と `raw_result` を含むので、保存済み24件は1件 8〜53 KB。

トップレベルのキー: `id` `fleet_id` `map_area` `map_no` `map_display` `ships` `nodes` `start_time` `end_time` `is_combined` `gauge_num`。型は `battle_log/mod.rs` の `SortieRecord` / `SortieShip` / `SlotItemSnapshot` / `BattleNode` / `BattleDetail` / `HpState` / `EnemyShip` / `AirBattleResult` / `BaseAirDefenseResult`。

### 8.2 読み込み

- 起動時（`load_from_disk`）: フォルダ内の `.json` をすべて読み、旧形式を変換し、`start_time` の新しい順に並べて200件に切る。読めないファイルは警告を出して飛ばす。
- 日付検索（`get_records_by_date_range`）: ファイル名の先頭8文字（`YYYYMMDD`）が範囲内のものだけを、ファイル名の新しい順に読む。件数の上限は無い。出撃中のファイルも含まれる。
- 同期後（`reload_from_disk`）: `drive_sync/engine.rs` がダウンロード後に呼ぶ。読み直してから中断記録を修復する。

### 8.3 中断記録の修復（`fix_interrupted_records`）

`completed` の中で `end_time` が無く、進行中の出撃でもない記録に、ファイルの更新時刻（取れなければ `start_time`）を `end_time` として入れ、保存し直す。起動時と同期後に動く。

### 8.4 旧形式の変換（`BattleNode::migrate_legacy`）

古い記録はマスに `rank` `enemy_name` `drop_ship` `drop_ship_id` `mvp` `base_exp` `friendly_hp_before` `friendly_hp_after` `formation` を直接持つ。`battle` が無く `rank` があるマスを `BattleDetail` に組み替える。敵艦・敵 HP・航空戦・艦別経験値は空になる。旧キーは書き出さない。

### 8.5 同期

`drive_sync/mod.rs` の `SYNC_TARGETS` に `battle_logs`（フォルダ）と `raw_api`（フォルダ）がある。出撃記録は帰投時にだけ同期を通知する。詳細は [drive-sync.md](./drive-sync.md)。

## 9. 生 API ログ

出撃に限らず、受信した全 API を1件1ファイルで残す開発者向け機能。既定は OFF。

- 処理の流れ（`api/mod.rs` の `ApiDispatcher::start`）: 受信順に1件ずつ、`allocate_raw_api_filename` でファイル名を決め（状態ロック中、I/O なし）、ロックを外して `battle_log::save_raw_api_to_disk`（`raw.rs` の `save_to_disk`）で書き、成功したら `raw_api/{ファイル名}` の同期を通知する。そのあとで状態を更新する。
- ファイル名: `{%Y%m%d_%H%M%S_%9f}_{プロセスID}_{連番6桁}_{エンドポイント}.json`。エンドポイントは `/kcsapi/` を外し `/` を `_` にする。例 `20261220_134217_625374400_9084_001108_api_get_member_ndock.json`。
- 中身のキー: `endpoint` `timestamp` `request_body_length` `request_body` `response_body_length` `response_body_raw`（受信した文字列そのまま） `response_body`（JSON として読めた場合はその値、読めなければ文字列）。
- リクエスト本文は、`src/sensitive-keys.json` に載るキー（`api_token` など）の値を `<redacted>` に置き換えて書く（`redact_request_body`）。フォーム形式として読めない本文は `diagnostics::redact_sensitive` に通す。
- ON/OFF は `{data_dir}/local/raw_api_enabled` に `true` / `false` の文字で保存し、起動時に読む。設定画面（`SettingsTab.tsx`）のスイッチが `set_raw_api_enabled` を呼ぶ。
- 古いファイルを自動で消す処理は無い。消すのは `clear_raw_api` だけ。

## 10. フロント側

- `App.tsx` が `get_battle_logs` で一覧を取り、`sortie-update` と `sortie-complete` を受けて同じ `id` の記録を置き換える（無ければ先頭に足し、200件に切る）。日付を指定していれば `dateFrom` / `dateTo`（`YYYYMMDD`）、無ければ `limit: 200` で呼ぶ。`drive-data-updated` でも取り直す。
- `BattleTab.tsx`: 日付範囲、「今日」「今月」「全て」、海域の絞り込み、件数、更新ボタン。行には海域・「出撃中」（`end_time` が無いとき）・艦隊番号・艦名・各戦闘のランク・ドロップ艦・開始時刻を出す。行を押すと詳細へ移る。
- `BattleDetailView.tsx`: 戻るボタン、海域、艦隊番号、開始時刻、「制空計算」（`buildPredeckUrl` で作った URL を外部ブラウザで開く）、出撃艦隊、上に経路図・下に戦闘のあるマスの一覧。境界はドラッグで 15〜80% に変えられる。経路図のマスを押すと対応する戦闘へスクロールし、1.5秒強調する。
- `MapRouteView.tsx`: `get_map_layout` で配置を取り、通過したマスを重ねる。描画の詳細は [overlay.md](./overlay.md)。
- `BattleNodeDetail.tsx`: マス名、マス種別、ランク、敵艦隊名、MVP、`base_exp`、「夜戦」、ドロップ、陣形と交戦形態、制空状態と機数（出撃数 − 喪失数 / 出撃数）、味方と敵の HP バー。
- `constants.ts`: `FORMATION_NAMES` `ENGAGEMENT_NAMES` `RANK_COLORS` `EVENT_LABELS`（`api_color_no` 用） `EVENT_ID_LABELS`（`api_event_id` 用、優先） `AIR_SUPERIORITY_LABELS`。
- `base_air_defense` は出撃記録タブでは表示していない。参照しているのは `src/components/event/EventTab.tsx` だけ。
- `EventTab.tsx` は `get_battle_logs` を `limit: 3000` で呼ぶが、日付なしの経路はメモリの200件までしか返さない。

## 11. 既知の制約

- 4.6 に挙げた未計算のダメージがある戦闘では、敵の戦闘後 HP が多く残る。撃沈艦種の数え漏れ（5.4 の 5）とゲージ暫定値のずれ（5.4 の 6）につながる。
- 同じマスを2回通る出撃では、戦闘結果は常に最終マスへ付く。`BattleDetailView.tsx` は一覧の key に `cell_no` を使うので、同じマスで2回戦闘すると key が重なる。
