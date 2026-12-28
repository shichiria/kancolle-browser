import { describe, expect, it } from "vitest";
import { matchesName } from "./text";

describe("matchesName", () => {
  it("shows everything while nothing is typed", () => {
    expect(matchesName("夕立改二", "")).toBe(true);
    expect(matchesName("夕立改二", "　 ")).toBe(true);
  });

  it("finds a part of the name", () => {
    expect(matchesName("夕立改二", "夕立")).toBe(true);
    expect(matchesName("夕立改二", "時雨")).toBe(false);
  });

  it("ignores width and case", () => {
    expect(matchesName("10cm連装高角砲", "１０ＣＭ")).toBe(true);
    expect(matchesName("Fletcher改 Mod.2", "fletcher")).toBe(true);
  });

  it("needs every word, in any order", () => {
    expect(matchesName("12.7cm連装砲D型改二", "D型 12.7")).toBe(true);
    expect(matchesName("12.7cm連装砲C型改二", "D型 12.7")).toBe(false);
  });
});
