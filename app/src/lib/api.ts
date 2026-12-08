import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type { Lang } from "./i18n";

export interface Settings {
  lang: Lang;
  show_activity: boolean;
  show_ship: boolean;
  show_role: boolean;
  show_system: boolean;
  show_zone: boolean;
  show_quantum: boolean;
  show_session_time: boolean;
  show_region: boolean;
  show_handle: boolean;
  show_profile_button: boolean;
  show_uec: boolean;
  show_flight: boolean;
  show_life: boolean;
  show_contract: boolean;
  show_prison: boolean;
  show_kills: boolean;
  /** Canaux dont le nom est affiché (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`). */
  show_channel: string[];
  org_url: string | null;
  autostart: boolean;
  game_dir: string | null;
}

export type Health = "Ok" | { Waiting: string } | { Off: string };

export interface SerdeSystemTime {
  secs_since_epoch: number;
  nanos_since_epoch: number;
}

export interface Presence {
  details: string | null;
  state: string | null;
  start: SerdeSystemTime | null;
  end: SerdeSystemTime | null;
  large_image: string;
  large_text: string | null;
  small_image: string | null;
  small_text: string | null;
  buttons: [string, string][];
}

export interface EngineStatus {
  /** Canal (`LIVE`...), `UNKNOWN` si le dossier n'est pas résolu, `null` si le jeu est fermé. */
  game: string | null;
  log: Health;
  telemetry: Health;
  discord: boolean;
  data_version: number;
  presence: Presence | null;
}

export interface TelemetryStatus {
  channel: string;
  cfg_enabled: boolean;
  /** Quelques clés seulement (ancienne version de l'app, édition à la main). */
  cfg_partial: boolean;
  port: number | null;
}

export interface TelemetryOverview {
  /** Dossier racine Star Citizen ; `null` si introuvable. */
  root: string | null;
  channels: TelemetryStatus[];
}

export interface TelemetryReport {
  needs_game_restart: boolean;
}

export interface PlatformInfo {
  os: string;
  demo: boolean;
  version: string;
}

/** Erreur renvoyée par les commandes : une clé i18n et un détail technique optionnel. */
export interface CmdError {
  key: string;
  details: string | null;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (s: Settings) => invoke<void>("save_settings", { s }),
  getStatus: () => invoke<EngineStatus>("get_status"),
  platformInfo: () => invoke<PlatformInfo>("platform_info"),
  telemetryOverview: () => invoke<TelemetryOverview>("telemetry_overview"),
  enableTelemetry: (channel: string) => invoke<TelemetryReport>("enable_telemetry", { channel }),
  disableTelemetry: (channel: string) => invoke<void>("disable_telemetry", { channel }),
  rememberGameRoot: () => invoke<Settings | null>("remember_game_root"),
  pickGameDir: () => invoke<string | null>("pick_game_dir"),
  pendingUpdate: () => invoke<string | null>("pending_update"),
  installUpdate: () => invoke<void>("install_update"),
  onUpdate: (cb: (version: string) => void): Promise<UnlistenFn> =>
    listen<string>("update-available", (e) => cb(e.payload)),
  onStatus: (cb: (s: EngineStatus) => void): Promise<UnlistenFn> =>
    listen<EngineStatus>("status-changed", (e) => cb(e.payload)),
};

export function asCmdError(e: unknown): CmdError {
  if (e && typeof e === "object" && "key" in e) return e as CmdError;
  return { key: "error.unknown", details: String(e) };
}
