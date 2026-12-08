<script lang="ts">
  import { api, asCmdError, type CmdError, type TelemetryOverview, type TelemetryStatus } from "./api";
  import ErrorBox from "./ErrorBox.svelte";
  import { app, t, update } from "./store.svelte";

  let overview = $state<TelemetryOverview | null>(null);
  let busy = $state<string | null>(null);
  let error = $state<CmdError | null>(null);
  let message = $state<string | null>(null);

  const isWindows = $derived(app.info?.os === "windows");

  // Hors Windows, seules les variables du script de lancement comptent : on ignore `env_enabled`.
  function level(tele: TelemetryStatus): "on" | "partial" | "off" {
    const env = isWindows ? tele.env_enabled : true;
    if (tele.cfg_enabled && env) return "on";
    if (tele.cfg_enabled || (isWindows && tele.env_enabled)) return "partial";
    return "off";
  }

  const label = (channel: string) => (channel === "TECH-PREVIEW" ? "Tech Preview" : channel);

  async function refresh() {
    try {
      overview = await api.telemetryOverview();
    } catch (e) {
      overview = null;
      error = asCmdError(e);
    }
  }

  // Recharge à l'ouverture, quand le jeu apparaît ou disparaît, et quand le dossier change.
  $effect(() => {
    void app.status?.game;
    void app.settings?.game_dir;
    refresh();
  });

  async function run(channel: string, action: () => Promise<void>) {
    busy = channel;
    error = null;
    message = null;
    try {
      await action();
    } catch (e) {
      error = asCmdError(e);
    } finally {
      busy = null;
      await refresh();
    }
  }

  const enable = (channel: string) =>
    run(channel, async () => {
      const report = await api.enableTelemetry(channel);
      message = report.needs_launcher_restart ? t("tele.restart") : t("tele.enabled_done");
    });

  const disable = (channel: string) =>
    run(channel, async () => {
      await api.disableTelemetry(channel);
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

<section>
  <h2>{t("tele.game_dir")}</h2>
  <div class="dir">
    <code>{overview?.root ?? t("tele.game_dir_none")}</code>
  </div>
  <div class="actions">
    <button onclick={pick}>{t("tele.pick")}</button>
    {#if app.settings?.game_dir}
      <button onclick={() => update({ game_dir: null })}>{t("tele.clear_dir")}</button>
    {/if}
  </div>
  <p class="muted small">{t("tele.pick_hint")}</p>
</section>

<section>
  <h2>{t("tele.channels")}</h2>
  {#if overview && overview.channels.length > 0}
    <ul class="channel-rows">
      {#each overview.channels as tele (tele.channel)}
        {@const lv = level(tele)}
        <li>
          <span class="channel-name">{label(tele.channel)}</span>
          <span class="pill {lv}">{t(`tele.state_${lv}`)}</span>
          {#if tele.port}<span class="muted">:{tele.port}</span>{/if}
          <span class="actions">
            <button class="primary" disabled={busy !== null || lv === "on"} onclick={() => enable(tele.channel)}>
              {t("tele.enable")}
            </button>
            <button disabled={busy !== null || lv === "off"} onclick={() => disable(tele.channel)}>
              {t("tele.disable")}
            </button>
          </span>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">{t("tele.no_channels")}</p>
  {/if}
</section>

{#if message}<p class="ok-msg" role="status">{message}</p>{/if}
{#if error}<ErrorBox {error} />{/if}

{#if !isWindows && app.info}
  <section>
    <h2>{t("tele.linux_title")}</h2>
    <p>{t("tele.linux_hint")}</p>
    <pre class="code">export GRPC_CLIENT_SERVER_ENABLED=true
export GRPC_CLIENT_SERVER_PORT=50051</pre>
  </section>
{/if}
