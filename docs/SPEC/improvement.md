# 装備改修一覧

最終照合: 2026-12-20 / 2cfd838（窓の開閉の記述は 2026-12-28 / v0.6.0）

明石の工廠で改修できる装備を一覧にし、今日の曜日と現在の2番艦で改修できるか、素材が足りるかを示す。改修そのものは利用者がゲーム画面で行う。仕様の根拠は [../KNOWLEDGE/equipment.md](../KNOWLEDGE/equipment.md)。

独立ウィンドウ `improvement`（1100×800、初期は非表示）。ゲーム上部バーの改修ボタンが `toggle_view { view: "improvement" }` を呼ぶ。ウィンドウの扱いは [windows.md](windows.md)。

## 構成

| 役割 | 場所 |
|---|---|
| 改修レシピ | `src-tauri/data/equipment_upgrades.json`（`include_str!`。BOM があれば除いて `OnceLock` に1回パース） |
| 一覧の組み立てと履歴の読み書き | `src-tauri/src/improvement/mod.rs` |
| 改修成功の反映 | `src-tauri/src/api/parse.rs`（`remodel_slot`）、`src-tauri/src/api/dispatch.rs`（`apply_remodel_slot_inventory`） |
| コマンド | `commands.rs` の `get_improvement_list` / `clear_improved_history` |
| 画面 | `src/components/improvement/ImprovementTab.tsx` / `.css`、型 `src/types/improvement.ts` |

## レシピデータ

装備ごとに `{ eq_id, improvement[], convert_to[], upgrade_for[] }`。現在381件で、うち改修経路を持つのは372件（412経路）。経路が空の9件は素材参照用で、一覧に出さない。`convert_to` / `upgrade_for` は読むだけで使わない。

経路は `helpers[] { ship_ids, days }`（曜日は 0=日〜6=土、`ship_ids` が空なら2番艦不問）、`convert { id_after, lvl_after }`（更新しない経路は無し）、`costs`。`costs` は `fuel` / `ammo` / `steel` / `baux`、段階別の `p1`（★0〜5）・`p2`（★6〜9）・`conv`（更新）、★別追加素材 `extra[] { levels, equips, consumable }`。`levels` は到達後の★（8 は ★7→★8）。

Rust が読むのは `helpers`、`convert` の有無、各段階と `extra` の `equips`（装備素材）だけ。開発資材・改修資材・`consumable`（特殊資材）・燃弾鋼ボは読まず、判定にも画面にも使わない。

## 一覧の組み立て（`build_improvement_list`）

マスターに無い装備は出さない。曜日は JST の暦日（0時区切り）。2番艦は第1艦隊の2隻目。

| 項目 | 内容 |
|---|---|
| `available_today` | どれかの経路の担当艦に今日の曜日がある |
| `matches_secretary` | 今日の曜日で現在の2番艦が担当（`ship_ids` 空を含む） |
| `today_helpers` | 今日の担当艦（艦名で重複排除）。所持していれば最高 Lv。`ship_ids` が空の経路は何も足さず、表示は `-` |
| `owned_count` / `owned_levels` | 改修元の所持数（ロック込み）と ★別の内訳 |
| `consumed_equips` | 装備素材。全経路の段階ごとの最大値 `[p1, p2, conv]` と所持数。`extra` は到達★が6以下を含めば p1、それ以外は p2 に入れる |
| `equipment_ready` | 所持しているどれかの★で、その段階の装備素材と次の★の追加素材が足りる（改修元の1個は素材数に含めない） |
| `can_improve_now` | 同じ経路で `equipment_ready` と今日の曜日・2番艦が両立 |
| `previously_improved` | 改修履歴にある |
| `sort_value` / `type_name` | `item_type` ごとの代表ステータスと装備種名（未対応の種別は「その他」） |

★10（max）は `convert` がある経路の `conv` だけを見る。資材の残量は見ないので、「改修可」でも資材不足はありうる。

## 改修の反映と履歴

`api_req_kousyou/remodel_slot` が成功（`api_remodel_flag == 1`）したら、`api_use_slot_id` の装備を所持一覧から消し、対象を `api_after_slot` で置き換える（熟練度は引き継ぐ）。改修前の装備 ID（取れなければ応答・要求の ID）を履歴に足して保存し、Drive 同期に知らせ、`improvement-updated` を送る。

履歴は `sync/improved_equipment.json`（装備 ID の配列）。設定タブから消去できる。保存ファイル全体は [../CODEMAPS/data.md](../CODEMAPS/data.md)。

## 画面

`portDataVersion` の変化と `improvement-updated` で取り直す。

- 並び順: 今日改修可 → 現行イベント編成で使う装備（`src/data/eventEquipmentUsage.json`）→ 改修実績あり → `sort_value` 降順 → 名前。
- ヘッダー: 曜日、2番艦、イベント使用件数、今日の件数。
- 装備種の絞り込みは `localStorage` の `improvement-type-filters`。
- 行: 装備名、種別、元装備数、「改修可」/「装備OK」、「イベント」印、素材 `必要×p1/p2/conv (所持n)`、実績の ★、担当艦と Lv（未所持は別表示）。
- 項目が空なら「マスターデータ未読込」。

`ImprovementTab.test.ts` はイベント使用数の参照だけを確認する。Rust 側は `mod.rs`（素材判定・担当艦）と `dispatch.rs`（在庫反映）に単体テストがある。

## レシピの同期と監査

| コマンド | スクリプト | 動作 |
|---|---|---|
| `npm run sync:improvements` | `scripts/sync-improvements-from-akashi.mjs` | ElectronicObserverEN の `EquipmentUpgrades.json` を取得し、**スクリプトに書き込んだ固定の補正**を当てて JSON を上書き。akashi-list は読まない |
| `npm run audit:improvements` | `scripts/audit-akashi-improvements.mjs` | akashi-list.me の詳細ページと、燃弾鋼ボ・段階別コスト・追加素材・更新先・曜日を照合し、`.reports/akashi-improvement-audit.{json,md}` に出力。`--upstream` で手元の代わりに上流データを照合 |
| `npm run report:improvement-cost-diff` | `scripts/report-improvement-cost-diff.mjs` | `HEAD` の JSON と作業中の JSON の差を `.reports/akashi-material-cost-differences.{json,md}` に出力 |

レシピ更新は、同期 → 監査 → 差分があれば同期スクリプトの補正を直す、の順。上流が直った項目の補正は残り続けるので、監査で確かめる。現在の JSON に補正を当て直しても内容は変わらない（2026-12-28 確認）。直近の監査レポートは 2026-07-29 生成で差分0件。
