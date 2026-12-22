import type { EngineStatus, Health } from "./api";

export type HealthView = { state: "ok" | "waiting" | "off"; key?: string };

/** Translates the engine's `SourceHealth` (Rust enum serialized by serde) for display. */
export function healthView(h: Health): HealthView {
  if (h === "Ok") return { state: "ok" };
  if ("Waiting" in h) return { state: "waiting", key: h.Waiting };
  return { state: "off", key: h.Off };
}

/** i18n key of what keeps telemetry off while the game runs; `null` when there
 * is nothing to do about it (connected, game closed, not offered by the build). */
export function telemetryProblem(status: EngineStatus | null): string | null {
  if (!status?.game) return null;
  const { key } = healthView(status.telemetry);
  if (!key?.startsWith("telemetry.")) return null;
  return key === "telemetry.waiting_game" || key === "telemetry.unavailable_build" ? null : key;
}

/** `m:ss` under an hour, `h:mm:ss` otherwise. */
export function formatClock(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${m}:${pad(sec)}`;
}

/** Rust serde `SystemTime` -> milliseconds since the epoch. */
export function systemTimeMs(t: { secs_since_epoch: number; nanos_since_epoch: number }): number {
  return t.secs_since_epoch * 1000 + Math.floor(t.nanos_since_epoch / 1e6);
}
