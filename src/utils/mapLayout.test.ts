import { describe, expect, it, vi } from "vitest";
import { loadMapLayout, spriteTransform } from "./mapLayout";
import type { MapLayout, MapLayoutSprite } from "./mapLayout";

const layout = (ready: boolean, spots = 0): MapLayout => ({
  ready,
  sheet: ready ? "data:image/png;base64,AA" : "",
  sheet_w: ready ? 2405 : 0,
  sheet_h: ready ? 1280 : 0,
  layers: [],
  sprites: [],
  spots: Array.from({ length: spots }, (_, no) => ({ no, x: 0, y: 0, line_start: null })),
  missing: [],
});

const sprite = (over: Partial<MapLayoutSprite>): MapLayoutSprite => ({
  spot_no: 1,
  frame: { x: 0, y: 0, w: 40, h: 20 },
  x: 466,
  y: 229,
  r: 0,
  pivot: "corner",
  is_line: true,
  ...over,
});

const options = (over: Partial<Parameters<typeof loadMapLayout>[1]> = {}) => ({
  attempts: 5,
  wait: vi.fn(async () => {}),
  isCancelled: () => false,
  ...over,
});

describe("spriteTransform", () => {
  it("only moves an unrotated sprite", () => {
    expect(spriteTransform(sprite({}))).toBe("translate(466 229)");
  });

  it("turns a line about its top-left corner", () => {
    expect(spriteTransform(sprite({ r: 45 }))).toBe("translate(466 229) rotate(45)");
  });

  it("turns a route sprite about its centre", () => {
    expect(spriteTransform(sprite({ r: 90, pivot: "center", is_line: false }))).toBe(
      "translate(466 229) rotate(90 20 10)",
    );
  });
});

describe("loadMapLayout", () => {
  it("returns at once when the map is already cached", async () => {
    const fetchLayout = vi.fn(async () => layout(true));
    const opts = options();
    await expect(loadMapLayout(fetchLayout, opts)).resolves.toMatchObject({ ready: true });
    expect(fetchLayout).toHaveBeenCalledTimes(1);
    expect(opts.wait).not.toHaveBeenCalled();
  });

  it("asks again until the game has cached the map", async () => {
    const answers = [layout(false), layout(false, 3), layout(true)];
    const fetchLayout = vi.fn(async () => answers.shift()!);
    const onPending = vi.fn();
    const opts = options({ onPending });
    const result = await loadMapLayout(fetchLayout, opts);
    expect(result?.ready).toBe(true);
    expect(fetchLayout).toHaveBeenCalledTimes(3);
    expect(opts.wait).toHaveBeenCalledTimes(2);
    expect(onPending.mock.calls.map(([pending]) => pending.spots.length)).toEqual([0, 3]);
  });

  it("gives up after the last attempt and keeps the partial answer", async () => {
    const fetchLayout = vi.fn(async () => layout(false, 2));
    const result = await loadMapLayout(fetchLayout, options({ attempts: 3 }));
    expect(fetchLayout).toHaveBeenCalledTimes(3);
    expect(result).toMatchObject({ ready: false });
    expect(result?.spots).toHaveLength(2);
  });

  it("stops asking once cancelled", async () => {
    let cancelled = false;
    const fetchLayout = vi.fn(async () => layout(false));
    const wait = vi.fn(async () => {
      cancelled = true;
    });
    const result = await loadMapLayout(fetchLayout, options({ wait, isCancelled: () => cancelled }));
    expect(result).toBeNull();
    expect(fetchLayout).toHaveBeenCalledTimes(1);
  });

  it("drops an answer that arrives after cancellation", async () => {
    let cancelled = false;
    const fetchLayout = vi.fn(async () => {
      cancelled = true;
      return layout(true);
    });
    await expect(loadMapLayout(fetchLayout, options({ isCancelled: () => cancelled }))).resolves.toBeNull();
  });

  it("does not retry a request the backend rejects", async () => {
    const fetchLayout = vi.fn(async () => {
      throw new Error("Invalid map: x");
    });
    const opts = options();
    await expect(loadMapLayout(fetchLayout, opts)).resolves.toBeNull();
    expect(fetchLayout).toHaveBeenCalledTimes(1);
    expect(opts.wait).not.toHaveBeenCalled();
  });
});
