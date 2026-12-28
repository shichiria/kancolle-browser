# 状態遷移と API シーケンス

最終照合: 2026-12-28 / 2cfd838

ゲーム側の呼び出し順と、アプリが前提にしている不変条件。内部の流れは [../SPEC/data-flow.md](../SPEC/data-flow.md)、戦闘記録は [../SPEC/battle-log.md](../SPEC/battle-log.md)。

## 呼び出し順

1. `api_start2/getData`（マスター。起動時）
2. `api_get_member/require_info`（所持装備。最初の `port` より前）
3. `api_port/port`（母港）
4. 出撃: `api_req_map/start` → 戦闘 → `battleresult` → `api_req_map/next` を繰り返し → `api_port/port`

- `require_info` を処理しないと、最初の `port` の時点で所持装備が空になり、ダメコン・先制対潜などの装備依存の判定が動かない。
- 装備リストの全置換は `require_info` と `api_get_member/slot_item` の 2 か所。
- 装備を変えた結果は `ship3` / `ship_deck` / `slot_deprive` / `slot_exchange_index` の応答で届く。
- 受信した順に 1 件ずつ処理する（`ApiDispatcher`）。

## マップのセル

| 応答のキー | 意味 | 記録先（`BattleNode`） |
|---|---|---|
| `api_no` | セル番号。**辺の番号**で、複数の番号が同じ地点を指すことがある | `cell_no` |
| `api_color_no` | セルの色 | `event_kind` |
| `api_event_id` | セルの種類 | `event_id` |
| `api_event_kind` | 同名だが `BattleNode.event_kind` には入らない | 使わない |

A〜Z の地点名は API に無い（`public/edges.json` / `src/data/edges.json` の対応表を使う）。

実測した組み合わせ（`map/start` と `map/next`）:

| `api_event_id` | `api_event_kind` | `api_color_no` | 件数 |
|---|---|---|---|
| 2 | 0 | 2 | 18 |
| 4 | 1 | 4 | 69 |
| 5 | 1 | 5 | 21 |
| 6 | 1 | 4 | 4 |

コードが値で分岐しているもの:

- `event_id == 5`: ボス（任務進捗、暫定ゲージ、ルート表示）。表示は `event_kind == 5` もボス扱い。
- `event_id == 9` かつ 1-6: ゴール到達として EO ボーナスを加える（実測なし）。
- ルート表示（`MapRouteView.tsx`）: 戦闘記録が無く `event_kind` が 4 か 5 のセルは灰色にする。

その他の `event_id` の意味（1=何もなし、3=渦潮、7=航空戦・航空偵察、8=護衛成功、10=泊地 など）はログで確認していない。

## ゲージ

- マップ ID = `海域番号 × 10 + マップ番号`（7-2 → 72）。
- ゲージ番号は `map/start` の `api_eventmap.api_gauge_num` を使い、無ければ直近の `mapinfo` の `api_map_info[].api_gauge_num` を使う。実測の通常海域の `map/start` には `api_eventmap` が無い。
- `mapinfo` は 1-5 のような撃破回数型の海域にも `api_gauge_num: 1` を返す。
- 任務の海域指定は `7-2`（ゲージ不問）と `7-2(2nd)`（第 2 ゲージのみ）の 2 通り（`quest_progress/mod.rs` の `area_matches`）。
- `map/start` / `next` には `api_bosscell_no` もあるが、アプリは使っていない。

## 不変条件

- `port` を受けると出撃中の記録を確定し、ミニマップと戦闘情報を消す。
- `battleresult` は `pending_battle` を取り出して消費する。
- 出撃中の記録（`active_sortie`）が無ければ、`map/next` は記録されない。

## 中断からの復旧

出撃記録は出撃開始とセル移動のたびに保存する。`end_time` が無いまま残った記録は、起動時と同期後の再読込で `fix_interrupted_records` がファイルの更新時刻（取れなければ開始時刻）を `end_time` に入れる。出撃中の記録は対象外。

## 同期エンジン

ログアウトでは `SyncCommand::Shutdown` を送って止める（`commands.rs` の `drive_logout`）。詳細は [../SPEC/drive-sync.md](../SPEC/drive-sync.md)。
