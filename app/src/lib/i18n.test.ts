import { describe, expect, it } from "vitest";
import { FR, EN } from "./i18n";
import { HEALTH_KEYS } from "./healthKeys";

describe("i18n dictionaries", () => {
  it("FR and EN have exactly the same keys", () => {
    expect(Object.keys(EN).sort()).toEqual(Object.keys(FR).sort());
  });

  it("every health key and the setup error keys exist in both languages", () => {
    for (const k of [...HEALTH_KEYS, "setup.game_not_found"]) {
      expect(FR[k], `FR ${k}`).toBeTruthy();
      expect(EN[k], `EN ${k}`).toBeTruthy();
    }
  });

  it("has no empty translations", () => {
    for (const dict of [FR, EN]) {
      for (const [k, v] of Object.entries(dict)) {
        expect(v.trim(), k).not.toBe("");
      }
    }
  });
});
