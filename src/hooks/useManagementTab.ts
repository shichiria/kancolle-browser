import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { EVENTS } from "../constants";
import type { TabId } from "../types";

const TABS: readonly TabId[] = ["homeport", "battle", "equips", "overlay", "options", "debug"];
const DEFAULT_TAB: TabId = "homeport";

/** Narrow a stored or received value to a tab that is currently offered. */
export function resolveTab(value: unknown, debugShown: boolean): TabId {
  const tab = TABS.find((candidate) => candidate === value) ?? DEFAULT_TAB;
  return tab === "debug" && !debugShown ? DEFAULT_TAB : tab;
}

/**
 * Tab of the management window. The application remembers it across restarts:
 * `localStorage` is written with a delay and loses the last change at exit.
 */
export function useManagementTab(
  enabled: boolean,
  debugShown: boolean,
): [TabId, (tab: TabId) => void] {
  // null until the application has told which tab was open last.
  const [tab, setTab] = useState<TabId | null>(null);

  useEffect(() => {
    if (!enabled) return;
    invoke<string>("get_management_tab")
      .then((saved) => setTab((current) => current ?? resolveTab(saved, debugShown)))
      .catch((error: unknown) => {
        console.error(error);
        setTab((current) => current ?? DEFAULT_TAB);
      });
  }, [enabled, debugShown]);

  useEffect(() => {
    if (!enabled || tab === null) return;
    invoke("report_management_tab", { tab }).catch(console.error);
  }, [enabled, tab]);

  useEffect(() => {
    if (!enabled) return;
    const unlisten = listen<string>(EVENTS.MANAGEMENT_TAB_REQUESTED, (event) => {
      setTab(resolveTab(event.payload, true));
    });
    return () => {
      unlisten.then((stop) => stop());
    };
  }, [enabled]);

  const select = useCallback((next: TabId) => setTab(next), []);
  return [tab ?? DEFAULT_TAB, select];
}
