// Copie de `HEALTH_KEYS` (crates/core/src/engine.rs). Un test Rust (sc-rpc-app)
// vérifie que cette liste est identique : une clé par ligne, entre guillemets doubles.
export const HEALTH_KEYS = [
  "log.missing",
  "log.waiting_game",
  "telemetry.waiting_game",
  "telemetry.no_port",
  "telemetry.schema_missing",
  "telemetry.disconnected",
] as const;
