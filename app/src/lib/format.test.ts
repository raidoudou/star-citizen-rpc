import { describe, expect, it } from "vitest";
import { formatClock, healthView, systemTimeMs } from "./format";

describe("format helpers", () => {
  it("maps SourceHealth variants", () => {
    expect(healthView("Ok")).toEqual({ state: "ok" });
    expect(healthView({ Waiting: "log.waiting_game" })).toEqual({
      state: "waiting",
      key: "log.waiting_game",
    });
    expect(healthView({ Off: "log.missing" })).toEqual({ state: "off", key: "log.missing" });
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
