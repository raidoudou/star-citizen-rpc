import type { Health } from "./api";

export type HealthView = { state: "ok" | "waiting" | "off"; key?: string };

/** Traduit le `SourceHealth` du moteur (enum Rust sérialisé par serde) pour l'affichage. */
export function healthView(h: Health): HealthView {
  if (h === "Ok") return { state: "ok" };
  if ("Waiting" in h) return { state: "waiting", key: h.Waiting };
  return { state: "off", key: h.Off };
}

/** `m:ss` sous une heure, `h:mm:ss` sinon. */
export function formatClock(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const h = Math.floor(s / 3600);
  const m = Math.floor((s % 3600) / 60);
  const sec = s % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(sec)}` : `${m}:${pad(sec)}`;
}

/** `SystemTime` serde de Rust -> millisecondes depuis l'epoch. */
export function systemTimeMs(t: { secs_since_epoch: number; nanos_since_epoch: number }): number {
  return t.secs_since_epoch * 1000 + Math.floor(t.nanos_since_epoch / 1e6);
}
