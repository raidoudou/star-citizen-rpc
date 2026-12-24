<script lang="ts">
  import { app, t, update } from "./store.svelte";
</script>

{#if app.settings?.telemetry_consent === null}
  <section class="consent" aria-labelledby="consent-title">
    <h2 id="consent-title">{t("consent.title")}</h2>
    <p>{t("consent.text")}</p>
    <p class="muted">{t("consent.later")}</p>
    <div class="actions">
      <button onclick={() => update({ telemetry_consent: true })}>{t("consent.yes")}</button>
      <button onclick={() => update({ telemetry_consent: false })}>{t("consent.no")}</button>
    </div>
  </section>
{/if}

<style>
  .consent {
    display: grid; gap: 8px; padding: 14px 20px;
    background: var(--panel-2); border-bottom: 1px solid var(--line);
  }
  h2, p { margin: 0; }
  .muted { color: var(--text); }
  .actions { display: flex; flex-wrap: wrap; gap: 8px; }
</style>
