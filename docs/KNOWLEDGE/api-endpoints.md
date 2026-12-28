# API エンドポイント

最終照合: 2026-12-28 / 2cfd838

傍受しているゲーム API と値の意味。振り分けと内部処理の設計は [../SPEC/api-intercept.md](../SPEC/api-intercept.md)。
「実測」は手元の全ログ（`%LOCALAPPDATA%\com.eo.kancolle-browser\sync\raw_api\`、2026-12-13〜12-20 の 1555 件）で確かめたことを指す。以下 `/kcsapi/` は省略する。

## 共通

```json
{ "api_result": 1, "api_result_msg": "成功", "api_data": {} }
```

- 応答本文は `svdata=` で始まる。`api_data` は API によって null になる。
- リクエストは URL エンコードのフォーム。
- 振り分けは `api/parse.rs`、戦闘系は `api/battle.rs`、画面の推定は `api/screen.rs`。

## 状態を更新するエンドポイント（`parse.rs`）

| エンドポイント | 読む値 |
|---|---|
| `api_start2/getData` | 艦・艦種・遠征・装備・装備種のマスター |
| `api_port/port` | 艦・艦隊・資材・入渠・提督情報・`api_combined_flag` |
| `api_get_member/slot_item` | 所持装備の配列（全置換） |
| `api_get_member/require_info` | `api_slot_item`（所持装備） |
| `api_get_member/questlist` | `api_list[]`（`api_no`, `api_state`） |
| `api_get_member/ship3`, `ship_deck` | `api_ship_data[]`, `api_deck_data[]` |
| `api_get_member/deck` | 艦隊の配列 |
| `api_get_member/ndock` | 入渠ドックの配列 |
| `api_get_member/material` | `{api_id, api_value}` の配列 |
| `api_get_member/mapinfo` | `api_map_info[]`（ゲージ・イベント海域）、`api_air_base`（基地航空隊） |
| `api_req_hensei/change` | リクエスト `api_id`(艦隊), `api_ship_idx`, `api_ship_id`（-1=外す、-2=旗艦以外を外す） |
| `api_req_hensei/preset_select` | 応答が艦隊オブジェクトそのもの |
| `api_req_kaisou/slot_deprive` | `api_ship_data.api_set_ship` / `api_unset_ship` |
| `api_req_kaisou/slot_exchange_index` | `api_ship_data`（更新後の 1 隻） |
| `api_req_kaisou/powerup` | 応答 `api_ship`, `api_deck`。素材艦はリクエスト `api_id_items` から除く |
| `api_req_hokyu/charge` | `api_ship[]`（`api_fuel`, `api_bull`, `api_onslot`） |
| `api_req_kousyou/getship` | `api_ship`, `api_slotitem[]` |
| `api_req_kousyou/createitem` | `api_create_flag`, `api_get_items[]` |
| `api_req_kousyou/destroyitem2` | リクエスト `api_slotitem_ids`（カンマ区切り） |
| `api_req_kousyou/destroyship` | リクエスト `api_ship_id`（カンマ区切り）, `api_slot_dest_flag` |
| `api_req_kousyou/remodel_slot` | `api_remodel_flag`, `api_after_slot`, `api_use_slot_id` |
| `api_req_quest/start`, `stop` | リクエスト `api_quest_id` |
| `api_req_quest/clearitemget` | `api_bounus`（戦果は `api_type` 18。[senka.md](./senka.md)） |
| `api_req_mission/result` | `api_clear_result`, `api_get_material`, `api_get_exp`（ログ出力のみ） |
| `api_req_map/select_eventmap_rank` | 難易度選択。リクエスト `api_maparea_id`, `api_map_no`, `api_rank` と応答 `api_maphp` |
| `api_req_ranking/mxltvkpyuklh` | ランキング（暗号化値） |
| `api_req_practice/battle_result` | `api_win_rank`, `api_get_exp` |

基地航空隊: `api_get_member/base_air_corps`、`api_req_air_corps/{set_plane,set_action,supply,change_name,change_deployment_base}`、`api_port/airCorpsCondRecoveryWithTimer`（[../SPEC/air-corps.md](../SPEC/air-corps.md)）。

`slot_dest_flag` は 0 なら装備を残し、それ以外（欠落を含む）は装備も失われる扱いにする（`powerup`, `destroyship`）。素材艦・解体艦は全艦隊からも除く。

### 記録だけするもの

`api_req_kaisou/{slotset,slotset_ex,unsetslot_all,preset_slot_select,remodeling}`、`api_req_kousyou/{createship,createship_speedchange}`、`api_req_mission/start`、`api_req_practice/{battle,midnight_battle}`。

装着・改装の結果は、後続の `ship3` / `ship_deck` などで反映する。

### 戦闘・出撃（`api_req_map/` `api_req_sortie/` `api_req_battle_midnight/` `api_req_combined_battle/`）

処理の中身とダメージ形式は [battle.md](./battle.md)、記録は [../SPEC/battle-log.md](../SPEC/battle-log.md)。

### 実測で流れるが状態更新に使わないもの

`api_get_member/{chart_additional_info,furniture,mission,practice,preset_deck,preset_dev_items,preset_slot,unsetslot,useitem}`、`api_req_nyukyo/start`、`api_req_member/{get_incentive,get_practice_enemyinfo,set_oss_condition}`、`api_req_kaisou/{can_preset_slot_select,lock,preset_slot_register,preset_slot_update_exslot_flag}`、`api_req_hensei/*` の一部、`api_start2/get_option_setting`。一部は画面の推定にだけ使う（`screen.rs`）。

## 資材配列

並び（`api_id` 1〜8、位置配列なら添字 0〜7）:

| api_id | 資材 |
|---|---|
| 1 | 燃料 |
| 2 | 弾薬 |
| 3 | 鋼材 |
| 4 | ボーキサイト |
| 5 | 高速建造材 |
| 6 | 高速修復材 |
| 7 | 開発資材 |
| 8 | 改修資材 |

5 と 6 の並びの出所は ElectronicObserver `Data/MaterialData.cs` と KC3Kai `Kcsapi.js`。**現在の `api/port.rs` の定数は 5=`MATERIAL_INSTANT_REPAIR`、6=`MATERIAL_INSTANT_BUILD` で、この並びと逆になっている。**

| 値 | 形式 | 要素数 | 意味 | 確認 |
|---|---|---|---|---|
| `port` の `api_material` | `{api_id, api_value}` | 8 | 現在値 | 実測 |
| `get_member/material` | 同上 | 8 | 現在値 | 実測 |
| `hokyu/charge` の `api_material` | 位置 | 4 | 補給後の現在値 | 実測 |
| `destroyship` の `api_material` | 位置 | 4 | 解体後の現在値 | 実測 |
| `destroyitem2` の `api_get_material` | 位置 | 4 | 入手量 | 実測 |
| `mission/result` の `api_get_material` | 位置 | 4 | 入手量 | 実測 |
| `clearitemget` の `api_material` | 位置 | 4 | 入手量 | 実測 |
| `createitem` の `api_material` | 位置 | 8 | 開発後の現在値 | 未確認（ログに無い） |

`hokyu/charge` の `api_use_bou` は搭載機の補充に使ったボーキサイトで、バケツ数ではない（名称と ElectronicObserver の型定義による）。

## 任務の `api_state`

1 = 未受託、2 = 遂行中、3 = 達成（報酬未受領）。2 と 3 を受託中として扱う（`api/quest.rs`）。
