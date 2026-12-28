# 出撃任務チェッカーと海域ルート推奨

最終照合: 2026-12-20 / 2cfd838（窓の開閉の記述は 2026-12-28 / v0.6.0）

受注中の出撃・演習任務について、第1艦隊が編成条件を満たすかを判定する。任務ごとの海域別推奨編成と、任務と無関係な海域ルート推奨も同じ条件判定で扱う。進捗の数え方は [quest-progress.md](quest-progress.md)、ゲーム仕様は [../KNOWLEDGE/quest.md](../KNOWLEDGE/quest.md) を参照。

この資料は、プロジェクトの `CLAUDE.md` が「任務条件の出所の規則の詳細」として参照している。規則は「データの出所の規則」の節にある。

## 構成

| 役割 | 場所 |
|---|---|
| 任務定義データ | `src-tauri/data/sortie_quests.json` |
| 海域ルート推奨データ | `src-tauri/data/map_recommendations.json` |
| 型、読込、条件判定 | `src-tauri/src/sortie_quest/mod.rs` |
| テスト | `src-tauri/src/sortie_quest/tests.rs` |
| Tauri コマンド | `src-tauri/src/commands.rs` の `get_sortie_quests` / `check_sortie_quest_cmd` / `get_map_recommendations` / `check_map_recommendation_cmd` |
| 任務チェッカー UI | `src/components/homeport/SortieQuestChecker.tsx` / `.css`、`QuestProgressDisplay.tsx` |
| 海域ルート推奨 UI | `src/components/homeport/MapRecommendationChecker.tsx` / `.css` |
| 任務一覧ウィンドウ | `src/components/quests/QuestTab.tsx` / `.css` |
| フロント型 | `src/types/quest.ts`、`src/types/expedition.ts`（`MapRecommendation*`） |
| データ更新スクリプト | `scripts/update_sortie_conditions.py`、`update_from_wiki.py`、`add_recommended.py`、`fix_recommended_areas.py` |

両方の JSON は `include_str!` で埋め込み、`get_all_sortie_quests()` / `get_all_map_recommendations()` が `OnceLock` に一度だけパースする。パース失敗は `expect` で panic する。

## 任務定義データ

329件。`reset` の内訳は `once` 233 / `yearly` 32 / `quarterly` 17 / `weekly` 14 / `monthly` 12 / `limited` 11 / `daily` 10。

### フィールド（`SortieQuestDef`）

| フィールド | 内容 | 備考 |
|---|---|---|
| `id` | 任務の API 番号（`api_no`） | 受注中任務との照合キー。重複なし |
| `quest_id` | 文字列 ID（`Bd7`、`Bq2`、`2603B1` など） | チェッカーの選択キー。重複なし |
| `name` | 任務名 | |
| `area` | 対象海域。`/` 区切り、または「任意」「演習」 | 演習 47件、任意 21件、複数海域 159件。空文字の定義は無い |
| `rank` | 最低ランク。空は不問 | S 224 / A 47 / B 27 / C 4 / 空 27 |
| `boss_only` | ボス戦だけを数えるか | |
| `count` | 必要回数（複数海域では海域ごとの回数） | |
| `reset` | リセット周期 | |
| `no_conditions` | 編成条件が無いと確認済みなら真 | 48件。省略時は偽 |
| `counter_reset` | 進捗だけを別周期で初期化する指定 | 6件、すべて `daily` |
| `note` | 画面に出す補足 | 24件 |
| `sub_goals` | 独立したサブ目標 | 2件（Bw1、Bq2） |
| `enemy_type` | 撃沈数を数える敵艦種 | 9件。`carrier` / `transport` / `submarine` |
| `conditions` | 編成条件 | 条件あり 281件、空 48件 |
| `recommended` | 海域別の推奨編成 | 256件。フロントへは送らない（`skip_serializing`） |

`conditions` が空の48件は、すべて `no_conditions: true` である。「条件が不明」の定義は現在無い。

`SubGoal` は `name`、`count`、`boss_only`、`rank`、`area`（省略可）を持つ。Bw1（あ号作戦）は「出撃 36 / S勝利 6 / ボス到達 24 / ボス勝利 12（B以上）」、Bq2 は「2-4・6-1・6-3 がボスA以上、6-4 がボスS」を各1回。

### 文字列 ID の体系

| 形 | 件数 | 例 |
|---|---|---|
| `B<番号>` / `C<番号>` | 214 / 18 | 単発の出撃・演習 |
| `Bd` `Bw` `Bm` `Bq` `By` + 番号 | 8 / 10 / 8 / 13 / 16 | 出撃の日・週・月・季・年 |
| `Cd` `Cw` `Cm` `Cq` `Cy` + 番号 | 2 / 1 / 2 / 4 / 16 | 演習の日・週・月・季・年 |
| `<年月4桁>B<番号>` / `<年月4桁>C<番号>` | 13 / 4 | `2603B1`。期間限定として追加したもの |

年月付き ID でも `reset` は `limited` とは限らない（`2412B5` と `2604B4` は `monthly`、`2603C1`・`2603C2`・`2604C1` は `weekly`、`2603B6` は `once`）。

### 仮の API 番号

`id` が 10001〜10008 の8件（`2603B4`〜`2603B6`、`2604B1`〜`2604B4`、`2604C1`）は、`note` に「api_no要確認」と書いてある仮番号である。By16（`id` 1020）にも同じ注記がある。受注中任務との照合は `id` で行うため、実際の API 番号と違っていれば、チェッカーでは定義なし（「データなし」）の扱いになり、進捗も数えられない。実番号は未確認。

## 編成条件

`SortieQuestCondition` は `type` タグで判別する。任務条件、任務の推奨編成、海域ルート推奨の3か所で同じ型と同じ `check_condition` を使う。

| type | パラメータ | 判定 |
|---|---|---|
| `ShipCount` | `value` | 隻数 ≥ value |
| `ShipTypeCount` | `ship_type`, `stypes[]`, `value` | `stypes` の艦の隻数 ≥ value |
| `MaxShipTypeCount` | `ship_type`, `stypes[]`, `value` | `stypes` の艦の隻数 ≤ value |
| `FlagshipType` | `ship_type`, `stypes[]` | 旗艦の stype が `stypes` に含まれる |
| `OnlyShipTypes` | `desc`, `stypes[]` | 全艦の stype が `stypes` に含まれる。違反した艦名を現在値に出す |
| `ContainsShipName` | `names[]`, `count` | 艦名が `names` のどれかで始まる艦の隻数 ≥ count |
| `ContainsShipNameAny` | `names[]`, `count` | 同上 |
| `OrConditions` | `desc`, `alternatives[][]` | いずれかのグループで、グループ内の全条件が成立 |

`ContainsShipName` と `ContainsShipNameAny` の判定式は同じで、違いは表示だけである（前者は `・` 区切り、後者は `/` 区切りに「から」を付ける）。「指定した全員を含む」は、`names` の人数と `count` を同じにすることで表している。艦隊に同じ艦を重複して入れられない前提に依存した書き方である。

艦名の照合は `name_matches` による前方一致で、現在の艦名に対して行う。「那智」は「那智改二」にも合う。改装で名前が変わる艦（春日丸→大鷹 など）は、変更後の名前も `names` に入れないと合わない。

`ship_type` と `desc` は表示用の文字列で、判定には使わない。

任務定義の `conditions` で使っている数（`OrConditions` の内側を含む）: `ContainsShipName` 233、`ShipTypeCount` 143、`FlagshipType` 118、`ContainsShipNameAny` 71、`ShipCount` 18、`OnlyShipTypes` 6、`OrConditions` 3、`MaxShipTypeCount` 1。

## 判定の流れ

`check_sortie_quest_cmd(fleet_index, quest_id)` は `quest_id` に文字列 ID を取る。`GameState` から艦隊の艦を引いて `FleetShipData`（`name`、`ship_type`、`level`）にし、`check_sortie_quest` を呼ぶ。`level` を読む条件は現在無い。艦隊番号が範囲外、または艦隊が空ならエラーを返す。

`check_sortie_quest` の結果 `SortieQuestCheckResult`:

| フィールド | 内容 |
|---|---|
| `quest_id` / `quest_name` / `area` / `rank` / `boss_only` / `count` / `no_conditions` / `note` | 定義の写し |
| `conditions[]` | 条件ごとの `ConditionResult` |
| `satisfied` | （`no_conditions` が真、または条件が1つ以上ある）かつ 全条件が成立 |
| `recommended[]` | 海域ごとの `{ area, satisfied, conditions[] }`。`satisfied` は条件が1つ以上あって全部成立したとき真 |

定義に無い ID を渡すと、`quest_name` が `Unknown(<id>)`、`area` と `rank` が `?`、条件が「任務データ」1件の未充足結果を返す。

判定の対象は、チェッカーが置かれた艦隊だけである。現在は第1艦隊にしか置いていない（`FleetPanel` の `fleetIndex === 0`）。「第2艦隊で出撃」のような指定は `note` の文で示すだけで、判定には入っていない。

## データの出所の規則

### 規則

1. 任務条件（`conditions`）の第一次ソースは、ElectronicObserver の `ProgressSpecialBattle.cs`（出撃）と `ProgressPractice.cs`（演習）とする。ここに収録された任務の条件は、独自の判断で変えない。
2. 第一次ソースに無い任務に限り、wiki または任務名から補ってよい。補うときは出所のコメントを必ず残す。
3. 条件を独自に推測しない。出所が無いものは入れない。

ローカルの第一次ソース:

- `REF/ElectronicObserver/ElectronicObserver/Data/Quest/ProgressSpecialBattle.cs`
- `REF/ElectronicObserver/ElectronicObserver/Data/Quest/ProgressPractice.cs`
- 海域・ランク・回数・ボス限定の登録は同じフォルダの `QuestProgressManager.cs`（任務 ID ごとの `case`）

照合に使った `REF/ElectronicObserver` は 1f8e10e4（2026-07-28）。

### 出所を書く場所

`sortie_quests.json` に出所専用のフィールドは無い。`SortieQuestDef` にも対応するフィールドは無い。現在、出所はデータを流し込むスクリプトのコメントに書いてある。

| 出所 | 書いてある場所 |
|---|---|
| 第一次ソース由来 | `scripts/update_from_wiki.py` の `WIKI_DATA` で、該当任務に `# CS has conditions` のコメントを付け、`conditions` を持たせない |
| wiki 由来 | `scripts/update_from_wiki.py` の `WIKI_DATA` の各エントリ（任務名がキー、`conditions` を持つ） |
| 任務名由来 | `scripts/update_sortie_conditions.py` の `CONDITIONS`。任務237に `# Not in ProgressSpecialBattle.cs, but quest name makes requirement clear` と書いてある |
| 推奨編成 | `scripts/add_recommended.py` の冒頭（ぜかまし zekamashi.net を主、キトン kitongame.com を副） |

`note` は画面に出す補足で、出所欄ではない。ただし「api_no要確認」のような未確認の印は `note` に書かれている。

`SortieQuestDef` は未知のフィールドを拒否しない（`deny_unknown_fields` を付けていない）ので、JSON に出所用のキーを足しても読み込みは通る。現時点では足していない。

### 現状の内訳

条件を持つ281件を、スクリプトと第一次ソースに突き合わせた結果:

| 区分 | 件数 | 確認方法 |
|---|---|---|
| 任務 ID が `ProgressSpecialBattle.cs` / `ProgressPractice.cs` に出てくる | 65 | ID の出現で判定 |
| うち、年月付き ID の期間限定任務（234, 238, 349, 906, 907, 908） | 6 | 第一次ソース側は過去の別任務。番号の再利用であり、条件の根拠にならない |
| `update_from_wiki.py` の `WIKI_DATA` に同じ条件がある | 163 | 条件の JSON が完全一致 |
| `WIKI_DATA` に条件はあるが JSON と違う（By6, By7, By14, By15） | 4 | 後から手で直されている。直した根拠の記録は無い |
| `update_sortie_conditions.py` の任務名由来（237） | 1 | |
| どのスクリプトにも第一次ソースにも無い | 49 | 出所の記録なし |

出所の記録が無い49件: B6〜B9、Bq6、B213、B214、By16、Cm2、Cy1・Cy2・Cy4〜Cy16、C33〜C35・C46・C48・C51・C56・C57・C68・C70・C73・C75〜C77、および年月付き ID の `2412B5`、`2603B4`〜`2603B6`、`2603C1`、`2603C2`、`2604B1`〜`2604B4`、`2604C1`。

65件について、条件の中身が第一次ソースと一致しているかは照合していない。ID が出てくることだけを確認した。

条件が空の48件のうち、Bq2（854）、Bq10（872）、Bq8（893）は第一次ソースに `case` があり、854 と 872 のコメントは「要第一艦隊」である。艦種や艦名の条件は無く、`no_conditions: true` と矛盾しない。

### 条件を追加・修正するとき

1. 任務 ID で `ProgressSpecialBattle.cs` / `ProgressPractice.cs` を検索する。あれば、その条件を写す。
2. 無ければ wiki または任務名から補い、出所をスクリプトのコメントに書く（`update_sortie_conditions.py` の `CONDITIONS`、または `update_from_wiki.py` の `WIKI_DATA`）。
3. 任務の照合は任務名で行う。wiki の `Bxx` 番号と `quest_id` は一致しないことが多い（`CAUTION.md` の記載）。`update_from_wiki.py` の `normalize_name` は `！` と `!`、`\/` と `/` の違いを吸収する。
4. 推奨編成の海域は、ブログの記載をそのまま使わず、`area` と突き合わせる（`CAUTION.md` の記載）。

### スクリプトを再実行するときの注意

スクリプトは 2026-03-01 時点のままで、JSON はその後に直接編集されている。現在の JSON に対して実行すると、次の巻き戻しが起きる。

- `update_from_wiki.py` は `area`、`rank`、`boss_only`、`count` を無条件で上書きする。現在の JSON と食い違うのは23項目（17任務）。例: 撃沈数任務の `count`（Bd4 3→1、Bw4 50→1 など）、Bw1 の `count`（36→1）、Bd2 の `boss_only`、By8・By11・By14・By15 の `area`。
- `update_sortie_conditions.py` の `NEW_QUESTS` は、過去の期間限定任務（831、832、840、841、843、883、932）を追加し直す。234、238、906〜908 は現在の別任務と番号が重なっており、条件が入っているため変更されない。
- `fix_recommended_areas.py` は、`recommended` の海域が `area` と違う任務の推奨編成を、定型の埋め草（`MAP_FILLERS`）で作り直す。現在の JSON で該当するのは5件。

どのスクリプトも `sortie_quests.json` を直接書き換える。実行するなら、差分を確認してから取り込む。

## 複数海域の判定

`area` に `/` 区切りで複数の海域を書いた任務は、`sub_goals` が無ければ「全海域でそれぞれ `count` 回」を達成条件とする（[quest-progress.md](quest-progress.md) の `area` パターン）。ランクとボス限定は任務全体で1つしか持てず、海域ごとに変えたいときは `sub_goals` を使う（Bq2 だけがこの形）。

第一次ソース側の表し方は次の2つで、`QuestProgressManager.cs` の登録を見れば区別できる。

- `ProgressMultiBattle`: 海域ごとの進捗を束ねたもの。全部そろって達成（AND）。
- `ProgressBattle` / `ProgressSpecialBattle` に複数の海域を渡したもの: どの海域でも1つのカウンタが進む（合計）。

複数海域の159件（`sub_goals` を持つ Bq2 を除くと158件）を突き合わせた結果:

| 区分 | 件数 | 内容 |
|---|---|---|
| 第一次ソースも AND で、海域・回数・ランクが一致 | 31 | |
| 第一次ソースも AND だが、細部が違う | 10 | 下の表 |
| 第一次ソースは合計カウント | 3 | Bd7（226）、Bw6（229）、Bw7（241） |
| 第一次ソースに登録なし | 111 | 任務237を含む。AND か合計かを第一次ソースでは決められない |
| 年月付き ID で番号が再利用されている | 3 | 234、238、906。比較の対象外 |

### 合計カウントの3任務

| 任務 | JSON | 第一次ソース |
|---|---|---|
| Bd7（226）南西諸島海域の制海権を握れ！ | `2-1/2-2/2-3/2-4/2-5`、`count` 5 | 2-1〜2-5 のボス勝利を合計5回 |
| Bw6（229）敵東方艦隊を撃滅せよ！ | `4-1/4-2/4-3/4-4/4-5`、`count` 12 | 4-1〜4-5 のボス勝利を合計12回 |
| Bw7（241）敵北方艦隊主力を撃滅せよ！ | `3-3/3-4/3-5`、`count` 5 | 3-3〜3-5 のボス勝利を合計5回 |

現行の実装では、これらは「各海域で5回（12回）ずつ」と扱われ、ゲーム側で達成してもアプリの進捗は未達のまま残る。`REF/KC3Kai/src/data/quests_meta.json` でも、この3任務のカウンタは1本（`tracking` が1要素）である。

### AND だが細部が違う10任務

| 任務 | JSON | 第一次ソース |
|---|---|---|
| B111（876） | 1-4/1-6 を A・ボスで各2 | 1-6 は終点到達2回（ランク不問） |
| B115（880）、B120（887）、B141（902）、By2（905） | 1-6 を他海域と同じランク・ボス条件で1回 | 1-6 は終点到達1回 |
| B132（897） | 1-6 を S・ボスで1回 | 1-6 は終点到達2回 |
| By3（912） | 各海域 A | 同じ番号の登録が2つあり、片方は A、もう片方（コメント `By4`）は S |
| B131（896）、B164（936） | `7-2`（ゲージ不問） | 7-2 は第2ゲージ |
| By5（928） | `4-2/7-2/7-3`、各1回 | 4-2・7-2(第2)・7-3(第2) を各2回 |

1-6 はゴールに戦闘が無い海域で、第一次ソースは「終点到達」として別に扱っている。このアプリは戦闘結果でしか進捗を数えないため、1-6 を含む任務（22件）の 1-6 の分は自動では進まず、手動で直す必要がある。1-6 だけを対象にする B60、B71、B72、B73、Bq3 は `rank` 空・`boss_only` 偽なので、1-6 の途中の戦闘1回ごとに加算される。

### 任務237（B138）「羽黒」「神風」、出撃せよ！

現状:

- データ: `area` は `2-1/2-2/2-3`、`rank` S、`boss_only` 真、`count` 1、`reset` once。条件は `ContainsShipName`（羽黒・神風、2隻）。`recommended` は3海域ぶんある。
- 実装: `sub_goals` が無いので `area` パターンになり、2-1・2-2・2-3 の3海域すべてでボスS勝利を1回ずつ取ると達成と判断する（AND）。
- 第一次ソース: `QuestProgressManager.cs` に `case 237` は無く、`ProgressSpecialBattle.cs` にも 237 は出てこない。条件は `update_sortie_conditions.py` が任務名から補ったものである。
- `REF/KC3Kai/src/data/quests_meta.json` の 237 は `unlock` だけで、カウンタの定義が無い。

ゲーム上の達成条件が「3海域すべて」か「いずれか」かは、手元の資料からは確認できていない。「いずれか」だった場合、1海域で達成してもアプリの表示は未達のまま残り、手動で残りの海域を埋めるまで「達成」にならない。編成条件の判定（OK/NG）はどちらでも変わらない。

同じ事情は、第一次ソースに登録の無い複数海域任務111件に共通する。

## 推奨編成と海域ルート推奨

| | 任務の推奨編成 | 海域ルート推奨 |
|---|---|---|
| データ | `sortie_quests.json` の `recommended[]` | `map_recommendations.json` |
| 単位 | 任務 × 海域 | 海域 × ルート |
| 型 | `MapRecommendation { area, fleet[] }` | `MapRecommendationDef { area, name, routes[] }`、`MapRecommendationRoute { desc, fleet[] }` |
| 判定 | `check_sortie_quest` の中 | `check_map_recommendation(area, fleet)` |
| 出所 | `add_recommended.py`（ぜかまし・キトン） | 記録なし。生成スクリプトは無い |

`recommended` を持つのは256件。持たない73件は、演習47、任意16、海域指定あり10。`recommended` の海域が `area` と一致しない任務が5件ある。

`map_recommendations.json` は36海域（1-1〜7-5）。ルートは海域ごとに1〜4本で、`desc` に経路と編成の説明を書く。条件の内訳は `MaxShipTypeCount` 83、`ShipTypeCount` 76、`ShipCount` 45、`ContainsShipName` 4。`fleet` と `routes` は `skip_serializing` で、フロントへは海域と名前だけを送る。

`check_map_recommendation` は、ルートごとに `{ desc, satisfied, conditions[] }` を返す。`satisfied` は条件が1つ以上あって全部成立したとき真。定義に無い海域は `name` が `Unknown(<area>)`、ルート空で返す。

## フロントエンド

### SortieQuestChecker

第1艦隊のパネルにだけ出る。

- 選択肢は受注中の任務から作る。カテゴリ 1（編成）、2・8・9・10（出撃）、3（演習）だけを載せ、出撃・演習・編成の順にグループ化する。受注中任務が無いときは「任務画面を開いて下さい」と出す。
- 定義のある任務は `quest_id 任務名`、定義の無い任務はゲームの題名を出す。定義の無い任務のキーは `api_<API番号>`（`API_QUEST_PREFIX`）で、選ぶと「データなし」だけを表示し、コマンドは呼ばない。
- 選択は `localStorage` の `sortie-quest-fleet-<fleetIndex>`（`STORAGE_KEYS.sortieQuestFleet`）に保存する。
- `quest-started` を受けると、次の任務一覧更新でその任務を自動選択する（カテゴリ 2・3・8以上のみ。編成任務は対象外）。
- `quest-stopped` を受けると、どの任務が止まったかにかかわらず選択を解除する。選択中の任務が受注中でなくなったときも解除する。
- `portDataVersion` が変わるたびに再判定する。

表示は上から順に、海域・ボス/ランク・回数と判定（`OK` / `NG` / `条件なし` / `条件不明`）、`note`、条件の一覧、海域別の推奨編成、進捗（`QuestProgressDisplay`）。

海域別の推奨編成の行には、その海域の進捗プルダウン（0〜上限）が付く。達成済みの海域は「達成済」と出し、条件の一覧を畳む。推奨編成が無い海域は「未達」/「達成済」とプルダウンだけを出す。プルダウンの変更は `update_quest_progress` を呼ぶ。

### MapRecommendationChecker

第1艦隊のパネルで、任務チェッカーの上に出る。常に第1艦隊（`fleetIndex: 0`）で判定する。

- 選択肢は海域番号の先頭でグループ化する（「第1海域」など）。
- 選択は `localStorage` の `map-rec-area`（`STORAGE_KEYS.MAP_REC_AREA`）に保存する。
- ルートごとに `desc` と `OK` / `NG`、条件の一覧を出す。

### QuestTab（任務ウィンドウ）

ウィンドウラベル `quests`（800×800）。ゲームウィンドウ上部バーの「任務」ボタンが `toggle_view { view: "quests" }` を呼ぶ。

- 表示の切り替えは「カテゴリ別」と「海域別 (同時達成)」。初期は海域別。
- 既定では、受注中・ピン留め済み・`reset` が `once` 以外の任務だけを出す。「単発任務をすべて表示」で全件になる。
- ピン留めは `localStorage` の `pinned_quests` に文字列 ID の配列で保存する（`STORAGE_KEYS` には入っていない）。
- 海域別では、その海域でピン留めした任務の編成条件をまとめて出す（`getCombinedRequirements`）。隻数の下限は最大値、上限は最小値を取り、それ以外の条件は文として並べる。
- カード1枚に、文字列 ID、任務名、海域、周期、進捗を出す。

`RESET_ORDER` と `RESET_LABELS` に `limited` が無い。このため、カテゴリ別の表示では `limited` の11任務が出ず、海域別のカードでは周期の欄が空になる。

## テスト

`src-tauri/src/sortie_quest/tests.rs`。

| テスト | 確認内容 |
|---|---|
| `test_json_loads` | 200件超、Bm1 の内容、周期ごとの最低件数 |
| `test_ship_name_match` | Bm1 が改二の艦名で成立する（前方一致） |
| `test_bm4_battleship_condition` | Bm4 の指定戦艦3隻と戦艦級の上限 |
| `test_bq13_or_conditions` | Bq13 の `OrConditions` の両分岐と不成立 |
| `test_bq2_sub_goals` | Bq2 のサブ目標4件と 6-4 の S 指定 |
| `test_c23_c27_once` | C23・C27 が `once` |
| `test_exercise_counter_reset` | Cm1・Cq1〜Cq4 の `counter_reset` が `daily` |
| `test_existing_conditions_unchanged` | Bm1・Bm3・Bm6・Bm7・Bq6・Bq7 の条件数 |
| `test_map_recommendations_json_loads` | 20海域以上、1-1 の名前 |
| `test_map_recommendation_check` | 2-5 の2本目のルートが成立する編成 |

フロント側（`SortieQuestChecker`、`MapRecommendationChecker`、`QuestTab`）にテストは無い。

## 未対応・既知の差

- 出所専用のフィールドが無く、出所の記録が無い条件が49件ある。
- 仮の API 番号（10001〜10008、および By16 の 1020）の実番号が未確認。
- 合計カウントの3任務（Bd7、Bw6、Bw7）が AND 扱いになっている。
- 任務237を含む、第一次ソースに登録の無い複数海域任務の達成条件（AND か合計か）が未確認。
- 1-6 の終点到達を数えられない。
- Bd1（201）と Bd2（216）の `rank` が第一次ソースと逆になっている。JSON は 201 が不問・216 が B以上、`QuestProgressManager.cs` は 201 が勝利1回（B以上）・216 が戦闘1回（不問）。
- 編成任務（カテゴリ 1）は選択肢に出るが、定義データが無いため常に「データなし」になる。
- 判定は第1艦隊だけが対象で、連合艦隊や第2艦隊指定の任務には対応していない。
