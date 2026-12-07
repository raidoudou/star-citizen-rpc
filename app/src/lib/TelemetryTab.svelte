<script lang="ts">
  import { api, asCmdError, type CmdError, type TelemetryStatus } from "./api";
  import ErrorBox from "./ErrorBox.svelte";
  import { app, t, update } from "./store.svelte";

  let tele = $state<TelemetryStatus | null>(null);
  let busy = $state(false);
  let error = $state<CmdError | null>(null);
  let message = $state<string | null>(null);

  const isWindows = $derived(app.info?.os === "windows");
  // Hors Windows, seules les variables du script de lancement comptent : on ignore `env_enabled`.
  const level = $derived.by(() => {
    if (!tele) return "unknown";
    const env = isWindows ? tele.env_enabled : true;
    if (tele.cfg_enabled && env) return "on";
    if (tele.cfg_enabled || (isWindows && tele.env_enabled)) return "partial";
    return "off";
  });

  async function refresh() {
    try {
      tele = await api.telemetryStatus();
    } catch (e) {
      tele = null;
      error = asCmdError(e);
    }
  }

  // Recharge à l'ouverture, quand le jeu apparaît ou disparaît, et quand le dossier change.
  $effect(() => {
    void app.status?.game;
    void app.settings?.game_dir;
    refresh();
  });

  async function run(action: () => Promise<void>) {
    busy = true;
    error = null;
    message = null;
    try {
      await action();
    } catch (e) {
      error = asCmdError(e);
    } finally {
      busy = false;
      await refresh();
    }
  }

  const enable = () =>
    run(async () => {
      await api.enableTelemetry();
      message = t("tele.restart");
    });

  const disable = () =>
    run(async () => {
      await api.disableTelemetry();
      message = t("tele.disabled_done");
    });

  async function pick() {
    error = null;
    try {
      const dir = await api.pickGameDir();
      if (dir) await update({ game_dir: dir });
    } catch (e) {
      error = asCmdError(e);
    }
  }
</script>

<section>
  <h2>{t("tele.title")}</h2>
  <p>{t("tele.explain")}</p>
  <ul class="bullets">
    <li>{t("tele.change_cfg")}</li>
    <li>{t("tele.change_env")}</li>
  </ul>
  <p class="muted">{t("tele.reversible")}</p>
  <p class="notice">{t("app.unofficial")}</p>
</section>

<section class="status-line">
  <span class="label">{t("tele.state")}</span>
  <span class="pill {level}">{t(`tele.state_${level}`)}</span>
  {#if tele?.port}<span class="muted">:{tele.port}</span>{/if}
</section>

<div class="actions">
  <button class="primary" disabled={busy || level === "on"} onclick={enable}>{t("tele.enable")}</button>
  <button disabled={busy || level === "off" || level === "unknown"} onclick={disable}>
    {t("tele.disable")}
  </button>
</div>

{#if message}<p class="ok-msg" role="status">{message}</p>{/if}
{#if error}<ErrorBox {error} />{/if}

<section>
  <h2>{t("tele.game_dir")}</h2>
  <div class="dir">
    <code>{app.settings?.game_dir ?? t("tele.game_dir_auto")}</code>
  </div>
  <div class="actions">
    <button onclick={pick}>{t("tele.pick")}</button>
    {#if app.settings?.game_dir}
      <button onclick={() => update({ game_dir: null })}>{t("tele.clear_dir")}</button>
    {/if}
  </div>
  <p class="muted small">{t("tele.pick_hint")}</p>
</section>

{#if !isWindows && app.info}
  <section>
    <h2>{t("tele.linux_title")}</h2>
    <p>{t("tele.linux_hint")}</p>
    <pre class="code">export GRPC_CLIENT_SERVER_ENABLED=true
export GRPC_CLIENT_SERVER_PORT=50051</pre>
  </section>
{/if}
