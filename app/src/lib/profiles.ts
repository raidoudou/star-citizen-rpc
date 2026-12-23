import type { Settings } from "./api";
import data from "./profiles.json";

/** Ready-made choices of what the card shows. "complete" leaves the aUEC
 * balance alone: publishing it stays a choice of its own. A core test checks
 * that "discreet" gives nothing away. */
export const PROFILES = data satisfies Record<string, Partial<Settings>>;
export type ProfileId = keyof typeof PROFILES;
export const PROFILE_IDS = Object.keys(PROFILES) as ProfileId[];

/** The profile these settings match, `null` if they were customised. */
export function activeProfile(s: Settings): ProfileId | null {
  const matches = (id: ProfileId) =>
    Object.entries(PROFILES[id]).every(([k, v]) => s[k as keyof Settings] === v);
  return PROFILE_IDS.find(matches) ?? null;
}
