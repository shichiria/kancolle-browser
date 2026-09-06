<!-- Updated: 2026-09-05 -->
# Frontend (React/TypeScript)

## Shared bundle and windows

`main.tsx` mounts `App.tsx` in every React window. `getCurrentWindow().label` selects the view once at startup.

| Label | View |
|---|---|
| `management` | toolbar and Homeport/Battle/Equipment/Overlay/Debug/Settings tabs |
| `kantai` | fleet panels and air-base view |
| `quests` | quest list and progress |
| `improvement` | equipment improvement tracker |
| `ships` | owned ship list |
| `event` | event formations and owned-equipment comparison |

## Component map

```text
components/
├─ homeport/          fleets, expeditions, route and quest checks
├─ battle/            sortie list, route and node detail
├─ kantai/            fleet-only window and air bases
├─ quests/            quest-only window
├─ improvement/       improvement calendar/history
├─ ships/             owned ship table
├─ equips/            owned equipment table
├─ event/             event formation workspace
├─ overlay-settings/  six overlay visibility settings
├─ settings/          Drive, cache, raw API and screenshot settings
├─ debug/             screen/click/API diagnostics
└─ common/            HP bars, date picker and common controls
```

## App state and IPC

`App.tsx` owns port data, senka, battle logs, quests, Drive state and the active management tab. It subscribes to proxy, port, fleet, sortie, quest, senka, Drive and API events. Feature windows add subscriptions for fleet selection, air bases and debug screen/click events.

Backend calls use `invoke`; event subscriptions use `listen`. `drive-data-updated` refreshes quest progress and battle logs and invalidates views that read backend state.

`TabId` currently contains `homeport`, `battle`, `equips`, `overlay`, `options`, and `debug`.

## Utilities and data

- `utils/format.ts`, `color.ts`, `map.ts`: display formatting and map helpers.
- `utils/ownedFormation.ts`: event formation inventory matching and serialization.
- `data/eventFormations.ts`, `eventEquipmentUsage.json`, `kcWebReference.json`, `edges.json`: event and map reference data.
- `diagnostics.ts`: console and unhandled error forwarding with sensitive-value redaction.

## Tests

Vitest currently runs 66 passing tests for formatting, colors, owned-formation logic, event formations and improvement helpers.

## Known review item

The initial `refreshBattleLogs` request is currently issued by both the callback-dependent effect and the mount effect. One mount-time call can be removed; see [code-review.md](../code-review.md).
