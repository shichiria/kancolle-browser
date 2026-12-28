import { describe, expect, it } from 'vitest';
import { compareGameEquipment, gameEquipmentTypes, sortGameShips, type GameShipOrderFields } from './gameClientOrdering';

describe('game client ordering edge cases', () => {
  const ship = (memID: number, overrides: Partial<GameShipOrderFields> = {}): GameShipOrderFields => ({ memID, level:50, sortNo:10, hpNow:10, hpMax:20, repairTime:0, tired:49, ...overrides });
  it('reverses tie breakers as well as level for modernization donors', () => {
    const input = [ship(1), ship(2), ship(3,{sortNo:5}), ship(4,{level:1})];
    expect(sortGameShips(input,1).map(s=>s.memID)).toEqual([3,1,2,4]);
    expect(sortGameShips(input,1,'modernization-donor').map(s=>s.memID)).toEqual([4,2,1,3]);
    expect(input.map(s=>s.memID)).toEqual([1,2,3,4]);
  });
  it('uses remaining HP ratio, not missing HP or absolute HP', () => {
    const input = [ship(1,{hpNow:20,hpMax:100}),ship(2,{hpNow:9,hpMax:10}),ship(3,{hpNow:10,hpMax:100})];
    expect(sortGameShips(input,4).map(s=>s.memID)).toEqual([3,1,2]);
  });
  it('distinguishes sorting categories from filter categories', () => {
    expect(gameEquipmentTypes(128,[0,0,3,3])).toEqual({equipType:3,equipTypeSp:38,equipTypeForFilter:38});
    expect(gameEquipmentTypes(999,[0,0,10,50])).toEqual({equipType:10,equipTypeSp:10,equipTypeForFilter:85});
  });
  it('ignores improvement in normal order and ranks it within a master ID in improvement order', () => {
    const a = {memID:1,mstID:50,level:0,...gameEquipmentTypes(50,[0,0,2,2])};
    const b = {...a,memID:2,level:10};
    expect(compareGameEquipment(a,b,0)).toBe(-1);
    expect(compareGameEquipment(a,b,1)).toBe(1);
    expect(compareGameEquipment({...a,mstID:49},b,1)).toBe(-1);
  });
});
