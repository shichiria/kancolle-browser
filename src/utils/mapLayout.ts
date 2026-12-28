// Sortie map layout returned by the `get_map_layout` command.
// The whole sprite sheet arrives once; each view crops it with nested SVG
// viewBoxes instead of asking the backend for one image per sprite.

export interface SheetRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface MapLayoutSprite {
  spot_no: number;
  frame: SheetRect;
  /** Unrotated top-left on the 1200x720 map. */
  x: number;
  y: number;
  /** Degrees. */
  r: number;
  pivot: "corner" | "center";
  /** Lines appear when the fleet reaches the spot. */
  is_line: boolean;
}

export interface MapLayoutSpot {
  no: number;
  x: number;
  y: number;
  line_start: [number, number] | null;
}

export interface MapLayout {
  /** False while the game has not cached every file of the map. */
  ready: boolean;
  sheet: string;
  sheet_w: number;
  sheet_h: number;
  layers: SheetRect[];
  sprites: MapLayoutSprite[];
  spots: MapLayoutSpot[];
  missing: string[];
}

export const MAP_WIDTH = 1200;
export const MAP_HEIGHT = 720;

/** SVG transform that places a sprite the way the game client does. */
export function spriteTransform(sprite: MapLayoutSprite): string {
  const move = `translate(${sprite.x} ${sprite.y})`;
  if (!sprite.r) return move;
  return sprite.pivot === "center"
    ? `${move} rotate(${sprite.r} ${sprite.frame.w / 2} ${sprite.frame.h / 2})`
    : `${move} rotate(${sprite.r})`;
}

export interface LoadMapLayoutOptions {
  /** How many times to ask before giving up. */
  attempts: number;
  /** Pause between attempts. */
  wait: () => Promise<void>;
  isCancelled: () => boolean;
  /** Called with each answer that is not ready yet. */
  onPending?: (layout: MapLayout) => void;
}

/**
 * Ask for a layout until it is ready. The game caches the map files only
 * after the sortie starts, so the first answer during a sortie is not ready.
 * Returns the last answer, or null when cancelled or the request failed.
 */
export async function loadMapLayout(
  fetchLayout: () => Promise<MapLayout>,
  options: LoadMapLayoutOptions,
): Promise<MapLayout | null> {
  let last: MapLayout | null = null;
  for (let attempt = 0; attempt < options.attempts; attempt++) {
    if (attempt > 0) await options.wait();
    if (options.isCancelled()) return null;
    try {
      last = await fetchLayout();
    } catch {
      return null;
    }
    if (options.isCancelled()) return null;
    if (last.ready) return last;
    options.onPending?.(last);
  }
  return last;
}
