<script lang="ts">
  import type { Health } from "./api";
  import { healthView } from "./format";
  import { app, t } from "./store.svelte";

  const status = $derived(app.status);

  const gameText = $derived.by(() => {
    if (!status?.game) return t("diag.game_none");
    return status.game === "UNKNOWN" ? t("diag.game_unknown") : status.game;
  });
  const gameState = $derived(status?.game ? "ok" : "waiting");

  function rows(h: Health | undefined) {
    if (!h) return { state: "off", text: "" };
    const v = healthView(h);
    return { state: v.state, text: v.key ? t(v.key) : t("diag.state_ok") };
  }

  const log = $derived(rows(status?.log));
  const telemetry = $derived(rows(status?.telemetry));
  const stateLabel = (s: string) => t(`diag.state_${s}`);
</script>

<div class="page">
  <section>
    <h2 class="big">{t("tab.diagnostic")}</h2>
    <ul class="diag">
      <li>
        <span class="dot {gameState}" aria-hidden="true"></span>
        <div>
          <div class="label">{t("diag.game")}</div>
          <div class="value">{gameText}</div>
        </div>
      </li>
      <li>
        <span class="dot {log.state}" aria-hidden="true"></span>
        <div>
          <div class="label">{t("diag.log")} <span class="tag">{stateLabel(log.state)}</span></div>
          <div class="value">{log.text}</div>
        </div>
      </li>
      <li>
        <span class="dot {telemetry.state}" aria-hidden="true"></span>
        <div>
          <div class="label">
            {t("diag.telemetry")} <span class="tag">{stateLabel(telemetry.state)}</span>
          </div>
          <div class="value">{telemetry.text}</div>
        </div>
      </li>
      <li>
        <span class="dot {status?.discord ? 'ok' : 'off'}" aria-hidden="true"></span>
        <div>
          <div class="label">{t("diag.discord")}</div>
          <div class="value">{status?.discord ? t("diag.discord_ok") : t("diag.discord_off")}</div>
        </div>
      </li>
      <li>
        <span class="dot ok" aria-hidden="true"></span>
        <div>
          <div class="label">{t("diag.data")}</div>
          <div class="value">{status?.data_version ?? "-"}</div>
        </div>
      </li>
    </ul>
  </section>
</div>
