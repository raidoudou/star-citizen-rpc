// Copy of `HEALTH_KEYS` (crates/core/src/engine.rs). A Rust test (sc-rpc-app)
// checks that this list is identical: one key per line, in double quotes.
export const HEALTH_KEYS = [
  "log.missing",
  "log.waiting_game",
  "telemetry.waiting_game",
  "telemetry.no_port",
  "telemetry.schema_missing",
  "telemetry.disconnected",
  "telemetry.unavailable_build",
  "telemetry.no_passphrase",
  "telemetry.bad_passphrase",
  "telemetry.not_allowed",
] as const;
