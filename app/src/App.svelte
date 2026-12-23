<script lang="ts">
  import { onMount } from "svelte";
  import TelemetryAlert from "./lib/TelemetryAlert.svelte";
  import DiagnosticTab from "./lib/DiagnosticTab.svelte";
  import SessionTab from "./lib/SessionTab.svelte";
  import SettingsTab from "./lib/SettingsTab.svelte";
  import TelemetryTab from "./lib/TelemetryTab.svelte";
  import UpdatePrompt from "./lib/UpdatePrompt.svelte";
  import { app, init, t } from "./lib/store.svelte";

  const tabs = ["settings", "session", "diagnostic", "telemetry"] as const;
  let tab = $state<(typeof tabs)[number]>("settings");

  onMount(() => {
    init();
  });
</script>

<main>
  <header>
    <h1>{t("app.title")}</h1>
    <div class="tabs" role="tablist">
      {#each tabs as id (id)}
        <button
          role="tab"
          aria-selected={tab === id}
          class:active={tab === id}
          onclick={() => (tab = id)}
        >
          {t(`tab.${id}`)}
        </button>
      {/each}
    </div>
  </header>

  <UpdatePrompt />
  <TelemetryAlert onopen={() => (tab = "telemetry")} />

  <div class="content" role="tabpanel">
    {#if !app.settings}
      <p class="muted">…</p>
    {:else if tab === "settings"}
      <SettingsTab />
    {:else if tab === "session"}
      <SessionTab />
    {:else if tab === "diagnostic"}
      <DiagnosticTab />
    {:else}
      <TelemetryTab />
    {/if}
  </div>

  <footer class="fan-notice">
    <p>{t("app.unofficial")}</p>
    <!-- Trademark notice required by the RSI Fankit Agreement: kept verbatim, in English. -->
    <p>
      Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered
      trademarks of Cloud Imperium Rights LLC. All rights reserved.
    </p>
    <p>{t("app.official_site")}</p>
    <p>{t("app.image_credits")}</p>
  </footer>
</main>
