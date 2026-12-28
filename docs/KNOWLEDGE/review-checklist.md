# ドメインバグレビュー観点

最終照合: 2026-12-28 / 2cfd838

コードレビューでドメイン知識に照らして確認する観点。仕様の詳細は各 KNOWLEDGE ファイルが正。「現状の欠け」は未対応の箇所で、正しい仕様ではない。

## 1. 戦闘の配列と添字 → [battle.md](battle.md)

- [ ] HP 配列の長さは艦の数（通常は 4〜6 もあり得る）。6 や 12 を前提にしない
- [ ] 砲撃の `api_at_eflag`: 1 = 敵→味方、0 = 味方→敵
- [ ] `api_ship_ke` の 0 以下を除き、`api_ship_lv`・`api_eSlot` の先頭の詰め物とずらして対応させる
- [ ] `api_fdam` / `api_edam` を足すときは `hp.len()` の境界を確認する
- [ ] HP は計算後に `.max(0)`

味方の HP は随伴艦も含めて計算し、番号 6 以降を随伴に当てる（`battle_log/friendly_hp.rs`）。敵の随伴（`api_e_nowhps_combined` など）はまだ読まない。連合関連を触るときは battle.md 10 章を基準にする。

## 2. 戦闘フェーズ → [battle.md](battle.md)

- [ ] 昼戦の適用順: kouku → opening_atack → opening_taisen → hougeki1/2/3 → raigeki
- [ ] 夜戦は夜戦応答の `api_f_nowhps` から始める
- [ ] 夜戦開始（`sp_midnight`）は `PendingBattle` がなくても作れる
- [ ] フェーズの二重適用をしない。null のフェーズは飛ばす

- [ ] HP が 0 になった攻撃ごとに、ダメコンを 1 個使って復活させる（`FriendlyHp::after`）

現状の欠け: 敵の HP 計算は、支援、基地航空隊、噴式、友軍のダメージを引かない。

## 3. null・欠損 → [state-transitions.md](state-transitions.md)

- [ ] API データに素の `.unwrap()` を使わない
- [ ] DTO の任意項目は `Option` か `#[serde(default)]`
- [ ] ダメージは `.as_f64()` で読んでから整数にする

## 4. 連合艦隊

- [ ] `is_combined` は出撃開始時の `combined_flag > 0`
- [ ] 随伴は艦隊の添字 1。大破判定と戦闘後の HP 更新は第1・第2艦隊の両方
- [ ] 結合配列の随伴側は `main_fleet_count + i` を `get` で引く（直接添字にしない）
- [ ] 随伴旗艦は大破警告の対象外（`api/battle/taiha.rs` の `is_exempt`）

## 5. 時刻の境界 → [quest.md](quest.md)、[senka.md](senka.md)

- [ ] 任務の日次は JST 05:00、週次は月曜 05:00
- [ ] 四半期は 3/6/9/12 月の 1 日 05:00。1〜2 月は前年 12 月。月初直後（翌日 05:00 前を含む）も確認する
- [ ] 年次はアプリが一律 4月1日（実際は任務ごとに違う）
- [ ] 戦果の月境界は月末日 22:00。EO ボーナスは 22:00 以降無効、任務ボーナスは 14:00 以降が翌月扱い
- [ ] ランキングの区切りは 03:00・15:00

## 6. 装備スロット → [equipment.md](equipment.md)

- [ ] ダメコン・ドラム缶などの装備判定は `slot` と `slot_ex` の両方を見る
- [ ] `slot_ex`: -1 未開放、0 空、正の値は装備
- [ ] 実スロット数は `api_slotnum`（`api_slot` は常に 5 要素）
- [ ] `api_type` の添字 2 = 種別、3 = アイコン
- [ ] 所持状態を変える API を足したら `equipment_selector::observe_api` の未装備一覧への影響も確認する（[equipment-bonus-stars.md](../SPEC/equipment-bonus-stars.md) 3 章）

## 7. 状態遷移 → [state-transitions.md](state-transitions.md)

- [ ] `on_port()` が出撃を終了して保存し、`pending_battle` を捨てる
- [ ] `on_battle_result()` は `pending_battle` を `.take()` する
- [ ] 戦闘処理の前に `active_sortie` が None でないか確認する
- [ ] 任務の `api_state`: 1 = 未受託、2 = 遂行中、3 = 達成
- [ ] 同期エンジンなど常駐タスクを置き換えるときは旧タスクが終了すること
- [ ] 戦果の加算（`add_battle_exp`・`add_eo_bonus`）は月境界を確認する

## 8. フロントエンド

- [ ] イベントでの一覧更新が現在のフィルタ（日付範囲）に合う
- [ ] 総数（`battleLogsTotal`）は新規レコードのときだけ増やす
- [ ] イベントリスナーが古いクロージャを掴まない（`useRef` で最新を参照）

現状の欠け: `App.tsx` の `SORTIE_COMPLETE` / `SORTIE_UPDATE` は日付範囲を見ずに一覧へ追加する。

## 9. 遠征条件 → [expedition.md](expedition.md)

- [ ] 条件はすべて AND
- [ ] 艦種の条件は stype で判定する
- [ ] 護衛空母は stype 7 かつ `CVE_SHIP_IDS` に含まれる
- [ ] ドラム缶は `item_type == 30`。搭載艦数（`DrumShipCount`）と総数（`DrumTotal`）を区別する

## 10. 改修 → [equipment.md](equipment.md)

- [ ] 曜日は JST
- [ ] 二番艦は第1艦隊の添字 1
- [ ] 消費装備数は全経路の最大値
- [ ] 埋め込み JSON は BOM を除いてから読む

## 11. 出撃任務の判定 → [quest.md](quest.md)

- [ ] 艦名は前方一致（`name_matches`）
- [ ] `OrConditions` はいずれか 1 組の成立で満たす
- [ ] 海域は完全一致を優先し、次にゲージの接尾辞を除いて比べる
- [ ] ランクは数値で比較（S=5 > A=4 > B=3 > C=2 > D=1 > E=0）

## 12. 戦闘結果・大破・表示 → [battle.md](battle.md)、[overlay.md](overlay.md)

- [ ] `api_mvp` は 1 始まり
- [ ] ドロップは `api_get_flag[1] == 1`
- [ ] 制空は `api_kouku.api_stage1.api_disp_seiku`
- [ ] 陣形 ID: 通常 1〜6、連合 11〜14
- [ ] 大破: `0 < hp / maxhp ≤ 0.25`。ダメコンはアイコン種別 14
- [ ] 陣形の記憶キーは `{area}-{no}-{cell}-{normal|combined}`（3 要素の旧キーは読み取りのみ）
- [ ] 重ね表示の座標はズーム倍率と `scale_factor` の両方を掛ける
- [ ] 任務の戦果は `clearitemget` の `api_bounus` の `api_type == 18`
- [ ] 確定戦果があれば累積推定より優先する

## 既知のバグパターン

1. `slot` だけを走査して補強増設を見落とす
2. 四半期の年・月境界の誤り
3. 連合艦隊の随伴側（別キー・オフセット）の適用漏れ
4. HP 配列の固定長を前提にする
5. ダメージ適用後の負値を丸めない
6. 追加されたダメージ源（フェーズ）の適用漏れ
7. 常駐タスクの終了漏れ
8. イベント更新がフィルタ範囲外のレコードを混ぜる

## 重大度

- **CRITICAL**: ゲーム状態の誤り（HP、任務進捗、データ消失）
- **HIGH**: 特定条件で誤る（連合艦隊、夜戦開始、月境界）
- **MEDIUM**: 防御の欠如（null、境界、リソースリーク）
- **LOW**: コードとログ・資料の不整合
