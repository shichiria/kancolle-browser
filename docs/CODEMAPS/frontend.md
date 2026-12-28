# フロントエンド地図（`src/`・`public/`）

最終照合: 2026-12-28 / v0.6.0

設計は [../SPEC/frontend.md](../SPEC/frontend.md)。React の 1 つのバンドルを 6 つの窓が共有し、`App.tsx` が窓のラベルで表示を選ぶ。

## 土台

| ファイル | 責務 |
|---|---|
| `main.tsx` | 入口。`diagnostics.ts` を最初に読む |
| `App.tsx` / `App.css` | 窓ごとの出し分け、管理ウィンドウのタブ、Rust のイベントの受信 |
| `constants.ts` | `localStorage` のキーとイベント名 |
| `diagnostics.ts` | console と未処理例外を診断ログへ送る |
| `sensitive-keys.json` | 伏せるキーの一覧（Rust と共有） |

## `hooks/`

| ファイル | 責務 |
|---|---|
| `useManagementTab.ts` | 管理ウィンドウのタブを前回の位置に戻し、バーと合わせる |
| `useUiZoom.ts` | UI 倍率。全窓へすぐ反映する |

## `components/`

| ディレクトリ | 主なファイル | 画面 |
|---|---|---|
| `homeport/` | `HomeportTab` `FleetPanel` `ExpeditionChecker` `MapRecommendationChecker` `SortieQuestChecker` `QuestProgressDisplay` | 母港タブ |
| `battle/` | `BattleTab` `BattleDetailView` `BattleNodeDetail` `MapRouteView` `constants.ts` | 戦闘タブ |
| `equips/` | `EquipListTab` | 装備タブ |
| `overlay-settings/` | `OverlaySettingsTab` | 重ね表示タブ |
| `settings/` | `SettingsTab` | 設定タブ |
| `debug/` | `DebugTab` | Debug タブ（設定で出す） |
| `kantai/` | `KantaiView` `AirBaseTab` | 艦隊の窓 |
| `quests/` | `QuestTab` | 任務の窓 |
| `ships/` | `ShipListTab` | 艦娘の窓 |
| `improvement/` | `ImprovementTab` | 改修の窓 |
| `event/` | `EventTab` | イベントの窓 |
| `common/` | `HpBar` `BattleHpBar` `ClearButton` `DateRangePicker` `NameSearch` `ListTable.css` | 共用の部品 |

## `utils/`・`types/`・`data/`

| ファイル | 責務 |
|---|---|
| `utils/format.ts` `utils/color.ts` | 時間・数値・HP・cond の表示 |
| `utils/map.ts` `utils/mapLayout.ts` | マス名、マップの配置の取得 |
| `utils/ownedFormation.ts` | 所持装備を編成へ当てはめる |
| `utils/gameClientOrdering.ts` | ゲームと同じ並び順 |
| `utils/typeGroups.ts` | 絞り込みボタンを名前でまとめる |
| `utils/text.ts` | 名前検索の照合 |
| `types/*.ts` | Rust が返す JSON の型。`index.ts` がまとめて出す |
| `data/` | イベント編成・使用装備・kc-web 参照・`edges.json`（[data.md](./data.md)） |

## `public/`（React を使わない重ね表示）

| ファイル | 表示 |
|---|---|
| `minimap.html` | ミニマップ |
| `battle-info.html` | 交戦形態・制空、大破の予告 |
| `formation-hint.html` | 陣形の枠 |
| `overlay.html` | 大破進撃警告 |
| `nozaki-timer.html` | 修理・給糧タイマー、cond、装備ボーナス ★ |

## テスト（`npx vitest run`）

- `components/event/EventTab.test.ts`
- `components/improvement/ImprovementTab.test.ts`
- `hooks/hooks.test.ts`
- `utils/color.test.ts`
- `utils/format.test.ts`
- `utils/gameClientOrdering.test.ts`
- `utils/mapLayout.test.ts`
- `utils/ownedFormation.test.ts`
- `utils/text.test.ts`
- `utils/typeGroups.test.ts`
