# フロントエンド設計（React）

最終照合: 2026-12-28 / v0.6.0

React 19 + TypeScript の単一バンドルを 6 つの Tauri ウィンドウが共有し、ウィンドウラベルで表示内容を切り替える。状態管理ライブラリは使わず、`src/App.tsx` の `useState` と各コンポーネントのローカル状態だけで構成する。ファイル単位の地図は [../CODEMAPS/frontend.md](../CODEMAPS/frontend.md)、保存データは [../CODEMAPS/data.md](../CODEMAPS/data.md) を参照。

## 1. ウィンドウとビュー

`src/App.tsx` の `VIEW_MODE` が `getCurrentWindow().label` から起動時に一度だけ決まる。ラベルが下表以外なら `management` 扱い。

| ラベル | タイトル (`tauri.conf.json`) | 既定サイズ | 描画するもの | UI 倍率 |
|---|---|---|---|---|
| `management` | KanColle Browser | 1400x900 | タブ 5 枚（Debug を出すと 6 枚） | `ui-zoom`（既定 135） |
| `kantai` | KanColle Browser - 艦隊 | 600x900 | `KantaiView` | `kc-kantai-ui-zoom`（既定 135、ウィンドウ下端のスライダー） |
| `quests` | KanColle Browser - 任務 | 800x800 | `QuestTab` | なし（倍率指定なし） |
| `improvement` | KanColle Browser - 改修 | 1100x800 | `ImprovementTab` | `ui-zoom` |
| `ships` | KanColle Browser - 艦娘 | 1200x800 | `ShipListTab` | `ui-zoom` |
| `event` | KanColle Browser - イベント | 1100x760 | `EventTab` | `ui-zoom` |

- 全ウィンドウは `visible: false` で定義され、ゲームウィンドウ上部のコントロールバー（`src-tauri/src/game_init.js` の `#kc-control-bar`）のボタンが `toggle_view` を呼んで開閉する（[windows.md](windows.md) 6・7 節）。
- 閉じるボタンは破棄ではなく非表示（`window_toggle.rs` の `intercept_close_as_hide`）。React は一度マウントされたら終了まで生き続ける。
- **どのウィンドウも `App` 全体を実行する**。状態・イベント購読・初期 `invoke`（当月の戦闘ログ取得を含む）は 6 ウィンドウそれぞれで動き、最後の `return` だけが分岐する。
- `ui-zoom` は `src/hooks/useUiZoom.ts` が読み書きする。設定タブのスライダーを動かすと、`storage` イベントで開いている `improvement` / `ships` / `event` にもすぐ反映される。

## 2. 管理ウィンドウ

上から「タブバー → 本文」。タブバーの右端に通信中継（プロキシ）の状態を出す（「通信中継 19080」。起動中は「通信中継を起動中…」）。

タブは `activeTab`（型 `TabId` = `"homeport" | "battle" | "equips" | "overlay" | "options" | "debug"`、`src/types/common.ts`）で切り替え、条件付きレンダリングなので切替のたびにアンマウントされる。選んだタブはアプリが `local/management_tab.json` に残し、次の起動で `src/hooks/useManagementTab.ts` が `get_management_tab` で読む。`localStorage` は書き込みが遅れ、切り替えた直後に閉じると失われるので使わない。バーのボタンからは `management-tab-requested` で切り替わり、切り替わった結果を `report_management_tab` で返す。

| 並び | 表示名 | TabId | コンポーネント | 備考 |
|---|---|---|---|---|
| 左1 | 母港 | `homeport` | `HomeportTab` | |
| 左2 | 戦闘 | `battle` | `BattleTab` | クリック時に `refreshBattleLogs()`。バッジは読み込み済み件数 `battleLogs.length` |
| 左3 | 装備 | `equips` | `EquipListTab` | |
| 左4 | 重ね表示 | `overlay` | `OverlaySettingsTab` | |
| 右 | Debug | `debug` | `DebugTab` | 設定タブの「デバッグ画面」を ON にしたときだけ出る（`localStorage["show-debug-tab"]`） |
| 左5 | 設定 | `options` | `SettingsTab` | |

### 2.1 母港タブ（`components/homeport/HomeportTab.tsx`）

`portData` が無い間は「ゲーム画面で母港画面を開くとAPIデータが読み込まれます。」だけを出す。

- 上段バー: 提督名 / Lv / 階級（`getRankName`）/ 艦数、戦果、資源 8 種（燃・弾・鋼・ボ・修・建・開・改）、入渠ドック（残り時間は `formatRemaining`）。
- 戦果: `senkaData.tracking_active` のときだけ表示。`is_confirmed_base` が偽なら「戦果:ランキング画面で確認してください」。内訳は `title` 属性（ホバー）にしか出ない。`senkaCheckpoint` が立つと 10 秒間「ランキング更新を通過しました…」を出す。
- 艦隊: `portData.fleets` の全艦隊を `FleetPanel` で並べる。操作要素は `FleetPanel` 内の select だけ。
- API ログ: `showApiLog` が真のときだけ下部に出る。ヘッダクリックで折りたたみ（`logCollapsed`、保存しない）。

`FleetPanel`（`kantai` ウィンドウと共用）:

| 要素 | 内容 |
|---|---|
| ヘッダ | `#<id> <艦隊名>`、速力タグ（最低 `soku` が 20 以上=最速、15 以上=高速+、10 以上=高速、それ未満=低速混合）、遠征中は遠征名と残り時間 |
| 艦行 | 艦名、Lv、`HpBar`、cond（`condColor` / `condBgClass`）、ダメコン・司令部施設「司」・特殊装備・先制対潜のアイコン（名称は `title`）。アイコン画像は `weaponIconSheet`（`get_cached_resource` で取る `kcs2/img/common/common_icon_weapon.png`）。未取得時は代替マーク |
| 配列位置 0 の艦隊 | `MapRecommendationChecker` と `SortieQuestChecker` |
| 配列位置 1 以降 | `ExpeditionChecker` |

| コンポーネント | 操作要素 | 呼ぶコマンド | 保存 |
|---|---|---|---|
| `MapRecommendationChecker` | 海域 select（`第N海域` で optgroup、空選択で解除） | `check_map_recommendation_cmd { fleetIndex: 0, area }`（艦隊は 0 固定） | `map-rec-area` |
| `SortieQuestChecker` | 任務 select（受注中のうち category 1/2/3/8/9/10。出撃→演習→編成の順に optgroup）、海域ごとの達成数 select | `check_sortie_quest_cmd { fleetIndex, questId }`、`update_quest_progress { questId, area, count }` | `sortie-quest-fleet-<index>` |
| `QuestProgressDisplay` | 達成数 select（sub_goals 任務は目標ごと、カウンタ任務は 1 個） | `update_quest_progress` | なし |
| `ExpeditionChecker` | 遠征 select（空選択に戻しても解除されない） | `check_expedition_cmd { fleetIndex, expeditionId }` | `expedition-fleet-<index>` |

- 3 つのチェッカーは `portDataVersion` が変わるたびに選択中の対象を再判定する。
- `SortieQuestChecker` は `quest-started` で受注直後の任務（category 2/3/8 以上）を自動選択し、`quest-stopped` または受注一覧から消えたとき選択を解除する。定義 JSON に無い任務は `api_<id>` キー（`API_QUEST_PREFIX`）で扱い、判定せず「データなし」を出す。
- 判定結果の表示: 任務は OK / NG / 条件なし / 条件不明 / データなし、遠征は 大成功 / 成功 / 失敗、海域推奨はルートごとに OK / NG。条件行は「条件名 現在値 / 必要値」。

### 2.2 戦闘タブ（`components/battle/`）

一覧（`BattleTab`）と詳細（`BattleDetailView`）を `selectedRecord` で切り替える。

| 要素 | 動作 |
|---|---|
| `DateRangePicker` | ボタンでカレンダーを開き、開始日→終了日の 2 クリックで確定（逆順は自動入替）。外側クリックで閉じる |
| 今日 / 今月 / 全て | `onDateChange` で期間を変更。「全て」は `("", "")` |
| マップ select | 読み込み済みレコードを `map_display` で絞る（`mapFilter`、保存しない） |
| 件数 | `<絞り込み後>件 / <totalRecords>件` |
| 更新 | `refreshBattleLogs()` |
| レコード行 | クリックで詳細へ。海域、出撃中バッジ（`end_time` 無し）、艦隊、勝敗、艦名、ドロップ、開始時刻 |

`refreshBattleLogs`（`App.tsx`）は期間があれば `get_battle_logs { dateFrom, dateTo }`（`YYYYMMDD`）、無ければ `{ limit: 200, offset: 0 }` を呼ぶ。既定期間は当月 1 日〜末日。

詳細画面:

- ヘッダ: 「← 戻る」、海域、艦隊、開始時刻、「制空計算」（`buildPredeckUrl` で `https://noro6.github.io/kc-web/?predeck=...` を作り `openUrl` で既定ブラウザを開く）。
- 上段 `MapRouteView`: `get_map_layout { mapDisplay }` を最大 30 回・1 秒間隔で再試行（`loadMapLayout`）。`ready` ならスプライトシートを SVG で合成、未取得なら座標と点線だけ描く。通過マスの丸をクリックすると下段の該当戦闘へスクロールし 1.5 秒ハイライト。
- 中央のスプリッター: ドラッグで上下比を変更（`mapRatio` 0.15〜0.8、初期 0.4、保存しない）。
- 下段 `BattleNodeDetail`: 戦闘のあるマスだけ。マス名（`getNodeLabel`）、種別、勝敗、敵艦隊名、MVP、経験値、夜戦、ドロップ、陣形と交戦形態、制空と機数、味方・敵の `BattleHpBar`。表示用の対応表は `components/battle/constants.ts`。

### 2.3 装備タブ（`components/equips/EquipListTab.tsx`）

`get_equipment_list` を `portDataVersion` ごとに取得。装備種ボタン（複数選択、`equip-type-filters` に保存）と「全表示」。列は 装備名 / 装備種 / 個数 / ロック / 改修内訳。並び替えは無い（バックエンドの装備種→名前順）。

### 2.4 重ね表示タブ（`components/overlay-settings/OverlaySettingsTab.tsx`）

ゲーム画面に重ねる表示の ON/OFF スイッチ 7 個。マウント時に全 `get_*` を読み、切替時は `set_*({ enabled })` を呼んで失敗したら元に戻す。保存中は全スイッチが無効になる。バーから変えたときは `overlay-settings-changed` を受けて読み直す。

| 表示名 | get / set コマンド |
|---|---|
| 装備★ | `get_equipment_bonus_enabled` / `set_equipment_bonus_enabled` |
| ミニマップ | `get_minimap_enabled` / `set_minimap_enabled` |
| 陣形候補 | `get_formation_hint_enabled` / `set_formation_hint_enabled` |
| 戦闘情報 | `get_battle_info_enabled` / `set_battle_info_enabled` |
| Cond | `get_fleet_cond_enabled` / `set_fleet_cond_enabled` |
| 修理タイマー | `get_support_timer_enabled` / `set_support_timer_enabled` |
| 大破警告 | `get_taiha_alert_enabled` / `set_taiha_alert_enabled` |

値は `localStorage` ではなくバックエンドのフラグファイルに保存される（[../CODEMAPS/data.md](../CODEMAPS/data.md)）。

### 2.5 Debug タブ（`components/debug/DebugTab.tsx`）

- 現在認識中の画面（`get_current_screen` + `screen-changed`、艦隊は `get_current_fleet` + `fleet-view-changed`、任務画面の絞り込みは `get_quest_filters` + `quest-filters-changed`）。英名に `SCREEN_JA` の和名を併記。
- 全画面サンプル件数（`get_screen_sample_summary`。保存先はホバーの `title`）。
- ボタン: 「⏸ 一時停止 / ▶ 再開」（購読は続けたまま反映だけ止める）、「🗑 クリア」（クリックと API の一覧を消す）。
- 直近クリック表（`click-event`、最大 30 件。`click-screenshot` で縮小画像を後付け）と直近 API 表（`kancolle-api`、最大 30 件）。
- `click-screenshot` はバックエンド側の定数が `#[cfg(debug_assertions)]`（`src-tauri/src/events.rs`）。リリースビルドでの発火有無はフロント側のコードからは決まらない。

### 2.6 設定タブ（`components/settings/SettingsTab.tsx`）

| セクション | 要素 | 動作 |
|---|---|---|
| 表示 | UIサイズ スライダー（50〜200、5 刻み）、リセット（135） | `onZoomChange` + `localStorage["ui-zoom"]` |
| スクリーンショット | 保存フォルダ入力、参照、ファイル名入力、既定値、設定を保存 | `get_screenshot_settings` / `choose_screenshot_directory` / `get_default_screenshot_settings` / `set_screenshot_settings { settings }`。入力しただけでは保存されない。「既定値」は即保存 |
| Google Drive 同期 | 未認証: 「Googleでログイン」。認証済み: アカウント表示、状態、手動同期、ログアウト、最終同期 | `drive_login` → `get_drive_status` / `drive_force_sync` / `drive_logout`。詳細は [drive-sync.md](drive-sync.md) |
| 開発者オプション | APIログ表示、全ログ保存 | `localStorage["show-api-log"]` / `set_raw_api_enabled { enabled }` |
| データクリア | `ClearButton` 8 個 | 下表 |

`ClearButton` は「クリア → 実行 / 取消」の 2 段階。結果メッセージは 5 秒で消える。

| 表示名 | コマンド | 完了時 |
|---|---|---|
| 改修履歴 | `clear_improved_history` | |
| 戦闘ログ | `clear_battle_logs` | `App` の `battleLogs` と件数を空にする |
| 生APIダンプ | `clear_raw_api` | |
| 任務進捗 | `clear_quest_progress` | |
| ブラウザキャッシュ | `clear_browser_cache` | |
| 保存リソース | `clear_resource_cache` | |
| Cookie | `clear_cookies` | |
| ブラウザデータ全削除 | `reset_browser_data` | |

## 3. 艦隊ウィンドウ（`components/kantai/`）

- 上部タブ: 第1艦隊〜第4艦隊（存在しない艦隊は無効）と「🛩 基地」（基地航空隊、`AirBaseTab`）。選択は `kc-kantai-fleet-id` に保存。
- ゲーム側で艦隊タブを押すと `fleet-view-changed`（1〜4）で自動的に同じ艦隊へ切り替わる。`null` のときは変えない。
- 艦隊タブの本文は `FleetPanel` 1 枚（母港タブと同じ。第1艦隊なら海域推奨と任務、第2〜4なら遠征）。
- 下端: UI 倍率スライダー（50〜200）と「↺」（135 に戻す）。
- `AirBaseTab`: `get_air_bases` + `air-base-updated`。配備機のある海域だけを海域ボタンで切り替え（2 海域以上のときだけボタンを出す）。基地ごとに行動（待機/出撃/防空/退避/休息）、戦闘行動半径、4 中隊（機数・熟練度・改修・疲労・配置転換中）、最新出撃結果（波ごとの制空・喪失機・与ダメージ）。

## 4. 任務ウィンドウ（`components/quests/QuestTab.tsx`）

`App` から `sortieQuests` / `activeQuests` / `questProgress` を受け取るだけで、コマンドは呼ばない。

| 要素 | 動作 |
|---|---|
| カテゴリ別 / 海域別 (同時達成) | `viewMode`（初期 `area`、保存しない） |
| 単発任務をすべて表示 | `showAllOnce`（保存しない）。OFF のときは受注中・ピン留め・定期任務だけ出す |
| カードのチェックボックス | ピン留め。`localStorage["pinned_quests"]`。バッジ表記は「選択中」 |

- 遂行中の任務は、どちらの表示でも先頭の「遂行中」にまとめて出す（元の区切りの中にも残る）。
- カテゴリ別は reset 種別（デイリー〜単発、その他）で区切る。海域別は `area` を `/` で分割して海域ごとに並べ、ピン留めした任務の編成条件を `getCombinedRequirements` でまとめて出す。
- 進捗は表示だけで、ここからは変更できない（変更は母港タブ / 艦隊ウィンドウの select）。

## 5. 改修ウィンドウ（`components/improvement/ImprovementTab.tsx`）

- `get_improvement_list` を `portDataVersion` と `improvement-updated` で再取得。
- ヘッダ: 曜日、2番艦、`◆ イベント使用 N件`、`本日 x/y件`。
- 装備種ボタン（`improvement-type-filters`）と「全表示」。
- 並び順（固定）: 本日改修可 → イベント使用（`src/data/eventEquipmentUsage.json`）→ 改修歴あり → `sort_value` 降順 → 名前。
- 行: 装備名、装備種、元装備の所持数（★別内訳は `title`）、「改修可」/「装備OK」バッジ、「イベント」バッジ、改修歴「★」、本日の担当艦と Lv、消費装備（必要数 ★0-5/★6-9/更新 と所持数）。担当艦と消費装備は省略せず折り返す。
- 行に操作要素は無い。

装備・改修・艦娘の 3 画面は、名前検索（`components/common/NameSearch.tsx`、照合は `utils/text.ts`）と種類の絞り込みを併用できる。検索は空白区切りの全部の語を含むものを残し、全角・半角と大文字・小文字を区別しない。検索した語は保存しない。

装備種・艦種の絞り込みは `src/utils/typeGroups.ts` が名前でまとめる。ゲームのデータでは別の ID が同じ名前を持つ（戦艦、その他など）ので、ID ごとに並べると同じボタンが並ぶ。0.6.0 より前に片方の ID だけ保存した選択は、同じ名前の ID 全部へ広げて使う（`expandSelection`）。装備・改修・艦娘の 3 画面で共用する。

## 6. 艦娘ウィンドウ（`components/ships/ShipListTab.tsx`）

- `get_ship_list` を `portDataVersion` ごとに取得。
- 出撃札フィルタ: 札を持つ艦がいるときだけ行が出る（札N / 札なし / 解除）。保存しない。札名は API に無いので番号と固定色（`SALLY_COLORS`）。
- 艦種フィルタ: `ship-stype-filters` に保存。「全表示」で解除。
- 列見出しクリックで並び替え（名前 / 札 / 艦種 / Lv / 火力 / 雷装 / 対空 / 装甲 / 対潜 / 回避 / 索敵 / 運 / cond / 鍵）。初期は Lv 降順。並び順は保存しない。

## 7. イベントウィンドウ（`components/event/EventTab.tsx`）

2026 年夏イベント（海域 ID 621〜625）専用。海域・ギミック条件・ボスマス・最終形態 HP は同ファイルの `EVENT_MAPS` に直書きされている。

- 取得: `get_event_map_statuses` と `get_battle_logs { limit: 3000, offset: 0 }` をマウント時に 1 回。以後は `event-map-updated` / `sortie-update` / `sortie-complete` で更新。
- 上部: E1〜E5 ボタン（突破済み / 甲乙丙丁作戦 / 未選択）。初期選択は「未突破で難易度選択済みのうち map_id 最大」、無ければ E1。
- ヘッダ: 海域名、作戦名、現在の攻略段階。難易度未選択のときは甲の条件を仮表示。
- 現在の段階がギミック: 条件ごとに自動集計した回数（`calculateGimmickProgress`）。手動で数を直す UI は無い。
- 現在の段階がゲージ: 現在 HP / 最大 HP と進行率、ラスダン判定（`isLastDance`）、暫定値バッジ。
- 編成リンク: 段階ごとに「島風編成」「子猫編成」、最終ゲージのラスダン時は装甲破砕用も出す。ボタンは `resolve_event_formation_data { sourceUrl }` と `get_owned_formation_inventory` を呼び、`adaptOwnedFormationData`（`src/utils/ownedFormation.ts`、遅延 import）で所持装備に置き換えた kc-web の URL を `openUrl` で開く。結果は「N枠を所持装備で再現」または「不足 N枠: …」。仕様は [../KNOWLEDGE/event-formation-optimization.md](../KNOWLEDGE/event-formation-optimization.md)。

## 8. `App.tsx` の状態

| 状態 | 初期値 | 用途 |
|---|---|---|
| `proxyPort` | 0 | タブバー右端の表示 |
| `portData` | null | 母港データ |
| `senkaData` / `senkaCheckpoint` | null / false | 戦果と通過通知（10 秒） |
| `apiLog` | [] | API ログ（直近 201 件まで保持） |
| `now` | `Date.now()` | 1 秒ごとに更新（残り時間表示） |
| `expeditions` / `sortieQuests` / `mapRecommendations` | [] | 同梱定義（起動時に 1 回取得） |
| `activeQuests` / `questProgress` | [] / 空 Map | 受注中任務と進捗（キーは API 任務番号） |
| `portDataVersion` | 0 | 子の再取得トリガー。`port-data` / `fleet-updated` / `drive-data-updated` で +1 |
| `battleLogs` / `battleLogsTotal` | [] / 0 | 戦闘ログ |
| `battleDateFrom` / `battleDateTo` | 当月 1 日 / 末日 | 戦闘ログの期間（`YYYY-MM-DD`、空文字で全期間） |
| `activeTab` | 前回のタブ（無ければ `"homeport"`） | 管理ウィンドウのタブ（`useManagementTab`） |
| `uiZoom` | `ui-zoom` または 135 | CSS `zoom` |
| `driveStatus` / `driveLoading` | 未認証 / false | Drive 同期 |
| `showApiLog` | `show-api-log === "true"` | 母港の API ログ表示 |
| `rawApiEnabled` | false → `get_raw_api_enabled` | 全ログ保存。正はバックエンド |
| `weaponIconSheet` | null | 装備アイコン画像（data URI） |

副作用:

- `sortie-complete` / `sortie-update`: `id` で upsert。新規は先頭に入れて 200 件に切る。期間フィルタは見ない。

## 9. イベント購読と初期取得

イベント名は `src/constants.ts` の `EVENTS`（`src-tauri/src/events.rs` と同期。Rust 側のテスト `frontend_event_registry_stays_in_sync` が照合する）。

| イベント | 購読する場所 | 処理 |
|---|---|---|
| `proxy-ready` | App | `proxyPort` |
| `port-data` | App | `portData`、`portDataVersion` +1、初回のみアイコン画像取得 |
| `fleet-updated` | App | `portData.fleets` を差し替え、`portDataVersion` +1 |
| `sortie-update` / `sortie-complete` | App、EventTab | 戦闘ログの upsert |
| `quest-list-updated` | App | `activeQuests`、続けて `get_quest_progress` |
| `quest-progress-updated` | App | `questProgress` |
| `quest-started` / `quest-stopped` | SortieQuestChecker | 自動選択 / 選択解除 |
| `senka-updated` | App | `senkaData`、通過通知 |
| `drive-sync-status` | App | `driveStatus` |
| `drive-data-updated` | App | `get_quest_progress`、戦闘ログ再取得、`portDataVersion` +1 |
| `kancolle-api` | App、DebugTab | API ログ |
| `improvement-updated` | ImprovementTab | 一覧再取得 |
| `fleet-view-changed` | KantaiView、DebugTab | 艦隊タブ追従 |
| `air-base-updated` | KantaiView | 基地航空隊 |
| `event-map-updated` | EventTab | ゲージ状態 |
| `screen-changed` / `quest-filters-changed` / `click-event` / `click-screenshot` | DebugTab | デバッグ表示 |

起動時に `App` が呼ぶコマンド: `get_proxy_port`、`get_expeditions`、`get_sortie_quests`、`get_map_recommendations`、`get_quest_progress`、`get_drive_status`、`get_raw_api_enabled`、`get_battle_logs`。

`src/` から呼ばれないが登録されているコマンド（`lib.rs` の `generate_handler!`）: `get_active_quest_ids`、`get_action_log`、`log_frontend_event`、`toggle_view`、`get_control_bar_state`、`open_game_window` / `close_game_window`、`is_ca_installed` / `install_ca_cert`、`save_game_cookies`、`get_game_mute`、`dismiss_overlay`、`minimap_window.rs` の 5 個（ゲーム側のページが呼ぶ）。

## 10. ローカル保存（`localStorage`）

キーは原則 `src/constants.ts` の `STORAGE_KEYS`。`tauri.conf.json` は 6 ウィンドウに個別のデータ領域を指定しておらず、同一オリジンの同じ `localStorage` を読む構成。他ウィンドウの変更を `storage` イベントで受け取るのは `ui-zoom` だけ（4 つの窓へすぐ反映されることを実アプリで確認した）。

| キー | 値 | 書く場所 | 備考 |
|---|---|---|---|
| `ui-zoom` | 数値文字列 | `useUiZoom` | |
| `show-debug-tab` | `"true"` / `"false"` | SettingsTab | |
| `show-api-log` | `"true"` / `"false"` | SettingsTab | |
| `raw-api-enabled` | `"true"` / `"false"` | App、SettingsTab | 書くだけで読まない（正は `get_raw_api_enabled`） |
| `ship-stype-filters` | 数値配列 JSON | ShipListTab | |
| `equip-type-filters` | 数値配列 JSON | EquipListTab | |
| `improvement-type-filters` | 数値配列 JSON | ImprovementTab | |
| `map-rec-area` | 海域文字列 | MapRecommendationChecker | 管理・艦隊ウィンドウ共通 |
| `expedition-fleet-<index>` | 遠征 ID | ExpeditionChecker | `<index>` は艦隊配列の位置（1〜3） |
| `sortie-quest-fleet-<index>` | 任務キー | SortieQuestChecker | 実際に使うのは 0 |
| `pinned_quests` | 任務 ID 配列 JSON | QuestTab | `STORAGE_KEYS` 外の直書き |
| `kc-kantai-fleet-id` | `1`〜`4` / `airbase` | KantaiView | 直書き |
| `kc-kantai-ui-zoom` | 数値文字列 | KantaiView | 直書き |
| `event-e3-progress-2026-summer` | — | — | `STORAGE_KEYS.EVENT_E3_PROGRESS` に定義のみ。使用箇所なし |

保存されない表示状態: 戦闘ログの期間とマップ絞り込み、任務ウィンドウの表示モードと「単発任務をすべて表示」、艦娘一覧の並び順と札フィルタ、基地航空隊の海域選択、イベントの海域選択、Debug の一時停止。

## 11. 型定義

`src/types/` にドメイン別で置き、`src/types/index.ts` がまとめて再エクスポートする。バックエンドの serde 出力に合わせた snake_case。

| ファイル | 主な型 |
|---|---|
| `common.ts` | `ConditionResult`、`TabId`、`DriveStatus` |
| `port.ts` | `PortData`、`FleetData`、`ShipData`、`SpecialEquip`、`FleetExpedition`、`NdockData`、`ApiLogEntry` |
| `senka.ts` | `SenkaSummary` |
| `quest.ts` | `SortieQuestDef`、`SortieQuestCondition`（判別共用体）、`ActiveQuestDetail`、`SortieQuestCheckResult`、`QuestProgressSummary`、`DropdownQuest` |
| `expedition.ts` | `ExpeditionDef`、`ExpeditionCheckResult`、`MapRecommendationDef`、`MapRecommendationCheckResult` ほか |
| `battle.ts` | `SortieRecord`、`BattleNode`、`BattleDetail`、`HpState`、`AirBattleResult`、`BaseAirDefenseResult`、`BattleLogsResponse` |
| `ship.ts` / `equipment.ts` / `improvement.ts` | 一覧系レスポンス |
| `airbase.ts` | `AirBase`、`AirBasePlane`、`AirBaseDistance`、`AirBaseAttackWave` |
| `event.ts` | `EventMapStatus` |

`index.ts` から再エクスポートされていない型: `BaseAirDefenseResult`（`battle.ts`）、`ImprovementHelperShip`（`improvement.ts`）。コンポーネント内だけで使う型（`OverlaySettings`、`ScreenshotSettings`、`ClickEntry`、`EVENT_MAPS` 関連、`MapLayout` など）は各ファイルに置いてある。

## 12. CSS

- プレーン CSS。CSS Modules や CSS 変数による共通テーマは無く、色は各ファイルに直書き。地の色は `#1a1a2e` / `#16213e` / `#0f3460`、本文は `#e0e0e0`、補助の文字は `#9097a8`、控えめな文字は `#7c8190`。暗い地で読めない `#444`〜`#777` は文字に使わない。
- `src/App.css`: リセット、`.app`、タブバー、スクロールバーなど全体。
- コンポーネントと同名の `.css` を同じディレクトリに置いて `import` する。
- 共有: `components/common/ListTable.css`（艦娘・装備一覧）、`components/ships/ShipListTab.css`（`EquipListTab` も読み込む。`.improvement-window` / `.ships-window` の枠もここ）、`ExpeditionChecker.css`（条件行 `.exp-cond` / `.cond-ok` を任務・海域推奨チェッカーも使う）、`SortieQuestChecker.css`（`QuestProgressDisplay` の分も含む）。
- `ClearButton` / `HpBar` / `BattleHpBar` / `MapRouteView` / `BattleNodeDetail` は専用 CSS を持たず、`SettingsTab.css` / `FleetPanel.css` / `BattleDetailView.css` 側のクラスに依存する。
- CSS は全ウィンドウで同じバンドルに入るため、クラス名はグローバル。`.quest-progress` は `SortieQuestChecker.css` と `QuestTab.css` の両方に定義がある。
- UI 倍率は CSS `zoom`（`style={{ zoom: uiZoom / 100 }}`）。

## 13. 診断ログ

`src/diagnostics.ts` が `main.tsx` で最初に読み込まれ、`console.log/info/warn/error/debug`、`window.onerror`、`unhandledrejection` を横取りして `log_frontend_events { entries }` へ送る（100ms ごと・最大 64 件のバッチ、`error` は即時）。送信前に `src/sensitive-keys.json` のキーに続く値を `<redacted>` に置換する。同じ JSON を Rust 側 `sensitive.rs` も読む。

## 14. テスト

`vitest`（`vitest.config.ts`、対象は `src/**/*.test.ts`）。React コンポーネントの描画テストは無く、純粋関数だけを検証する。ファイル一覧は [../CODEMAPS/frontend.md](../CODEMAPS/frontend.md)。
