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
  // Not problems: no game yet, nothing to connect to, or the player's own choice.
  const expected = ["telemetry.waiting_game", "telemetry.unavailable_build", "telemetry.not_allowed"];
  return expected.includes(key) ? null : key;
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

/** The referral code in a pasted code or enlist link; `null` if there is none. */
export function referralCode(text: string): string | null {
  return text.toUpperCase().match(/\bSTAR-[A-Z0-9]{4}-[A-Z0-9]{4}\b/)?.[0] ?? null;
}

/** A pasted web address as an https:// link, its scheme optional; `null` if it is not one. */
export function httpsUrl(text: string): string | null {
  const bare = text.trim().replace(/^https?:\/\//i, "");
  if (!/^[^\s/:@]+\.[^\s/:@]+([/?#]\S*)?$/.test(bare)) return null;
  const url = `https://${bare}`;
  return URL.canParse(url) ? url : null;
}

/** `47 min`, `1 h 05`; under a minute, `< 1 min`. */
export function formatMinutes(minutes: number): string {
  if (minutes < 1) return "< 1 min";
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")}`;
}

/** Whether a presence image fills a wide frame: a picture, not a logo or a Discord asset name. */
export function isPhoto(image: string): boolean {
  return /^https:\/\/.*\/(ships|locations|planets)\/|^https:\/\/.*\/onfoot\./.test(image);
}

/** Rust serde `SystemTime` -> milliseconds since the epoch. */
export function systemTimeMs(t: { secs_since_epoch: number; nanos_since_epoch: number }): number {
  return t.secs_since_epoch * 1000 + Math.floor(t.nanos_since_epoch / 1e6);
}
