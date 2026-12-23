import type { Settings } from "./api";
import data from "./profiles.json";

/** Ready-made choices of what the card shows. None turns the aUEC balance on:
 * publishing it stays a choice of its own. A core test checks that "discreet"
 * gives nothing away. */
export const PROFILES = data satisfies Record<string, Partial<Settings>>;
export type ReadyProfile = keyof typeof PROFILES;
export type ProfileId = ReadyProfile | "custom";
const READY = Object.keys(PROFILES) as ReadyProfile[];
export const PROFILE_IDS: ProfileId[] = [...READY, "custom"];

/** Every switch a profile sets. */
export type SwitchKey = keyof typeof PROFILES.public;
const SWITCHES = Object.keys(PROFILES.public) as SwitchKey[];

/** The switches in the order and groups of the "custom" profile. */
export const SWITCH_GROUPS: [string, SwitchKey[]][] = [
  ["activity", ["show_activity", "show_flight", "show_life", "show_mood", "show_prison"]],
  ["ship", ["show_ship", "show_role", "show_vehicle_stats"]],
  ["place", ["show_system", "show_zone", "show_quantum", "show_region"]],
  ["mission", ["show_contract", "show_contract_details", "show_crime_stat", "show_kills"]],
  ["you", ["show_session_time", "show_handle", "show_profile_button", "show_uec"]],
];

/** The profile in use. Switches that match no ready-made profile are custom,
 * whatever the settings say: a profile's name never hides a difference. */
export function activeProfile(s: Settings): ProfileId {
  if (s.custom_profile) return "custom";
  return READY.find((id) => SWITCHES.every((k) => s[k] === PROFILES[id][k])) ?? "custom";
}

/** What changes when the player picks a profile. Leaving "custom" keeps their
 * switches for next time; the first visit starts from the profile in use. */
export function pickProfile(s: Settings, id: ProfileId): Partial<Settings> {
  const from = activeProfile(s);
  if (id === from) return {};
  if (id === "custom") {
    const known = SWITCHES.filter((k) => typeof s.custom_switches[k] === "boolean");
    return {
      ...Object.fromEntries(known.map((k) => [k, s.custom_switches[k]])),
      custom_profile: true,
    };
  }
  const own = Object.fromEntries(SWITCHES.map((k) => [k, s[k]]));
  return {
    ...PROFILES[id],
    custom_profile: false,
    ...(from === "custom" && { custom_switches: own }),
  };
}

/** One switch moved by hand. */
export function setSwitch(key: SwitchKey, on: boolean): Partial<Settings> {
  return { [key]: on, custom_profile: true };
}
