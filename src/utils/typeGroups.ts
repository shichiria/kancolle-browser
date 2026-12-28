export interface TypeGroup {
  name: string;
  /** Every type ID that is shown under this name. */
  ids: number[];
}

/**
 * Collapse types that carry the same name into one filter. The game data gives
 * several IDs the same label (戦艦, その他), which made identical buttons.
 */
export function groupTypes(types: Iterable<readonly [id: number, name: string]>): TypeGroup[] {
  const groups = new Map<string, Set<number>>();
  for (const [id, rawName] of types) {
    const name = rawName || "不明";
    groups.set(name, new Set([...(groups.get(name) ?? []), id]));
  }
  return [...groups]
    .map(([name, ids]) => ({ name, ids: [...ids].sort((a, b) => a - b) }))
    .sort((a, b) => a.ids[0] - b.ids[0]);
}

/** Switch a whole group: off when every member was on, on otherwise. */
export function toggleGroup(selected: ReadonlySet<number>, ids: readonly number[]): Set<number> {
  const allOn = ids.every((id) => selected.has(id));
  return allOn
    ? new Set([...selected].filter((id) => !ids.includes(id)))
    : new Set([...selected, ...ids]);
}

/** A filter looks active when nothing is filtered or one of its types is chosen. */
export function isGroupActive(selected: ReadonlySet<number>, ids: readonly number[]): boolean {
  return selected.size === 0 || ids.some((id) => selected.has(id));
}

/**
 * Widen a saved selection to whole groups. Versions before 0.6.0 stored single
 * IDs, which would hide half of a filter that looks switched on.
 */
export function expandSelection(
  selected: ReadonlySet<number>,
  groups: readonly TypeGroup[],
): Set<number> {
  const members = groups
    .filter(({ ids }) => ids.some((id) => selected.has(id)))
    .flatMap(({ ids }) => ids);
  return new Set([...selected, ...members]);
}
