import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";
import { EVENTS } from "../../constants";
import "./OverlaySettingsTab.css";

type OverlaySettingKey =
  | "minimap"
  | "formationHint"
  | "taihaAlert"
  | "battleInfo"
  | "fleetCond"
  | "equipmentBonus"
  | "supportTimer";

type OverlaySettings = Record<OverlaySettingKey, boolean>;

interface SettingDefinition {
  key: OverlaySettingKey;
  label: string;
  description: string;
  getCommand: string;
  setCommand: string;
}

const SETTING_DEFINITIONS: SettingDefinition[] = [
  {
    key: "equipmentBonus",
    label: "装備★",
    description: "通常スロットの装備選択に金色★を表示。追加補正の合計が同種の装備可能な所持品の最高値の80%以上なら大★、その他のプラス補正は小★です。基礎性能・戦闘の最適解ではありません。akashi-listの対応表を優先し、未対応表は従来のkc-web参照値を使用します。Windows・ローカル参照データが必要です（補強増設の選択は未対応）。",
    getCommand: "get_equipment_bonus_enabled",
    setCommand: "set_equipment_bonus_enabled",
  },
  {
    key: "minimap",
    label: "ミニマップ",
    description: "出撃中の海域図・通った道・現在位置を表示します。位置と大きさは、ゲーム上部のバーの「重ね表示」→「ミニマップを動かす」を押すとドラッグで変えられます。",
    getCommand: "get_minimap_enabled",
    setCommand: "set_minimap_enabled",
  },
  {
    key: "formationHint",
    label: "陣形候補",
    description: "過去に選んだ陣形の候補を陣形選択画面に表示します。",
    getCommand: "get_formation_hint_enabled",
    setCommand: "set_formation_hint_enabled",
  },
  {
    key: "battleInfo",
    label: "戦闘情報",
    description: "交戦形態、制空状態、基地航空隊の制空状態を表示します。",
    getCommand: "get_battle_info_enabled",
    setCommand: "set_battle_info_enabled",
  },
  {
    key: "fleetCond",
    label: "Cond",
    description: "編成画面の各艦にCond値を表示します。Windowsでは艦娘選択の10行にも表示します（画像参照データが必要・認識未確定時は非表示）。",
    getCommand: "get_fleet_cond_enabled",
    setCommand: "set_fleet_cond_enabled",
  },
  {
    key: "supportTimer",
    label: "修理タイマー",
    description: "明石・朝日の泊地修理と、野埼の給糧の効果が出るまでの時間を編成画面に表示します。",
    getCommand: "get_support_timer_enabled",
    setCommand: "set_support_timer_enabled",
  },
  {
    key: "taihaAlert",
    label: "大破警告",
    description: "ダメコンなしの大破艦がいると、戦闘が終わった時点で画面上部に艦名を出し、進撃したときに画面全体で警告します。",
    getCommand: "get_taiha_alert_enabled",
    setCommand: "set_taiha_alert_enabled",
  },
];

export function OverlaySettingsTab() {
  const [settings, setSettings] = useState<OverlaySettings | null>(null);
  const [saving, setSaving] = useState<OverlaySettingKey | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    let cancelled = false;
    const load = (): void => {
      Promise.all(
        SETTING_DEFINITIONS.map(async ({ key, getCommand }) => {
          const enabled = await invoke<boolean>(getCommand);
          return [key, enabled] as const;
        }),
      )
        .then((entries) => {
          if (!cancelled) setSettings(Object.fromEntries(entries) as OverlaySettings);
        })
        .catch((reason) => {
          if (!cancelled) setError(`設定を読み込めませんでした: ${String(reason)}`);
        });
    };
    load();
    // The same switches are on the bar above the game.
    const unlisten = listen(EVENTS.OVERLAY_SETTINGS_CHANGED, load);
    return () => {
      cancelled = true;
      unlisten.then((stop) => stop());
    };
  }, []);

  const changeSetting = async (definition: SettingDefinition, enabled: boolean) => {
    if (!settings) return;
    const previous = settings[definition.key];
    setSettings({ ...settings, [definition.key]: enabled });
    setSaving(definition.key);
    setError("");
    try {
      await invoke(definition.setCommand, { enabled });
    } catch (reason) {
      setSettings((current) => current ? { ...current, [definition.key]: previous } : current);
      setError(`${definition.label}を変更できませんでした: ${String(reason)}`);
    } finally {
      setSaving(null);
    }
  };

  return (
    <div className="overlay-settings-tab">
      <div className="overlay-settings-header">
        <h2>重ね表示</h2>
        <p>ゲーム画面に重ねて表示する情報を選択します。変更はすぐに反映されます。ゲーム上部のバーの「重ね表示」からも切り替えられます。</p>
      </div>

      {error && <div className="overlay-settings-error">{error}</div>}

      {settings ? (
        <div className="overlay-settings-list">
          {SETTING_DEFINITIONS.map((definition) => (
            <label className="overlay-setting-row" key={definition.key}>
              <span className="overlay-setting-copy">
                <strong>{definition.label}</strong>
                <span>{definition.description}</span>
              </span>
              <span className="overlay-setting-switch">
                <input
                  type="checkbox"
                  checked={settings[definition.key]}
                  disabled={saving !== null}
                  onChange={(event) => changeSetting(definition, event.target.checked)}
                />
                <span className="overlay-setting-switch-track" aria-hidden="true" />
                <span className="overlay-setting-state">
                  {saving === definition.key
                    ? "保存中"
                    : settings[definition.key] ? "表示" : "非表示"}
                </span>
              </span>
            </label>
          ))}
        </div>
      ) : (
        !error && <div className="overlay-settings-loading">設定を読み込んでいます…</div>
      )}
    </div>
  );
}
