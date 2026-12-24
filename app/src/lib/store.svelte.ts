import { api, asCmdError, type CmdError, type EngineStatus, type PlatformInfo, type Settings } from "./api";
import { translate, type Lang } from "./i18n";

export const app = $state({
  settings: null as Settings | null,
  status: null as EngineStatus | null,
  info: null as PlatformInfo | null,
  error: null as CmdError | null,
  /** The introduction fills the window. */
  onboarding: false,
  /** Version of an offered update; `null` if none or "Later". */
  update: null as string | null,
  updating: false,
  /** Check asked from the settings: running, then its outcome. */
  updateCheck: "idle" as "idle" | "checking" | "up_to_date" | "found",
});

export function lang(): Lang {
  return app.settings?.lang ?? "fr";
}

/** Reactive translation: reads the current settings language. */
export function t(key: string): string {
  return translate(lang(), key);
}

export async function init(): Promise<void> {
  await api.onStatus((s) => {
    const appeared = s.game !== null && app.status?.game == null;
    app.status = s;
    if (appeared) void rememberGameRoot();
  });
  await api.onUpdate((v) => (app.update = v));
  app.update = await api.pendingUpdate();
  [app.settings, app.status, app.info] = await Promise.all([
    api.getSettings(),
    api.getStatus(),
    api.platformInfo(),
  ]);
  // Asked once: the introduction is where the player answers about telemetry.
  app.onboarding = app.settings.telemetry_consent === null;
  if (app.status?.game) void rememberGameRoot();
}

/** Remembers the running game's folder when none is set (only once). */
async function rememberGameRoot(): Promise<void> {
  if (!app.settings || app.settings.game_dir) return;
  try {
    const s = await api.rememberGameRoot();
    if (s) app.settings = s;
  } catch {
    // No effect: the folder can still be chosen by hand.
  }
}

/** Applies a change and saves it right away (auto-save). */
export async function update(patch: Partial<Settings>): Promise<void> {
  if (!app.settings) return;
  app.settings = { ...app.settings, ...patch };
  app.error = null;
  try {
    await api.saveSettings($state.snapshot(app.settings));
  } catch (e) {
    app.error = asCmdError(e);
    app.settings = await api.getSettings();
  }
}

/** Looks for an update now; one found shows the install banner. */
export async function checkUpdate(): Promise<void> {
  app.updateCheck = "checking";
  app.error = null;
  try {
    const version = await api.checkUpdate();
    if (version) app.update = version;
    app.updateCheck = version ? "found" : "up_to_date";
  } catch (e) {
    app.error = asCmdError(e);
    app.updateCheck = "idle";
  }
}

/** Downloads and installs the update; the app restarts on success. */
export async function installUpdate(): Promise<void> {
  app.updating = true;
  try {
    await api.installUpdate();
  } catch (e) {
    app.error = asCmdError(e);
    app.updating = false;
  }
}
