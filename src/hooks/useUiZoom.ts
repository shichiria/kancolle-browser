import { useCallback, useEffect, useState } from "react";
import { STORAGE_KEYS } from "../constants";

export const DEFAULT_UI_ZOOM = 135;
export const MIN_UI_ZOOM = 50;
export const MAX_UI_ZOOM = 200;

export function parseUiZoom(value: string | null): number {
  const zoom = value ? Number(value) : NaN;
  return zoom >= MIN_UI_ZOOM && zoom <= MAX_UI_ZOOM ? zoom : DEFAULT_UI_ZOOM;
}

/** UI scale shared by every window; a change in one shows in the others at once. */
export function useUiZoom(): [number, (zoom: number) => void] {
  const [zoom, setZoom] = useState(() => parseUiZoom(localStorage.getItem(STORAGE_KEYS.UI_ZOOM)));

  useEffect(() => {
    // Fired only in the windows that did not make the change.
    const onStorage = (event: StorageEvent): void => {
      if (event.key === STORAGE_KEYS.UI_ZOOM) setZoom(parseUiZoom(event.newValue));
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, []);

  const change = useCallback((next: number) => {
    localStorage.setItem(STORAGE_KEYS.UI_ZOOM, String(next));
    setZoom(next);
  }, []);
  return [zoom, change];
}
