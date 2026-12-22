import { describe, expect, it } from "vitest";
import type { EngineStatus, Health } from "./api";
import { formatClock, healthView, systemTimeMs, telemetryProblem } from "./format";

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
    });
    expect(telemetryProblem(null)).toBeNull();
    expect(telemetryProblem(status("LIVE", "Ok"))).toBeNull();
    expect(telemetryProblem(status(null, { Waiting: "telemetry.no_port" }))).toBeNull();
    expect(telemetryProblem(status("LIVE", { Waiting: "telemetry.no_port" }))).toBe("telemetry.no_port");
    expect(telemetryProblem(status("LIVE", { Off: "telemetry.unavailable_build" }))).toBeNull();
    expect(telemetryProblem(status("LIVE", { Off: "app.paused" }))).toBeNull();
  });

  it("formats clocks", () => {
    expect(formatClock(42)).toBe("0:42");
    expect(formatClock(80 * 60 + 3)).toBe("1:20:03");
    expect(formatClock(-5)).toBe("0:00");
  });

  it("converts serde SystemTime to ms", () => {
    expect(systemTimeMs({ secs_since_epoch: 10, nanos_since_epoch: 500_000_000 })).toBe(10_500);
  });
});
