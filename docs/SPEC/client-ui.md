# 艦これクライアント UI の解析とオフライン表示環境

最終照合: 2026-12-28 / 2cfd838

保存済みのクライアントと API 応答を使い、`scripts/offline/` で画面構成・並び順・当たり判定を調べる。解析結果は、利用者の操作を観測して画面状態を推定するためのもの。本番ゲームへ操作を送る用途には使わない。原本・復元コード・API 応答は `.offline-client/`（Git 管理外）に置く。

## 1. 版ごとの確認状況

| 版 | 識別 | 根拠の生成物 | 確認できていること |
|---|---|---|---|
| 現行（2026-12） | `main.js?version=6.3.8.1`、MD5 `a6e4de67…`、SHA-256 `8d1d93a3…` | `analysis.json`、`module-index.json`（2,207）、`ordering-verification.json`、`coverage.json`、直下の `ui-*.json`（12-13〜15） | 並び順の一致、母港・編成・改装の当たり判定、装備選択の認識参照 |
| 旧（2026-09、起動 HTML 表記 6.2.5.1） | SHA-256 `6562ab66…` | `ui-summary.json`、`atlas.html`、`click-targets.csv`（いずれも 09-06）、`ui-2026-09/` | 12 画面の採取、並び順の一致 |

アトラスと CSV は旧版のままで、現行版では作り直していない。旧版の値を現行版へ転用しない。`main.decoded.js` の行番号とモジュール番号は版ごとに変わるので、この資料では公開名で指す。

## 2. スクリプト

| スクリプト | 役割 |
|---|---|
| `analyze-client.mjs` | 文字列表と参照を復元する（ゲーム本体は実行しない） |
| `extract-modules.mjs` | モジュールを分離し、公開名・メソッド・API・配置を索引化する |
| `prepare.mjs` | 保存 API ログから応答と起動スナップショットを用意する。起動 HTML が使う 4 ライブラリだけは cdnjs から取得する |
| `server.mjs` | `http://127.0.0.1:19480/`（`KANCOLLE_OFFLINE_PORT` で変更可）でクライアントと保存応答を返す |
| `inspector.js` | PIXI の描画ツリーから配置・hitArea・変換・マスク・イベントを採取する |
| `verify-ordering.mjs` | 元の並び替え関数と `src/utils/gameClientOrdering.ts` を比較する |
| `verify-server.mjs` | 別ポートで外部 Origin・経路外参照・更新系/戦闘/決済の拒否を確認する |
| `build-report.mjs` | `atlas.html`・`click-targets.csv`・`ui-summary.json` を作る |
| `*-templates.js`、`prepare-equipment-bonus.mjs`、`akashi-bonus.mjs` | 認識参照の生成（[equipment-bonus-stars.md](equipment-bonus-stars.md)、[ship-selector-cond.md](ship-selector-cond.md)） |

モジュール番号はスクリプトに埋め込まない。`module-symbols.json` を使い公開名で引く（`window.__offlineModule('SlotUtil')`、`window.__offlineApp()`）。同名が複数ある場合は参照する定数名で絞る（`__offlineModule('ShipSortButton','ORGANIZE_FILTER')`）。

```powershell
node scripts/offline/analyze-client.mjs
node scripts/offline/extract-modules.mjs
node scripts/offline/prepare.mjs
node scripts/offline/verify-ordering.mjs
node scripts/offline/verify-server.mjs
node scripts/offline/server.mjs
node scripts/offline/build-report.mjs   # 採取後、別ターミナルで
```

## 3. 並び順

`src/utils/gameClientOrdering.ts` は元の関数（`ShipUtil`・`SlotUtil`・`SlotitemMstModel`）の独立実装。現行版との比較は、並び替え 3,015 件、装備種別 2,226 件、艦種フィルタ 256 件が一致（所持艦 629・装備 3,158 の保存データと固定シードの生成データ）。管理画面のソートには使っていない。

### 艦娘

`sortNo` はマスターの `api_sort_id`（`api_sortno` ではない）。

| モード | 第一キー | 第二キー | 第三キー |
|---|---|---|---|
| 0 | Lv ↑ | api_sort_id ↓ | 所持艦 ID ↓ |
| 1 | Lv ↓ | api_sort_id ↑ | 所持艦 ID ↑ |
| 2 | api_sort_id ↑ | Lv ↓ | 所持艦 ID ↑ |
| 3 | 所持艦 ID ↓ | | |
| 4 | 現在 HP / 最大 HP ↑ | api_sort_id ↑ | 所持艦 ID ↑ |
| 5 | api_ndock_time ↓ | api_sort_id ↑ | 所持艦 ID ↑ |
| 6 | api_cond ↓ | api_sort_id ↑ | 所持艦 ID ↑ |

近代化改修の素材艦一覧は、モード 1 のとき並べた後に配列全体を反転する（同 Lv の順も逆になる）。

艦種グループ（フィルタ ID → `api_stype`）: 0: 8,9,10,12 / 1: 7,11,18 / 2: 5,6 / 3: 3,4,21 / 4: 2 / 5: 1 / 6: 13,14 / 7: 15,16,17,19,20,22

### 装備

| モード | 比較キー（左から優先） |
|---|---|
| 0 | 表示用種別 ↑ → マスター ID ↑ → 所持 ID ↑ |
| 1 | 表示用種別 ↑ → マスター ID ↑ → 改修★ ↓ → 所持 ID ↑ |
| 2 | 表示用種別 ↑ → マスター ID ↑ → 改修★ ↑ → 所持 ID ↑ |
| 3 | 夜間水上偵察機が先頭 → 表示用種別 ↑ → マスター ID ↑ → 所持 ID ↑ |

熟練度は比較しない。モード 0〜2 は引数で素の `api_type[2]` に切り替えられる。改装の一覧は、フィルタ 15/詳細 0 → モード 1、15/151 → モード 2、詳細 31 → モード 3、ほかはモード 0。

表示用種別（マスター ID → 値）: 128・281・465 → 38、142・460 → 93、151 → 94、561 → 91、ほかは `api_type[2]`。

フィルタ用種別の変換:

| api_type[2] | api_type[3] | 値 |
|---|---|---|
| 1,2,3,4 | 16 | 81（高角砲） |
| 6,56 | 45 | 82（夜間艦戦） |
| 7,57 | 58 | 83（夜間艦爆） |
| 8,58 | 46 | 84（夜間艦攻） |
| 10 | 50 | 85（夜偵） |

並び順の一致は、候補集合・ページ位置・選択不可条件の一致を意味しない。装備の候補一覧の再構成は [equipment-bonus-stars.md](equipment-bonus-stars.md) 3 章。

## 4. 画面

オフラインページから開ける画面（ID は `harness.html`）: 0 母港、11 編成、12 補給、13 改装、14 入渠、15 工廠、21 戦績、23 図鑑、24 アイテム、25 模様替え、26 任務、31 改修工廠。公開名は PortScene、OrganizeScene、SupplyScene、RemodelScene、RepairScene、ArsenalScene、RecordScene、AlbumScene、ItemScene、InteriorScene、DutyScene、RevampScene。出撃入口の SallyScene、PracticeScene、MapScene もモジュールにあるが、画面ボタンには含めない。

画面内には多数のダイアログや下位画面があり、この一覧は全 UI ではない。`module-index.json` は機械的な索引で、分岐を人が確認した仕様書ではない。

画面ボタンは元の SceneManager を直接呼ぶため、通常の導線や開放条件は通らない。構造を調べた証拠であって、通常操作で到達できる証拠ではない。

## 5. 座標の読み方

基準はゲーム canvas の左上を (0,0) とする 1200×720。`ui-*.json`（schemaVersion 2 以降）の要素は次を持つ。

- `bounds`: 描画内容の外接矩形（当たり判定ではない）
- `hitArea` / `hitBounds`: 明示された判定形状と、その変換後の外接矩形（円の場合、矩形内の全点が反応するわけではない）
- `verifiedPoints`: PIXI の `hitTest` がその要素か子を返した点
- `visible`・`drawn`・`ancestorAllowsChildren`・`masks`・`events`
- `screenBounds`: iframe 内の CSS 座標（OS の座標ではない）

PIXI の入力探索は `visible` を見るが `alpha`・`renderable` では除外しないので、透明な面も判定になる。hitTest が通ることと、現在のゲーム状態で反応することは別。採取値は撮影時の状態に限る。画面推定に使っている座標と実測の照合は [../KNOWLEDGE/ui-regions.md](../KNOWLEDGE/ui-regions.md)。

## 6. オフライン環境の制限

- ゲームサーバーの模倣ではない。出撃・戦闘・演習戦闘・決済と、読み取り以外の API は `OFFLINE_UNSUPPORTED` を返し、本番へは問い合わせない。CSP で通信先をローカルに限定する。
- 認識参照の生成ボタンは、アプリデータの `local/` にパックを書き込む。
- パラメータに合う保存応答がない読み取りは失敗にする。未取得の音声・画像は 404 で記録する（鎮守府名画像だけ保存済みの画像で代用する）。
- 時計は起動スナップショットの日時から進む。応答ごとに保存日時が違うので、画面間の値が一致する保証はない。
- 現行版の `coverage.json` は、ログ 155 件、クライアントの API 114 種のうち成功ログあり 33 種。
