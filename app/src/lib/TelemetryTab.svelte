<script lang="ts">
  import { api, asCmdError, type CmdError, type TelemetryOverview, type TelemetryStatus } from "./api";
  import ErrorBox from "./ErrorBox.svelte";
  import { app, t, update } from "./store.svelte";

  let overview = $state<TelemetryOverview | null>(null);
  let busy = $state<string | null>(null);
  let error = $state<CmdError | null>(null);
  let message = $state<string | null>(null);

  function level(tele: TelemetryStatus): "on" | "partial" | "off" {
    if (tele.cfg_enabled) return "on";
    return tele.cfg_partial ? "partial" : "off";
  }

  /** The running game answers, whatever keys it was started with. */
  const connected = (tele: TelemetryStatus) =>
    app.status?.game === tele.channel && app.status.telemetry === "Ok";

  const label = (channel: string) => (channel === "TECH-PREVIEW" ? "Tech Preview" : channel);

  async function refresh() {
    try {
      overview = await api.telemetryOverview();
    } catch (e) {
      overview = null;
      error = asCmdError(e);
    }
  }

  // Reload on open, when the game starts or stops, and when the folder changes.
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
      await api.enableTelemetry(channel);
      message = t("tele.enabled_done");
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

<div class="page">
  <section>
    <h2 class="big">{t("tele.title")}</h2>
    <p>{t("tele.explain")}</p>
    <ul class="bullets">
      <li>{t("tele.change_cfg")}</li>
    </ul>
    <p class="muted">{t("tele.reversible")}</p>
    <p>{t("tele.ingame")}</p>
  </section>

  {#if app.settings}
    <section>
      <h2>{t("consent.section")}</h2>
      <label class="inline">
        <input
          type="checkbox"
          checked={app.settings.telemetry_consent === true}
          onchange={(e) => update({ telemetry_consent: e.currentTarget.checked })}
        />
        <span>{t("consent.check")}</span>
      </label>
      <p class="muted small">{t("consent.hint")}</p>
    </section>
  {/if}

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
            {#if connected(tele)}
              <span class="pill on">{t("tele.state_connected")}</span>
            {:else}
              <span class="pill {lv}">{t(`tele.state_${lv}`)}</span>
            {/if}
            {#if tele.port}<span class="muted">:{tele.port}</span>{/if}
            <span class="actions">
              <button class="primary" disabled={busy !== null || lv === "on" || !app.settings?.telemetry_consent} onclick={() => enable(tele.channel)}>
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
</div>
