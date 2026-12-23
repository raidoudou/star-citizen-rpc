import { describe, expect, it } from "vitest";
import type { Settings } from "./api";
import { EN, FR } from "./i18n";
import { activeProfile, pickProfile, PROFILE_IDS, PROFILES, setSwitch, SWITCH_GROUPS, type ProfileId } from "./profiles";

const base = {
  ...PROFILES.public,
  custom_profile: false,
  custom_switches: {},
} as unknown as Settings;
const pick = (s: Settings, id: ProfileId): Settings => ({ ...s, ...pickProfile(s, id) });

describe("profiles", () => {
  it("recognises the profile in use", () => {
    for (const id of PROFILE_IDS) expect(activeProfile(pick(base, id))).toBe(id);
    // Settings from before "custom" existed, or a switch that a newer version added.
    expect(activeProfile({ ...base, show_ship: false })).toBe("custom");
  });

  it("starts custom from the profile in use", () => {
    const s = pick(pick(base, "discreet"), "custom");
    expect(s).toMatchObject({ ...PROFILES.discreet, custom_profile: true });
  });

  it("puts the player's own switches back", () => {
    let s = pick(base, "custom");
    s = { ...s, ...setSwitch("show_uec", true), ...setSwitch("show_ship", false) };
    s = pick(s, "discreet");
    expect(s).toMatchObject(PROFILES.discreet);
    // From one ready-made profile to another: they are not overwritten.
    s = pick(s, "complete");
    expect(s.show_uec).toBe(false);
    s = pick(s, "custom");
    expect(s).toMatchObject({ show_uec: true, show_ship: false, show_system: true });
  });

  it("keeps switches changed before custom existed", () => {
    const s = pick(pick({ ...base, show_kills: true }, "discreet"), "custom");
    expect(s.show_kills).toBe(true);
  });

  it("changes nothing when the same profile is picked again", () => {
    for (const id of PROFILE_IDS) expect(pickProfile(pick(base, id), id)).toEqual({});
  });

  it("sets the same switches in every profile, never the aUEC balance", () => {
    const keys = Object.keys(PROFILES.public).sort();
    for (const p of Object.values(PROFILES)) {
      expect(Object.keys(p).sort()).toEqual(keys);
      expect(p.show_uec).toBe(false);
    }
  });

  it("lists every switch once", () => {
    const listed = SWITCH_GROUPS.flatMap(([, keys]) => keys);
    expect(listed.sort()).toEqual(Object.keys(PROFILES.public).sort());
  });

  it("names every profile and every setting in both languages", () => {
    for (const dict of [FR, EN]) {
      for (const id of PROFILE_IDS) {
        expect(dict[`profile.${id}`]).toBeTruthy();
        expect(dict[`profile.${id}_hint`]).toBeTruthy();
      }
      for (const [group] of SWITCH_GROUPS) expect(dict[`group.${group}`]).toBeTruthy();
      for (const key of Object.keys(PROFILES.public)) {
        expect(dict[`settings.${key}`], key).toBeTruthy();
      }
    }
  });
});
