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
  show_contract_details: boolean;
  show_crime_stat: boolean;
  show_vehicle_stats: boolean;
  show_mood: boolean;
  /** The switches show one by one, instead of a ready-made profile. */
  custom_profile: boolean;
  /** The player's own switches, put back when they return to "custom". */
  custom_switches: Record<string, boolean>;
  /** Channels whose name is shown (`LIVE`, `PTU`, `EPTU`, `TECH-PREVIEW`). */
  show_channel: string[];
  org_url: string | null;
  /** Where the "Join the 'Verse!" button leads. */
  enlist: "official" | "own" | "support" | "hidden";
  /** `STAR-XXXX-XXXX`. */
  referral_code: string | null;
  autostart: boolean;
  game_dir: string | null;
  /** What the app does with an update it finds. */
  update_mode: "ask" | "when_game_closed" | "immediate";
  /** "auto" follows the system. */
  theme: "auto" | "light" | "dark";
  /** Sending telemetry to Discord: `null` until the player answers. */
  telemetry_consent: boolean | null;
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
  large_url: string | null;
  small_url: string | null;
  /** The tracked contract's objective and number of objectives: Discord's "(2 of 5)". */
  party: [number, number] | null;
  buttons: [string, string][];
}

/** Recap of a game session, kept on this computer. */
export interface SessionRecap {
  started: SerdeSystemTime;
  /** `null` while the game runs. */
  ended: SerdeSystemTime | null;
  /** Vehicle and minutes at its controls, longest first. */
  ships: [string, number][];
  places: string[];
  jumps: number;
  kills: number;
  deaths: number;
}

export interface EngineStatus {
  /** Channel (`LIVE`...), `UNKNOWN` if the folder is not resolved, `null` if the game is closed. */
  game: string | null;
  log: Health;
  telemetry: Health;
  discord: boolean;
  data_version: number;
  presence: Presence | null;
  session: SessionRecap | null;
}

export interface TelemetryStatus {
  channel: string;
  cfg_enabled: boolean;
  /** Only some of the keys (older app version, hand edit). */
  cfg_partial: boolean;
  port: number | null;
}

export interface TelemetryOverview {
  /** Star Citizen root folder; `null` if not found. */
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

/** Error returned by commands: an i18n key and optional technical details. */
export interface CmdError {
  key: string;
  details: string | null;
}

export const api = {
  getSettings: () => invoke<Settings>("get_settings"),
  saveSettings: (s: Settings) => invoke<void>("save_settings", { s }),
  getStatus: () => invoke<EngineStatus>("get_status"),
  platformInfo: () => invoke<PlatformInfo>("platform_info"),
  /** A sample flight with these settings; without telemetry, what `Game.log` alone gives. */
  samplePresence: (s: Settings, telemetry: boolean) =>
    invoke<Presence | null>("sample_presence", { s, telemetry }),
  telemetryOverview: () => invoke<TelemetryOverview>("telemetry_overview"),
  enableTelemetry: (channel: string) => invoke<TelemetryReport>("enable_telemetry", { channel }),
  disableTelemetry: (channel: string) => invoke<void>("disable_telemetry", { channel }),
  rememberGameRoot: () => invoke<Settings | null>("remember_game_root"),
  pickGameDir: () => invoke<string | null>("pick_game_dir"),
  checkUpdate: () => invoke<string | null>("check_update"),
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
