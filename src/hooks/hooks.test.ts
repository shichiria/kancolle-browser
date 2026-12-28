import { describe, expect, it } from "vitest";
import { resolveTab } from "./useManagementTab";
import { DEFAULT_UI_ZOOM, parseUiZoom } from "./useUiZoom";

describe("resolveTab", () => {
  it("keeps every tab the control bar can request", () => {
    for (const tab of ["homeport", "battle", "equips", "overlay", "options"]) {
      expect(resolveTab(tab, false)).toBe(tab);
    }
  });

  it("falls back to the home port for anything else", () => {
    for (const value of [null, undefined, "", "quests", 3]) {
      expect(resolveTab(value, true)).toBe("homeport");
    }
  });

  it("opens the debug tab only while it is shown", () => {
    expect(resolveTab("debug", true)).toBe("debug");
    expect(resolveTab("debug", false)).toBe("homeport");
  });
});

describe("parseUiZoom", () => {
  it("accepts the slider range including both ends", () => {
    expect([50, 135, 200].map(String).map(parseUiZoom)).toEqual([50, 135, 200]);
  });

  it("uses the default for missing, broken and out-of-range values", () => {
    for (const value of [null, "", "abc", "0", "49", "201", "-100"]) {
      expect(parseUiZoom(value)).toBe(DEFAULT_UI_ZOOM);
    }
  });
});
