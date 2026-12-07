import { api, asCmdError, type CmdError, type EngineStatus, type PlatformInfo, type Settings } from "./api";
import { translate, type Lang } from "./i18n";

export const app = $state({
  settings: null as Settings | null,
  status: null as EngineStatus | null,
  info: null as PlatformInfo | null,
  error: null as CmdError | null,
  /** Version d'une mise à jour proposée ; `null` si aucune ou « Plus tard ». */
  update: null as string | null,
  updating: false,
});

export function lang(): Lang {
  return app.settings?.lang ?? "fr";
}

/** Traduction réactive : relit la langue courante des réglages. */
export function t(key: string): string {
  return translate(lang(), key);
}

export async function init(): Promise<void> {
  await api.onStatus((s) => (app.status = s));
  await api.onUpdate((v) => (app.update = v));
  app.update = await api.pendingUpdate();
  [app.settings, app.status, app.info] = await Promise.all([
    api.getSettings(),
    api.getStatus(),
    api.platformInfo(),
  ]);
}

/** Applique un changement et l'enregistre aussitôt (auto-save). */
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

/** Télécharge et installe la mise à jour ; l'application redémarre en cas de succès. */
export async function installUpdate(): Promise<void> {
  app.updating = true;
  try {
    await api.installUpdate();
  } catch (e) {
    app.error = asCmdError(e);
    app.updating = false;
  }
}
