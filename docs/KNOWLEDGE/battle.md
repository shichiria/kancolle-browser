# 戦闘 API

最終照合: 2026-12-28 / v0.6.0

戦闘系 API の値の意味をまとめる。各項目に確認した出所を添える。アプリがこれらをどう使うかは [../SPEC/battle-log.md](../SPEC/battle-log.md)。

出所の略記:

- **F**: `src-tauri/tests/fixtures/samples/` の実応答（ファイル名を併記）
- **L**: 保存済みの生 API ログ `%LOCALAPPDATA%\com.eo.kancolle-browser\sync\raw_api\`（2026-12-13〜12-20、通常艦隊の `api_req_sortie/battle` 90件と `api_req_practice/battle` 10件、`battleresult` 90件、`api_req_map/start`・`next` 112件。海域は 1-5、6-5、7-1）
- **EO**: `REF/ElectronicObserver/` のソース

L に連合艦隊戦・基地航空隊の攻撃・支援艦隊・`api_req_battle_midnight` は含まれない。

## 1. HP と敵艦の配列

| キー | 内容 | 出所 |
|---|---|---|
| `api_f_nowhps` / `api_f_maxhps` | 味方の現在 HP / 最大 HP。艦の数だけ並ぶ（4〜6隻で長さ 4〜6）。先頭に詰め物は無い | F `api_req_sortie_battle.json`、L 100件 |
| `api_e_nowhps` / `api_e_maxhps` | 敵の現在 HP / 最大 HP。敵の数だけ並ぶ（1〜6） | 同上 |
| `api_ship_ke` | 敵のマスター艦 ID。敵の数だけ並ぶ。`-1` の詰め物は無い | L 100件すべてで `-1` なし、F 6種 |
| `api_ship_lv` | 敵のレベル。`api_ship_ke` と同じ長さ | L 100件すべてで同じ長さ |
| `api_eSlot` | 敵の装備。艦ごとに長さ5、空きは `-1` | F、L |

`battle_log/parser.rs` の `on_battle_result` には、レベル配列や装備配列が敵艦 ID より長いときに先頭をずらす処理が残っている。現在の応答では長さが一致するので、ずれは 0 になる。

## 2. 昼戦のフェーズ

1回の昼戦レスポンスに含まれるフェーズと、ダメージを読む場所。

| 順 | キー | 形式 | 出所 |
|---|---|---|---|
| 1 | `api_kouku` | 航空戦。`api_stage1`（制空）、`api_stage2`、`api_stage3`（ダメージ） | F、L |
| 2 | `api_opening_atack` | 雷撃形式（開幕雷撃） | F、L |
| 3 | `api_opening_taisen` | 砲撃形式（先制対潜） | F、L |
| 4〜6 | `api_hougeki1` 〜 `api_hougeki3` | 砲撃形式 | F、L |
| 7 | `api_raigeki` | 雷撃形式（雷撃戦） | F、L |

この順でダメージを引くと、昼戦後の HP が次の値と一致した。

- 夜戦レスポンスの開始 HP: 演習5組（L）と `src-tauri/tests/fixtures/sequences/sortie_multi_battle/` の `13_battle.json` → `14_midnight_battle.json`。味方・敵とも全艦一致。
- 戦闘結果の撃沈数 `api_dests`: 出撃戦90件（L）で、計算上 HP が 0 以下になった敵の数と一致。

昼戦レスポンスの他のキー: `api_stage_flag`、`api_opening_flag`、`api_opening_taisen_flag`、`api_hourai_flag`（各フェーズの有無）、`api_search`、`api_support_flag` / `api_support_info`、`api_fParam` / `api_eParam`、`api_smoke_type`、`api_balloon_cell`、`api_atoll_cell`、`api_deck_id`（F、L）。航空戦マス `api_req_sortie/airbattle` には `api_kouku2` と `api_stage_flag2` がある（F `api_req_sortie_airbattle.json`）。

## 3. ダメージの形式

### 砲撃形式

| キー | 内容 |
|---|---|
| `api_at_eflag` | 攻撃ごとの向き。`0` = 味方が攻撃、`1` = 敵が攻撃 |
| `api_df_list` | 攻撃ごとの対象の配列。0 始まりの位置。連撃は同じ対象が2回並ぶ（例 `[[1, 1]]`） |
| `api_damage` | 攻撃ごとのダメージの配列。`api_df_list` と同じ形 |

- ダメージに小数が付くことがある（例 `8.1`）。L の100件で63個あった。アプリは小数を切り捨てる。
- 出所: F `api_req_sortie_battle.json`、`api_req_practice_battle.json`、`api_req_battle_midnight_battle.json`。向きの解釈は EO `Data/Battle/Phase/PhaseShelling.cs`（`fleetflag[i] == 0` を味方の攻撃として扱う）。

### 雷撃形式

| キー | 内容 |
|---|---|
| `api_fdam` | 味方が受けたダメージ。位置ごと（0 始まり） |
| `api_edam` | 敵が受けたダメージ。位置ごと（0 始まり） |

配列は艦の数より長い。6隻以下の戦闘でも長さ7だった（F `api_req_sortie_battle.json` の `api_opening_atack`）。

### 航空戦

`api_kouku.api_stage3.api_fdam` / `api_edam` が位置ごとのダメージ。`api_stage3` が空のオブジェクトのこともある（F `api_req_sortie_battle.json`、味方も敵も 0 機のとき）。

## 4. 夜戦

- ダメージは `api_hougeki`（砲撃形式）だけ（F `api_req_battle_midnight_battle.json`、`api_req_battle_midnight_sp_midnight.json`）。
- 昼戦のあとの夜戦では、`api_f_nowhps` / `api_e_nowhps` が昼戦後の HP になっている（2章の突き合わせ）。
- 夜戦から始まる `sp_midnight` では、`api_f_nowhps` が最大 HP と同じ値で、戦闘前の HP（F `api_req_battle_midnight_sp_midnight.json`）。
- 夜戦レスポンスに `api_midnight_flag` は無い（F）。
- `api_midnight_flag`（昼戦側）: `0` か `1`。L の100件で `1` が9件。

## 5. 陣形と交戦形態

`api_formation` は3要素で `[味方の陣形, 敵の陣形, 交戦形態]`。

| 陣形 ID | 名称 | | 陣形 ID | 名称 |
|---|---|---|---|---|
| 1 | 単縦陣 | | 11 | 第一警戒航行序列 |
| 2 | 複縦陣 | | 12 | 第二警戒航行序列 |
| 3 | 輪形陣 | | 13 | 第三警戒航行序列 |
| 4 | 梯形陣 | | 14 | 第四警戒航行序列 |
| 5 | 単横陣 | | | |
| 6 | 警戒陣 | | | |

| 交戦形態 | 名称 |
|---|---|
| 1 | 同航戦 |
| 2 | 反航戦 |
| 3 | T字有利 |
| 4 | T字不利 |

出所: EO `Data/Constants.cs` の `GetFormation` と `Core/Types/EngagementType.cs`。L では陣形 1〜5 と交戦形態 1〜4 が出ている。アプリ側の対応表は `src/components/battle/constants.ts`。

## 6. 制空状態

`api_kouku.api_stage1.api_disp_seiku`:

| 値 | 状態 |
|---|---|
| 0 | 航空均衡 |
| 1 | 制空権確保 |
| 2 | 航空優勢 |
| 3 | 航空劣勢 |
| 4 | 制空権喪失 |

値の大小は強さの順ではない。強い順は 1 → 2 → 0 → 3 → 4。

- 出所: EO `Core/Types/AirState.cs`（`Parity = 0`、`Supremacy = 1`、`Superiority = 2`、`Denial = 3`、`Incapability = 4`）。
- `api_stage1` の機数: `api_f_count` / `api_f_lostcount`（味方の出撃数 / 喪失数）、`api_e_count` / `api_e_lostcount`（敵）。
- 敵が 0 機のとき値は `1` になる。味方も敵も 0 機のときも `api_kouku` と `api_stage1` は返り、値は `1`（L 87件）。味方だけが飛んだ場合も `1`（L 2件）。
- 味方 0 機・敵 168 機で `4`（F `api_req_sortie_airbattle.json`）。
- アプリの出撃記録は機数が 0 対 0 でも制空状態をそのまま保存し、`BattleNodeDetail.tsx` もそのまま「制空権確保」と表示する。

## 7. 基地空襲（`api_req_map/next` の `api_destruction_battle`）

基地が空襲を受けると、マス移動のレスポンスに `api_destruction_battle` が付く。

- キー: `api_air_base_attack`、`api_lost_kind`、`api_formation`、`api_f_nowhps` / `api_f_maxhps`（基地の HP。3基地で `[200, 200, 200]`）、`api_e_nowhps` / `api_e_maxhps`、`api_ship_ke`、`api_ship_lv`、`api_eSlot`（L、6-5 で1件）。
- `api_air_base_attack` はオブジェクトで、`api_stage1`（制空と機数）、`api_stage2`、`api_stage3`、`api_stage_flag`、`api_plane_from`、`api_map_squadron_plane` を持つ（L）。
- `api_lost_kind`: 1 = 資源に被害、2 = 資源と航空隊に被害、3 = 航空隊に被害、4 = 被害なし（EO `Data/Constants.cs` の `GetAirRaidDamage`）。L の1件は `4`。

## 8. 戦闘結果（`battleresult`）

| キー | 内容 | 出所 |
|---|---|---|
| `api_win_rank` | `"S"` `"A"` `"B"` … の文字 | F、L |
| `api_mvp` | MVP の位置。1 始まり | F、L（1〜5 が出現） |
| `api_get_flag` | 3要素。`[1]` が `1` のとき艦のドロップあり | L 90件: `[0,1,0]` の35件すべてに `api_get_ship` があり、`[0,0,0]` の55件には無い |
| `api_get_ship` | `api_ship_id`、`api_ship_name`、`api_ship_type`、`api_ship_getmes` | F |
| `api_get_exp` | 提督経験値の増分 | F |
| `api_get_base_exp` | 基本経験値 | F |
| `api_get_ship_exp` | 艦別の経験値。先頭と空き枠が `-1`（例 `[-1, 684, 228, 228, 228, -1, -1]`） | F |
| `api_enemy_info.api_deck_name` | 敵艦隊名 | F |
| `api_dests` / `api_destsf` | 撃沈した敵の数 / 味方の数 | L |
| `api_get_exmap_rate` | EO 海域クリア時の戦果。通常は数値の `0`、獲得時は文字列（例 `"75"`） | L（1-5 で `"75"`、同時に `api_first_clear = 1`） |
| `api_escape_flag` / `api_escape` | 退避の可否と対象 | 下記 |
| `api_member_exp` / `api_member_lv` | 戦闘後の提督経験値 / レベル | L |

退避: `api_escape.api_escape_idx` が退避する艦、`api_tow_idx` が護衛する艦の位置（1 始まり）。出所は EO `Data/Battle/BattleResultData.cs` と、実記録から作った `api/battle/tests.rs` の `resolves_retreat_ship_from_recorded_sortie_result`（7隻編成で `api_escape_idx: [4]`）。L の90件はすべて `api_escape` が null。

ランクの強さ: アプリは S=5、A=4、B=3、C=2、D=1、E=0 として比べる（`quest_progress/mod.rs` の `rank_value`）。

## 9. マスの種別（`api_req_map/start`・`next`）

| キー | 内容 |
|---|---|
| `api_no` | マス番号 |
| `api_color_no` | マスの色（表示上の種別） |
| `api_event_id` | イベント種別 |
| `api_event_kind` | イベントの細分 |

`api_event_id`: 0 = 始点、1 = なし、2 = 資源、3 = 渦潮、4 = 戦闘、5 = ボス、6 = 気のせい、7 = 航空戦、8 = 大規模資源、9 = 揚陸地点、10 = 泊地（EO `Data/Constants.cs` の `GetMapEventID`）。

L で出た組み合わせ（`api_color_no`, `api_event_id`, `api_event_kind`）: `(4, 4, 1)` 69件、`(5, 5, 1)` 21件、`(2, 2, 0)` 18件、`(4, 6, 1)` 4件。`(4, 6, 1)` は 1-5 のマス7で、戦闘 API は続かず次の `api_req_map/next` が続いた。色は戦闘マスと同じ 4 だが戦闘は無い。

アプリの `EVENT_ID_LABELS`（`src/components/battle/constants.ts`）は `api_event_id = 6` を「航路選択」と表示する。EO の対応表では 6 は「気のせい」。

## 10. 連合艦隊

`api_combined_flag`（`api_port/port`）: 0 = なし、1 = 機動部隊、2 = 水上部隊、3 = 輸送護衛部隊。通常艦隊のときはキー自体が無い（F `api_port_port.json`、L の最新 `api_port/port`）。区分の出所は EO `Observer/kcsapi/api_port/port.cs`（`FleetType` への変換）と `api/models/mod.rs` の `UserProfile.combined_flag` のコメント。

連合艦隊戦のエンドポイント（`api/battle.rs` の振り分け）:

- 昼: `battle`、`battle_water`、`each_battle`、`each_battle_water`、`ec_battle`、`airbattle`、`ld_airbattle`、`ld_shooting`
- 夜: `midnight_battle`、`sp_midnight`、`ec_midnight_battle`、`ec_night_to_day`

EO が読む連合艦隊用のキー（`Data/Battle/Phase/PhaseInitial.cs`、`PhaseAirBattleBase.cs`、`ElectronicObserver.KancolleApi.Types/ApiReqCombinedBattle/`）:

| 対象 | キー |
|---|---|
| 味方の随伴艦隊 HP | `api_f_nowhps_combined` / `api_f_maxhps_combined` |
| 敵の随伴艦隊 HP | `api_e_nowhps_combined` / `api_e_maxhps_combined` |
| 敵の随伴艦隊 | `api_ship_ke_combined` / `api_ship_lv_combined` / `api_eSlot_combined` |
| 航空戦の随伴側ダメージ | `api_kouku.api_stage3_combined`（味方は位置 +6） |

味方の随伴艦は、砲撃（`api_df_list`）でも雷撃（`api_fdam`）でも位置 6 から数える。本隊が 6 隻未満でも変わらない。EO の試験データにある連合艦隊の出撃で、随伴艦 380 隻の戦闘後 HP を次の `ship_deck` / `port` と照合し、応急修理で復活した 1 隻を除いて一致した（2026-12-28、`battle_log/parser/tests.rs`）。

応急修理で復活した艦は、攻撃から計算した HP が 0 になり、次の応答では最大 HP（女神）か最大 HP の 1/5 の切り捨て（要員）になる。

## 11. 攻撃対象にならない敵

攻撃できない敵がいる戦闘では、`api_e_nowhps` / `api_e_maxhps` のその艦の値が数値でなく文字列 `"N/A"` になる（EO の試験データの戦闘 400 件中 5 件）。数値だけの配列として読むと応答全体が読めなくなるので、0/0 として読む（`api/dto/battle.rs` の `enemy_hp`）。撃沈には数えない。

## 未検証（取り込み保留）

- `api_kouku_combined` / `api_raigeki_combined` というキーの存在: F・L・`REF/` のどこにも見つからなかった。
- `api_at_eflag` が無い旧形式（対象 1〜6 = 味方、7〜12 = 敵）: F・L の全応答に `api_at_eflag` があり、旧形式の実例が無い。
- 制空状態の実測「62-2 のボスマス（セル55）が値 2 でゲーム表示は優勢」: 根拠とされた `sync/battle_logs/20260721_222612.json` が手元に無い。値 2 = 優勢は EO で確認済み。
- 交戦形態によるダメージの増減（T字有利で増加、T字不利で減少）: F・L・`REF/` で数値を確かめていない。
- `api_event_kind` の値の意味: L に出た 0 と 1 以外を確かめていない。
- `api_smoke_type` の値の意味: F・L は全件 0。アプリは 0 より大きいかどうかだけを見る。
