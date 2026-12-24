import { describe, expect, it } from "vitest";
import type { EngineStatus, Health } from "./api";
import { formatClock, formatMinutes, healthView, httpsUrl, referralCode, systemTimeMs, telemetryProblem, isPhoto } from "./format";

describe("format helpers", () => {
  it("maps SourceHealth variants", () => {
    expect(healthView("Ok")).toEqual({ state: "ok" });
    expect(healthView({ Waiting: "log.waiting_game" })).toEqual({
      state: "waiting",
      key: "log.waiting_game",
    });
    expect(healthView({ Off: "log.missing" })).toEqual({ state: "off", key: "log.missing" });
  });

  it("reports telemetry problems only while the game runs", () => {
    const status = (game: string | null, telemetry: Health): EngineStatus => ({
      game,
      telemetry,
      log: "Ok",
      discord: true,
      data_version: 1,
      presence: null,
      session: null,
    });
    expect(telemetryProblem(null)).toBeNull();
    expect(telemetryProblem(status("LIVE", "Ok"))).toBeNull();
    expect(telemetryProblem(status(null, { Waiting: "telemetry.no_port" }))).toBeNull();
    expect(telemetryProblem(status("LIVE", { Waiting: "telemetry.no_port" }))).toBe("telemetry.no_port");
    expect(telemetryProblem(status("LIVE", { Off: "telemetry.unavailable_build" }))).toBeNull();
    expect(telemetryProblem(status("LIVE", { Off: "telemetry.not_allowed" }))).toBeNull();
    expect(telemetryProblem(status("LIVE", { Off: "app.paused" }))).toBeNull();
  });

  it("formats clocks", () => {
    expect(formatClock(42)).toBe("0:42");
    expect(formatClock(80 * 60 + 3)).toBe("1:20:03");
    expect(formatClock(-5)).toBe("0:00");
  });

  it("turns a pasted address into an https link", () => {
    const org = "https://robertsspaceindustries.com/orgs/TEST";
    expect(httpsUrl(` ${org} `)).toBe(org);
    expect(httpsUrl("robertsspaceindustries.com/orgs/TEST")).toBe(org);
    expect(httpsUrl("http://robertsspaceindustries.com/orgs/TEST")).toBe(org);
    for (const bad of ["", "TEST", "my org.com", "javascript:alert(1)", "ftp://a.com", "https://"]) {
      expect(httpsUrl(bad), bad).toBeNull();
    }
  });

  it("finds a referral code in a code or a link", () => {
    expect(referralCode(" star-ab12-cd34 ")).toBe("STAR-AB12-CD34");
    expect(referralCode("https://robertsspaceindustries.com/enlist?referral=STAR-AB12-CD34")).toBe(
      "STAR-AB12-CD34",
    );
    expect(referralCode("STAR-AB12-CD345")).toBeNull();
    expect(referralCode("")).toBeNull();
  });

  it("formats minutes", () => {
    expect([0, 47, 65].map(formatMinutes)).toEqual(["< 1 min", "47 min", "1 h 05"]);
  });

  it("converts serde SystemTime to ms", () => {
    expect(systemTimeMs({ secs_since_epoch: 10, nanos_since_epoch: 500_000_000 })).toBe(10_500);
  });
});

describe("isPhoto", () => {
  const url = (path: string) => `https://cdn.jsdelivr.net/gh/x/y@z/assets/game/${path}`;
  it("keeps pictures and leaves logos out", () => {
    for (const p of ["ships/rsi_perseus.jpg", "locations/levski.jpg", "planets/nyx_i.png", "icons/onfoot.png"]) {
      expect(isPhoto(url(p)), p).toBe(true);
    }
    for (const p of ["icons/logo.png", "manufacturers/aegs.png"]) expect(isPhoto(url(p)), p).toBe(false);
    expect(isPhoto("logo")).toBe(false);
  });
});
