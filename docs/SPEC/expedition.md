# 遠征チェッカーと残り時間

最終照合: 2026-12-28 / v0.6.0

選んだ遠征について、艦隊が成功条件を満たすかを判定して表示する。あわせて、遠征中の艦隊の残り時間の表示を扱う。ゲーム仕様の根拠は [../KNOWLEDGE/expedition.md](../KNOWLEDGE/expedition.md) に分けてある。

## 構成

| 役割 | 場所 |
|---|---|
| 遠征定義データ | `src-tauri/data/expeditions.json` |
| 定義の読込・条件判定・大成功判定 | `src-tauri/src/expedition/mod.rs` |
| Tauri コマンド（艦隊データの組み立て） | `src-tauri/src/commands.rs` の `get_expeditions` / `check_expedition_cmd` |
| 遠征中情報の取得 | `src-tauri/src/api/fleet.rs` の `parse_expedition`、呼び出し元は `src-tauri/src/api/port.rs` と `apply_expeditions`（`api_get_member/deck`） |
| 判定 UI | `src/components/homeport/ExpeditionChecker.tsx` / `.css` |
| 残り時間のヘッダー表示 | `src/components/homeport/FleetPanel.tsx` |
| バーの残り時間 | `src-tauri/src/control_bar.rs`（`expeditions`）、`src-tauri/src/game_init.js`（`renderNotices`） |
| フロント型 | `src/types/expedition.ts` |

## 遠征定義データ

`expeditions.json` は `include_str!` でバイナリに埋め込み、`get_all_expeditions()` が初回呼び出し時に `OnceLock`（`EXPEDITIONS_DATA`）へパースして以降は複製を返す。パース失敗は `expect` で panic する。

- 件数: 61件。`id` は 1〜32、35〜46、100〜105、110〜115、131〜133、141〜142。
- 支援遠征（id 33「前衛支援任務」、34「艦隊決戦支援任務」）は収録していない。
- `great_success_type` の内訳: `Regular` 36 / `Level` 18 / `Drum` 7。
- 1件のキー: `id`、`display_id`（"01"、"A1"、"B6" など）、`name`、`great_success_type`、`duration_minutes`、`conditions`。

`ExpeditionDef` の `conditions` は `#[serde(skip_serializing)]` なので、`get_expeditions` の戻り値には含まれない。フロントの `ExpeditionDef` 型にも条件は無く、条件の表示は判定結果（`ConditionResult`）だけで行う。

### 条件タイプ

`ExpeditionCondition` は `type` タグで判別する。1つの遠征の条件はすべて満たす必要がある（AND）。

| type | パラメータ | 判定 | データでの使用数 |
|---|---|---|---|
| `FlagshipLevel` | `value` | 旗艦 Lv ≥ value | 61 |
| `LevelSum` | `value` | 艦隊の Lv 合計 ≥ value | 31 |
| `ShipCount` | `value` | 隻数 ≥ value | 43 |
| `SmallShipCount` | `value` | 駆逐(2)+海防(1) の隻数 ≥ value | 10 |
| `ShipTypeCount` | `ship_type`, `stypes[]`, `value` | `stypes` に含まれる艦の隻数 ≥ value | 60 |
| `FlagshipType` | `ship_type`, `stypes[]` | 旗艦の stype が `stypes` に含まれる | 10 |
| `SubmarineCount` | `value` | 潜水艦(13)+潜水空母(14) ≥ value | 10 |
| `AircraftCarrierCount` | `value` | 正規空母(11)+軽空母(7)+装甲空母(18) ≥ value | 0（未使用） |
| `AircraftCarrierOrAVCount` | `value` | 上記+水母(16) ≥ value | 4（15, 18, 26, 35） |
| `EscortFleet` | なし | 護衛艦隊編成 | 5（04, 05, A4, 09, 42） |
| `EscortFleetDD3` | なし | 護衛艦隊編成 かつ 駆逐 ≥ 3 | 2（A5, A6） |
| `EscortFleetDD4` | なし | 護衛艦隊編成 かつ 駆逐 ≥ 4 | 0（未使用） |
| `EscortFleetSmall3` | なし | 護衛艦隊編成 かつ 駆逐+海防 ≥ 3 | 1（A3） |
| `MiConvoyEscort2` | なし | ミ船団護衛(二号船団)の編成 | 1（43） |
| `DrumShipCount` | `value` | ドラム缶を1個以上積んだ艦の隻数 ≥ value | 5 |
| `DrumTotal` | `value` | 艦隊のドラム缶総数 ≥ value | 4 |
| `Firepower` / `AA` / `ASW` / `LOS` | `value` | 各ステータスの艦隊合計 ≥ value | 16 / 21 / 21 / 18 |

`ShipTypeCount` と `FlagshipType` の `ship_type` は表示用の文字列で、判定には `stypes` だけを使う。

### 護衛艦隊編成

`check_escort_fleet` は次の6パターンのいずれかで成立する。

```
(軽巡≥1 かつ 駆逐≥2) / (軽巡≥1 かつ 海防≥2) / (護衛空母≥1 かつ 駆逐≥2)
(護衛空母≥1 かつ 海防≥2) / (駆逐≥1 かつ 海防≥3) / (練巡≥1 かつ 海防≥2)
```

護衛空母は `is_cve` で判定する。stype が軽空母(7)で、かつマスター艦 ID が定数 `CVE_SHIP_IDS` に含まれる艦を指す。ID と艦名の対応は [../KNOWLEDGE/expedition.md](../KNOWLEDGE/expedition.md) に載せた。

`check_mi_convoy_escort2` は次のどちらかで成立する。

- 旗艦が護衛空母 かつ（駆逐≥2 または 海防≥2）
- 旗艦が軽空母 かつ 軽巡≥1 かつ 駆逐≥4

## 判定の流れ

1. `ExpeditionChecker` が `check_expedition_cmd` を `fleetIndex`（0始まり）と `expeditionId` で呼ぶ。
2. `check_expedition_cmd` が `GameState` の `profile.fleets[fleet_index]` から艦を引き、`expedition::FleetShipData` を作る。艦隊番号が範囲外なら `Invalid fleet index`、空なら `Fleet is empty` のエラーを返す。
3. ドラム缶は、通常スロット `slot` と補強増設 `slot_ex` の両方を見て、マスター装備の `item_type == 30`（定数 `DRUM_CATEGORY`）を数える。
4. `expedition::check_expedition` が全条件を `check_condition` で評価し、`ConditionResult`（`condition`、`satisfied`、`current_value`、`required_value`）の配列を作る。
5. 結果は `ExpeditionResultType` の3値で返す。

| 結果 | 条件 |
|---|---|
| `Failure` | 未充足の条件が1つでもある |
| `GreatSuccess` | 全条件充足 かつ 大成功判定が真 |
| `Success` | 全条件充足 かつ 大成功判定が偽 |

定義に無い遠征 ID を渡すと、`expedition_name` が `Unknown(<id>)`、条件が「遠征データ」1件の `Failure` を返す。

火力・対空・対潜・索敵は `ShipInfo` の値をそのまま合計する。装備込みの表示値であり、改修による遠征用の補正は計算していない。

### 大成功判定

キラキラは `cond >= 50` の艦とする。

| `great_success_type` | 判定 |
|---|---|
| `Regular` | 全艦がキラキラ |
| `Drum` / `Level` | キラキラ4隻以上、または全艦がキラキラ |

`Drum` と `Level` は同じ式で、ドラム缶の追加個数や旗艦レベルは見ていない。ゲーム上の大成功は確率で決まるが、この実装は「大成功が狙える編成かどうか」を2値で示すだけである。

## 遠征中情報

`ExpeditionInfo`（`src-tauri/src/api/models/summary.rs`）は `mission_id`、`mission_name`、`return_time`（ミリ秒エポック）を持つ。`parse_expedition` が艦隊の `api_mission` 配列 `[種別, 遠征ID, 帰還時刻, ?]` から作り、種別が 0 のとき、または要素数が4未満のときは `None` を返す。遠征名はマスターの遠征一覧（`state.master.missions`）から引き、見つからなければ `Mission <id>` とする。

帰投時刻を入れるのは次の 2 つ。

- `api_port/port`: 母港に戻るたび。
- `api_get_member/deck`: 遠征を出した直後と、遠征・出撃の画面を開いたとき。`fleet::apply_expeditions` が直近の母港データ（`sortie.last_port_summary`）へ書き込み、`fleet-updated` で画面へ送る。

編成変更などで出す `fleet-updated`（`emit_fleet_update`）は、直近の母港データの `expedition` をそのまま引き継ぐ。`api_req_mission/start` は記録のみ（`ParsedApi::LogOnly`）。

`api_req_mission/result` は結果をログに出すだけで、状態は変えない。

## フロントエンド

### ExpeditionChecker

`FleetPanel` が第2艦隊以降（`fleetIndex > 0`）にだけ置く。第1艦隊には代わりに海域ルート推奨と出撃任務チェッカーが入る。`FleetPanel` は管理ウィンドウの母港タブと艦隊ウィンドウ（`KantaiView`）の両方で使う。

- 遠征の選択肢は `display_id 名前 (所要時間)`。所要時間は `formatDuration` で `2h45m` の形にする。
- 選んだ遠征 ID は `localStorage` の `expedition-fleet-<fleetIndex>`（`STORAGE_KEYS.expeditionFleet`）に保存する。
- `portDataVersion` が変わるたびに自動で再判定する。`portDataVersion` は `port-data`、`fleet-updated`、`drive-data-updated` の受信で増える。
- 結果ラベルは「大成功」「成功」「失敗」。その下に条件ごとの `現在値 / 必要値` を充足・未充足の色分けで並べる。
- 遠征中（`return_time > 0`）は「残り h:mm:ss」と帰還時刻を出す。

`FlagshipType` の現在値は `stype=<番号>` の形で出る。艦種名には変換していない。

### 艦隊ヘッダー

`FleetPanel` のヘッダーに `遠征名 [残り時間]` を出す。残り時間は `formatRemaining`、0以下になると「完了」と表示する。

## コントロールバーの残り時間

`get_control_bar_state` が遠征中の艦隊番号・遠征名・帰投時刻を返し、バーが「⛵ ②3:20 ③45分 ④帰投」の形で常に出す。残り 1 分以内と帰投後は「帰投」（黄）になる。遠征名はマウスを乗せると出る。表示の規則は [windows.md](windows.md) 6 節。

帰投時刻を過ぎても、母港データが更新されて `expedition` が消えるまで「帰投」のまま残る。

## テスト

`src-tauri/src/expedition/mod.rs` 内の `tests`。

| テスト | 確認内容 |
|---|---|
| `test_json_loads` | 50件超を読めること、id 1 が `01` 練習航海であること |
| `test_simple_check` | 駆逐2隻・cond 49 で遠征01が `Success` |
| `test_great_success` | 駆逐2隻・cond 50以上で遠征01が `GreatSuccess` |

護衛艦隊編成、ミ船団、ドラム缶、`Drum`/`Level` の大成功判定にはテストが無い。`parse_expedition` の周辺は `src-tauri/src/api/fleet.rs` の `cached_fleet_keeps_expedition_metadata_for_partial_updates` が、部分更新で遠征情報を保つことを確認している。

## 未対応・既知の差

- 遠征28の `name` が「潜水艦通商破壊作戦」（遠征27と同じ）になっている。保存済みのマスターデータでは遠征28は「西方海域封鎖作戦」。影響は選択肢の表示名だけで、艦隊ヘッダーの遠征名はマスターから引くため正しい。
- `Drum` / `Level` の大成功条件は簡略化したままである。
