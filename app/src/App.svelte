<script lang="ts">
  import { onMount, tick } from "svelte";
  import { MediaQuery } from "svelte/reactivity";
  import TelemetryAlert from "./lib/TelemetryAlert.svelte";
  import Onboarding from "./lib/Onboarding.svelte";
  import DiagnosticTab from "./lib/DiagnosticTab.svelte";
  import ErrorBox from "./lib/ErrorBox.svelte";
  import PresenceTab from "./lib/PresenceTab.svelte";
  import { activeProfile } from "./lib/profiles";
  import SessionTab from "./lib/SessionTab.svelte";
  import SettingsTab from "./lib/SettingsTab.svelte";
  import TelemetryTab from "./lib/TelemetryTab.svelte";
  import UpdatePrompt from "./lib/UpdatePrompt.svelte";
  import { app, init, t } from "./lib/store.svelte";

  const tabs = ["presence", "session", "telemetry", "diagnostic", "settings"] as const;
  let tab = $state<(typeof tabs)[number]>("presence");

  onMount(() => {
    init();
  });

  // The window takes the profile's colour: a glance tells what is published.
  const systemDark = new MediaQuery("prefers-color-scheme: dark");
  $effect(() => {
    if (!app.settings) return;
    const { theme } = app.settings;
    const { dataset } = document.documentElement;
    dataset.profile = activeProfile(app.settings);
    dataset.theme = theme === "auto" ? (systemDark.current ? "dark" : "light") : theme;
  });

  async function openLegal() {
    tab = "settings";
    await tick();
    document.getElementById("legal")?.scrollIntoView();
  }
</script>

{#if app.onboarding}
  <Onboarding />
{:else}
  <main>
    <h1 class="sr-only">{t("app.title")}</h1>
    <UpdatePrompt />
    <TelemetryAlert onopen={() => (tab = "telemetry")} />
    {#if app.error}<ErrorBox error={app.error} />{/if}

    {#key tab}
      <div class="content">
        {#if !app.settings}
          <p class="page muted">…</p>
        {:else if tab === "presence"}
          <PresenceTab />
        {:else if tab === "session"}
          <SessionTab />
        {:else if tab === "telemetry"}
          <TelemetryTab />
        {:else if tab === "diagnostic"}
          <DiagnosticTab />
        {:else}
          <SettingsTab />
        {/if}
      </div>
    {/key}

    <footer>
      <span>{t("app.notice")}</span>
      <button class="link" onclick={openLegal}>{t("app.legal")}</button>
    </footer>
    <nav aria-label={t("app.title")}>
      {#each tabs as id (id)}
        <button aria-current={tab === id ? "page" : undefined} onclick={() => (tab = id)}>
          {t(`tab.${id}`)}
        </button>
      {/each}
    </nav>
  </main>
{/if}
