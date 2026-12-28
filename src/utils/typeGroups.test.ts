import { describe, expect, it } from "vitest";
import { expandSelection, groupTypes, isGroupActive, toggleGroup } from "./typeGroups";

describe("groupTypes", () => {
  it("shows one filter per name, ordered by the first ID", () => {
    const groups = groupTypes([[9, "戦艦"], [2, "駆逐艦"], [8, "戦艦"], [9, "戦艦"]]);
    expect(groups).toEqual([
      { name: "駆逐艦", ids: [2] },
      { name: "戦艦", ids: [8, 9] },
    ]);
  });

  it("names a type that has no label", () => {
    expect(groupTypes([[0, ""]])).toEqual([{ name: "不明", ids: [0] }]);
    expect(groupTypes([])).toEqual([]);
  });
});

describe("toggleGroup", () => {
  it("switches all members together", () => {
    expect([...toggleGroup(new Set([2]), [8, 9])]).toEqual([2, 8, 9]);
    expect([...toggleGroup(new Set([2, 8, 9]), [8, 9])]).toEqual([2]);
  });

  it("completes a group that an older version saved in part", () => {
    expect([...toggleGroup(new Set([8]), [8, 9])]).toEqual([8, 9]);
  });

  it("does not change the previous selection", () => {
    const before = new Set([2]);
    toggleGroup(before, [2]);
    expect([...before]).toEqual([2]);
  });
});

describe("isGroupActive", () => {
  it("is active without any filter or with one member chosen", () => {
    expect(isGroupActive(new Set(), [8, 9])).toBe(true);
    expect(isGroupActive(new Set([9]), [8, 9])).toBe(true);
    expect(isGroupActive(new Set([2]), [8, 9])).toBe(false);
  });
});

describe("expandSelection", () => {
  const groups = [
    { name: "駆逐艦", ids: [2] },
    { name: "戦艦", ids: [8, 9] },
  ];

  it("shows the whole group of a type saved alone", () => {
    expect([...expandSelection(new Set([8]), groups)]).toEqual([8, 9]);
  });

  it("keeps no filter as no filter and an unknown type as it is", () => {
    expect(expandSelection(new Set(), groups).size).toBe(0);
    expect([...expandSelection(new Set([99]), groups)]).toEqual([99]);
  });
});
