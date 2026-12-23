import { describe, expect, it } from "vitest";
import type { Settings } from "./api";
import { EN, FR } from "./i18n";
import { activeProfile, PROFILE_IDS, PROFILES } from "./profiles";

const base = PROFILES.public as unknown as Settings;

describe("profiles", () => {
  it("recognises each profile, and a customised one", () => {
    for (const id of PROFILE_IDS) {
      expect(activeProfile({ ...base, ...PROFILES[id] })).toBe(id);
    }
    expect(activeProfile({ ...base, show_ship: false })).toBeNull();
  });

  it("never turns the aUEC balance on", () => {
    for (const id of PROFILE_IDS) {
      expect((PROFILES[id] as Partial<Settings>).show_uec).not.toBe(true);
    }
  });

  it("names every profile and every setting in both languages", () => {
    for (const dict of [FR, EN]) {
      for (const id of PROFILE_IDS) {
        expect(dict[`profile.${id}`]).toBeTruthy();
        expect(dict[`profile.${id}_hint`]).toBeTruthy();
      }
      for (const key of Object.keys(PROFILES.public)) {
        expect(dict[`settings.${key}`], key).toBeTruthy();
      }
    }
  });
});
