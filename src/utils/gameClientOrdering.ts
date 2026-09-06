/** Client 6.2.5.1 UI ordering; see docs/SPEC/client-ui.md for provenance and scope. */
export type GameShipSortMode = 0 | 1 | 2 | 3 | 4 | 5 | 6;
export interface GameShipOrderFields {
  memID: number;
  level: number;
  sortNo: number;
  hpNow: number;
  hpMax: number;
  repairTime: number;
  tired: number;
}
export interface GameEquipmentOrderFields {
  memID: number;
  mstID: number;
  level: number;
  equipType: number;
  equipTypeSp: number;
  equipTypeForFilter: number;
}
const ascending = (a: number, b: number) => a < b ? -1 : a > b ? 1 : 0;

export function compareGameShips(a: GameShipOrderFields, b: GameShipOrderFields, mode: GameShipSortMode): number {
  const tie = () => ascending(a.sortNo, b.sortNo) || ascending(a.memID, b.memID);
  switch (mode) {
    case 0: return ascending(a.level, b.level) || ascending(b.sortNo, a.sortNo) || ascending(b.memID, a.memID);
    case 1: return ascending(b.level, a.level) || tie();
    case 2: return ascending(a.sortNo, b.sortNo) || ascending(b.level, a.level) || ascending(a.memID, b.memID);
    case 3: return ascending(b.memID, a.memID);
    case 4: return ascending(a.hpNow / a.hpMax, b.hpNow / b.hpMax) || tie();
    case 5: return ascending(b.repairTime, a.repairTime) || tie();
    case 6: return ascending(b.tired, a.tired) || tie();
  }
}

export function compareGameEquipment(a: GameEquipmentOrderFields, b: GameEquipmentOrderFields, mode: 0 | 1 | 2 | 3 = 0, specialType = true): number {
  if (mode === 3) {
    const nightScout = ascending(Number(b.equipTypeForFilter === 85), Number(a.equipTypeForFilter === 85));
    return nightScout || ascending(a.equipTypeSp, b.equipTypeSp) || ascending(a.mstID, b.mstID) || ascending(a.memID, b.memID);
  }
  const type = specialType ? 'equipTypeSp' : 'equipType';
  return ascending(a[type], b[type]) || ascending(a.mstID, b.mstID)
    || (mode === 1 ? ascending(b.level, a.level) : mode === 2 ? ascending(a.level, b.level) : 0)
    || ascending(a.memID, b.memID);
}

/** api_type[2] is not always the category used for sorting. */
export function gameEquipmentTypes(masterId: number, apiType: readonly number[]) {
  const equipType = apiType.length >= 4 ? apiType[2] : -1;
  const icon = apiType.length >= 4 ? apiType[3] : -1;
  const special: Record<number, number> = { 128:38, 281:38, 465:38, 142:93, 460:93, 151:94, 561:91 };
  const equipTypeSp = special[masterId] ?? equipType;
  let equipTypeForFilter = equipTypeSp;
  if ([1,2,3,4].includes(equipType) && icon === 16) equipTypeForFilter = 81;
  else if ([6,56].includes(equipType) && icon === 45) equipTypeForFilter = 82;
  else if ([7,57].includes(equipType) && icon === 58) equipTypeForFilter = 83;
  else if ([8,58].includes(equipType) && icon === 46) equipTypeForFilter = 84;
  else if (equipType === 10 && icon === 50) equipTypeForFilter = 85;
  return { equipType, equipTypeSp, equipTypeForFilter };
}

export function gameEquipmentSortMode(filter: number, detail: number): 0 | 1 | 2 | 3 {
  if (filter === 15 && detail === 0) return 1;
  if (filter === 15 && detail === 151) return 2;
  return detail === 31 ? 3 : 0;
}

/** Modernization's donor list reverses the complete level-descending result. */
export function sortGameShips<T extends GameShipOrderFields>(ships: readonly T[], mode: GameShipSortMode, context: 'normal' | 'modernization-donor' = 'normal'): T[] {
  const result = [...ships].sort((a,b) => compareGameShips(a,b,mode));
  return context === 'modernization-donor' && mode === 1 ? result.reverse() : result;
}

export const GAME_SHIP_FILTER_TYPES: Readonly<Record<number, readonly number[]>> = {
  0:[8,9,10,12], 1:[7,11,18], 2:[5,6], 3:[3,4,21], 4:[2], 5:[1], 6:[13,14], 7:[15,16,17,19,20,22],
};

export function filterGameShipsByType<T extends { shipTypeID: number }>(ships: readonly T[], selectedGroups: readonly number[]): T[] {
  const types = new Set(selectedGroups.flatMap(group => GAME_SHIP_FILTER_TYPES[group] || []));
  return ships.filter(ship => types.has(ship.shipTypeID));
}
