# 艦種 (stype)

最終照合: 2026-12-28 / 2cfd838

`api_mst_ship.api_stype` の値。名称は `api_start2/getData` の `api_mst_stype` を実測したもの。略称は通称。

| stype | 略称 | 名称（API） | 備考 |
|---|---|---|---|
| 1 | DE | 海防艦 | |
| 2 | DD | 駆逐艦 | |
| 3 | CL | 軽巡洋艦 | |
| 4 | CLT | 重雷装巡洋艦 | |
| 5 | CA | 重巡洋艦 | |
| 6 | CAV | 航空巡洋艦 | |
| 7 | CVL | 軽空母 | |
| 8 | FBB | 戦艦 | 通称は高速戦艦（巡洋戦艦） |
| 9 | BB | 戦艦 | |
| 10 | BBV | 航空戦艦 | |
| 11 | CV | 正規空母 | |
| 12 | XBB | 超弩級戦艦 | |
| 13 | SS | 潜水艦 | |
| 14 | SSV | 潜水空母 | |
| 15 | AP | 補給艦 | 敵の輸送艦 |
| 16 | AV | 水上機母艦 | |
| 17 | LHA | 揚陸艦 | |
| 18 | CVB | 装甲空母 | |
| 19 | AR | 工作艦 | |
| 20 | AS | 潜水母艦 | |
| 21 | CT | 練習巡洋艦 | |
| 22 | AO | 補給艦 | 味方の補給艦 |

## 敵艦種の照合（撃沈任務）

`quest_progress/mod.rs` の `match_enemy_type`。撃沈は戦闘後 HP が 0 以下の敵をマスターの stype で数える。

| 指定 | stype |
|---|---|
| `carrier` | 7, 11, 18 |
| `transport` | 15 |
| `submarine` | 13, 14 |

## コード内の定数

`api/ship.rs`（装備・先制対潜などの判定）と `expedition/mod.rs`（遠征条件）に `STYPE_*` がある。出撃任務の条件は `src-tauri/data/sortie_quests.json` の `stypes` 配列。
