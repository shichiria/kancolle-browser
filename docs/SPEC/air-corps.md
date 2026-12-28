# 基地航空隊の追跡 設計

最終照合: 2026-12-20 / 2cfd838

基地航空隊の編成・行動・機数を API から追い、出撃中は攻撃波ごとの制空結果と損失を記録する。損失は API が基地単位の合計しか返さないので、各中隊へ機数に比例して割り振り、中隊の現在機数を推定する。

| ファイル | 役割 |
|---|---|
| `src-tauri/src/api/air_corps.rs` | 状態の組み立て・更新・攻撃波の記録・損失の配分・イベント送出 |
| `src-tauri/src/api/models/air_base.rs` | フロントへ渡す型（`AirBase` `AirBasePlane` `AirBaseAttackWave` `AirBaseDistance`） |
| `src-tauri/src/api/dto/air_corps.rs` | API の受け取り型 |
| `src-tauri/src/api/parse.rs` / `dispatch.rs` | エンドポイントの振り分け |
| `src/components/kantai/AirBaseTab.tsx` | 表示 |
| `src/types/airbase.ts` | フロント側の型 |

状態は `GameStateInner.air_bases: Vec<AirBase>` に置く。基地は `(area_id, rid)` の組で見分ける。ファイルには保存しない。アプリを再起動すると空になり、次の `mapinfo` か `base_air_corps` で埋まる。

## 1. 型

### AirBase

| フィールド | 内容 | 元の値 |
|---|---|---|
| `rid` | 海域内の基地番号 | `api_rid` |
| `area_id` | 海域番号 | `api_area_id` |
| `name` | 基地名 | `api_name` |
| `action_kind` | 0=待機、1=出撃、2=防空、3=退避、4=休息 | `api_action_kind` |
| `distance` | `{ base, bonus }` | `api_distance.api_base` / `api_bonus` |
| `planes` | 中隊（`AirBasePlane`） | `api_plane_info` |
| `recent_attacks` | 今回の出撃の攻撃波（`AirBaseAttackWave`） | 3章 |

### AirBasePlane

| フィールド | 元の値 |
|---|---|
| `squadron_id` | `api_squadron_id` |
| `slotid` | `api_slotid`（装備の所持 ID。0 は空） |
| `state` | `api_state` |
| `count` / `max_count` / `cond` | `api_count` / `api_max_count` / `api_cond`。未配備の中隊では API にキーが無く、0 になる |
| `slotitem_id` / `level` / `alv` | `profile.slotitems[slotid]` の `slotitem_id` / `level` / `alv` |
| `name` / `icon_type` | `master.slotitems[slotitem_id]` の `name` / `icon_type` |

装備情報は `enrich_plane` が付ける。`slotid <= 0` か、所持装備に見つからないときは付かない。

### AirBaseAttackWave

| フィールド | 元の値 |
|---|---|
| `wave` | その戦闘の中で、同じ基地の何番目の攻撃か（1始まり） |
| `disp_seiku` | `api_stage1.api_disp_seiku` |
| `f_count` | `api_stage1.api_f_count` |
| `stage1_lost` | `api_stage1.api_f_lostcount` |
| `stage2_lost` | `api_stage2.api_f_lostcount` |
| `edam_total` | `api_stage3.api_edam` と `api_stage3_combined.api_edam` の合計（負の値は 0、小数は切り捨て） |
| `per_squadron_lost` | 中隊別の配分結果。長さ4、`squadron_id` 順 |

`api_stage1` や `api_stage2` が無い波は、該当する値を 0 として記録する。`disp_seiku` も 0（航空均衡と同じ値）になる。

## 2. 対応 API

| エンドポイント | `ParsedApi` | 処理 | 反映する内容 |
|---|---|---|---|
| `api_get_member/mapinfo` | `MapInfoData` | `parse_air_bases` | `api_air_base` から全基地を作り直す |
| `api_get_member/base_air_corps` | `BaseAirCorps` | `parse_base_air_corps` | `api_data` の配列から全基地を作り直す |
| `api_req_air_corps/set_plane` | `AirCorpsSetPlane` | `apply_set_plane` | `api_distance` と、`api_plane_info` に含まれる中隊 |
| `api_req_air_corps/set_action` | `AirCorpsSetAction` | `apply_set_action` | 行動（リクエストだけを読む） |
| `api_req_air_corps/supply` | `AirCorpsSupply` | `apply_supply` | `api_distance` と `api_plane_info` |
| `api_req_air_corps/change_name` | `AirCorpsChangeName` | `apply_change_name` | 基地名（リクエストだけを読む） |
| `api_req_air_corps/change_deployment_base` | `AirCorpsChangeDeployment` | `apply_change_deployment` | `api_base_items` の各基地の `api_distance` と `api_plane_info` |
| `api_port/airCorpsCondRecoveryWithTimer` | `AirCorpsCondRecovery` | `apply_supply` | `api_distance` と `api_plane_info` |

どれも状態が変わったときだけ `emit_air_base_update` で `air-base-updated` を emit する。

個別の動作:

- 全基地の作り直し（`parse_air_base_array`）: 既存の同じ `(area_id, rid)` の基地から `recent_attacks` を引き継ぐ。結果が空配列のときは状態を置き換えない（`dispatch.rs`）。
- `set_plane` / `supply` / `airCorpsCondRecoveryWithTimer`: リクエストの `api_area_id` と `api_base_id` で基地を決める。どちらかが 0 なら何もしない。中隊は `squadron_id` が同じものを置き換え、無ければ足す（`upsert_squadron`）。
- `set_action`: リクエストの `api_base_id` と `api_action_kind` をカンマで分け、同じ位置どうしを組にする（例 `api_base_id=1,2&api_action_kind=1,1`）。数が合わなければ何もしない。
- `change_name`: リクエストの `api_name` が空なら何もしない。
- `change_deployment_base`: 海域はリクエストの `api_area_id`、基地は各項目の `api_rid`。
- 状態に無い基地への更新が来たときは、`第{rid}基地航空隊` という名前で空の4中隊を持つ基地を作ってから反映する（`find_or_insert_base`）。

`api_req_air_corps/*` と `airCorpsCondRecoveryWithTimer` の実応答は、保存済みログにも `src-tauri/tests/fixtures/` にも無い。リクエストとレスポンスの形はコードと DTO の定義に基づく。

## 3. 出撃中の攻撃波（`api/battle.rs` → `air_corps.rs`）

### 3.1 出撃開始

`api_req_map/start` で `clear_recent_attacks` が全基地の `recent_attacks` を空にする。1件でも消したら `air-base-updated` を emit する。

### 3.2 昼戦

昼戦系 API（[battle-log.md](./battle-log.md) の3章）のたびに、レスポンスの `api_data` を `BattleAirBaseAttacks` として読み、`apply_battle_attack(state, area_id, &attacks)` を呼ぶ。`area_id` は進行中の出撃の `map_area`。出撃記録が無い（`area_id == 0`）か、`api_air_base_attack` が空なら何もしない。

`api_air_base_attack` の各要素について:

1. `api_base_id` が 0 なら飛ばす。
2. `(area_id, api_base_id)` の基地を探す（無ければ空の基地を作る）。
3. `stage1_lost + stage2_lost` を中隊へ配分し、各中隊の `count` を減らす（3.3）。
4. `AirBaseAttackWave` を `recent_attacks` の末尾に足す。

`wave` の番号は1回の戦闘レスポンスの中で基地ごとに数える。同じ出撃の次の戦闘では、また 1 から始まる。`recent_attacks` には出撃中の全戦闘分が順に溜まる。

基地の `action_kind` は見ない。`api_air_base_attack` に出てきた基地はすべて処理する。

### 3.3 損失の配分（`distribute_losses`）

1. 対象は `state != 0` かつ `count > 0` の中隊。
2. 各中隊の取り分を `合計損失 × count ÷ 対象中隊の count 合計` で出し、小数を切り捨てる。
3. 切り捨てで余った分を、小数部の大きい中隊から1機ずつ足す。
4. 各中隊の損失は現在の `count` を上限にして引く。

合計損失が 0 以下、または対象の機数が 0 のときは配分しない（全中隊 0）。

### 3.4 対象外

- 基地空襲（`api_req_map/next` の `api_destruction_battle`）の損失は中隊の機数へ反映しない。空襲の結果は出撃記録のマスに残る（[battle-log.md](./battle-log.md) の 4.2）。
- `api_air_base_injection`（噴式機の先制攻撃）は読まない。
- 夜戦 API では `apply_battle_attack` を呼ばない。

配分は推定で、ゲーム内の中隊別の損失とは一致しないことがある。次に `mapinfo` か `base_air_corps` が届くと API の値で置き換わる。

## 4. イベントとコマンド

| 種別 | 名前 | 内容 |
|---|---|---|
| イベント | `air-base-updated`（`events::AIR_BASE_UPDATED`） | 全基地の `Vec<AirBase>` |
| コマンド | `get_air_bases` | 現在の `Vec<AirBase>` |

## 5. 表示（`AirBaseTab.tsx`）

`KantaiView.tsx` がマウント時に `get_air_bases` を呼び、`air-base-updated` を購読して `AirBaseTab` に渡す。艦隊ウィンドウ全体の構成は [kantai-window.md](./kantai-window.md)。

- 表示する基地: 配備済みの中隊（`state != 0` かつ `slotid > 0`）が1つでもあるか、`action_kind` が 0 以外の基地。海域ごとにまとめ、`rid` 順に並べる。
- 海域が2つ以上あるときだけ、海域の切り替えボタンを出す。ラベルは 1〜7 が「海域N」、21 以上が「イベント海域 (N)」。
- 基地: 番号、名前、行動、行動半径（`base` と、0 より大きいときの `+bonus`）。
- 中隊: 常に4枠。機体名（無ければ `装備#ID`）、`★level`、`>>alv`、`count/max_count`、疲労。`state == 2` のとき「配置転換中」を出す。
- 機数の色分け: 残り 0、50% 未満、100% 未満、満数の4段階。
- 疲労（`cond`）: 0=キラ、1=通常、2=橙疲労、3=赤疲労。
- 攻撃波の表「最新出撃結果」: 波の番号、制空（0=均衡、1=確保、2=優勢、3=劣勢、4=喪失）、損失合計と内訳（S1 / S2）、中隊別の損失、敵へのダメージ合計。
- 基地が1件も無いときは、出撃（海域選択）画面を開くよう案内する。

戦闘情報オーバーレイにも基地航空隊の波を出す。そちらは `api/battle_info.rs` の `extract_lbas_waves` が同じレスポンスから別に読む（[overlay.md](./overlay.md)）。

## 6. 値の出所

| 値 | 出所 |
|---|---|
| `api_state` 0=未配属、1=配属済み、2=配置転換中 | `REF/ElectronicObserver/ElectronicObserver/Data/BaseAirCorpsSquadron.cs` |
| `api_cond` 0=キラ、1=通常、2=橙疲労、3=赤疲労 | `REF/ElectronicObserver/ElectronicObserver.Core/Types/AirBaseCondition.cs` |
| `api_action_kind` 0〜4 | `REF/ElectronicObserver/ElectronicObserver.Core/Types/AirBaseActionKind.cs` |
| `mapinfo` の `api_air_base` の形、未配備中隊でキーが欠けること | `src-tauri/tests/fixtures/samples/api_get_member_mapinfo.json`、保存済み `api_get_member_mapinfo` |

`models/air_base.rs` と `types/airbase.ts` のコメントは `state == 2` を「未補給」と書いているが、表示（`AirBaseTab.tsx` の `PLANE_STATE_LABEL`）と ElectronicObserver は「配置転換中」。
