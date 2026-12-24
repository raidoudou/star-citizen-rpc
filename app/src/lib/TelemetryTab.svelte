<script lang="ts">
  import GameSetup from "./GameSetup.svelte";
  import { app, t, update } from "./store.svelte";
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

  <GameSetup />
</div>
