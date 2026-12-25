<script lang="ts">
  import type { Settings } from "./api";
  import CardLinks from "./CardLinks.svelte";
  import { app, checkUpdate, t, update } from "./store.svelte";

  const channels: [string, string][] = [
    ["LIVE", "LIVE"],
    ["PTU", "PTU"],
    ["EPTU", "EPTU"],
    ["TECH-PREVIEW", "Tech Preview"],
  ];

  function toggleChannel(list: string[], channel: string, on: boolean) {
    update({ show_channel: on ? [...list, channel] : list.filter((c) => c !== channel) });
  }

  const s = $derived(app.settings);
</script>

{#if s}
  <div class="page">
    <section class="fields">
      <h2 class="big">{t("settings.card")}</h2>
      <fieldset>
        <legend>{t("settings.show_channel")}</legend>
        <div class="channels">
          {#each channels as [id, label] (id)}
            <label class="inline">
              <input
                type="checkbox"
                checked={s.show_channel.includes(id)}
                onchange={(e) => toggleChannel(s.show_channel, id, e.currentTarget.checked)}
              />
              <span>{label}</span>
            </label>
          {/each}
        </div>
      </fieldset>

      <CardLinks />
    </section>

    <section class="fields">
      <h2 class="big">{t("settings.app")}</h2>
      <label class="field">
        <span>{t("settings.language")}</span>
        <select value={s.lang} onchange={(e) => update({ lang: e.currentTarget.value as Settings["lang"] })}>
          <option value="fr">Français</option>
          <option value="en">English</option>
        </select>
        <small class="muted">{t("settings.language_hint")}</small>
      </label>

      <label class="field">
        <span>{t("settings.theme")}</span>
        <select value={s.theme} onchange={(e) => update({ theme: e.currentTarget.value as Settings["theme"] })}>
          <option value="auto">{t("settings.theme_auto")}</option>
          <option value="light">{t("settings.theme_light")}</option>
          <option value="dark">{t("settings.theme_dark")}</option>
        </select>
        <small class="muted">{t("settings.theme_hint")}</small>
      </label>

      <label class="inline">
        <input
          type="checkbox"
          checked={s.autostart}
          onchange={(e) => update({ autostart: e.currentTarget.checked })}
        />
        <span>{t("settings.autostart")}</span>
      </label>
      <div><button onclick={() => (app.onboarding = true)}>{t("onb.replay")}</button></div>
    </section>

    <section class="fields">
      <h2 class="big">{t("update.title")}</h2>
      <div class="update-row">
        <span>{t("update.version")} <strong>{app.info?.version ?? "-"}</strong></span>
        <button
          disabled={app.updateCheck === "checking" || app.updating || app.info?.demo}
          onclick={checkUpdate}
        >
          {app.updateCheck === "checking" ? t("update.checking") : t("update.check")}
        </button>
      </div>
      <label class="field">
        <span>{t("update.mode")}</span>
        <select
          value={s.update_mode}
          onchange={(e) => update({ update_mode: e.currentTarget.value as Settings["update_mode"] })}
        >
          <option value="ask">{t("update.mode_ask")}</option>
          <option value="when_game_closed">{t("update.mode_when_game_closed")}</option>
          <option value="immediate">{t("update.mode_immediate")}</option>
        </select>
        <small class="muted">{t("update.mode_hint")}</small>
      </label>
      {#if app.updateCheck === "up_to_date"}
        <small class="muted" role="status">{t("update.up_to_date")}</small>
      {:else if app.updateCheck === "found" && app.update}
        <small class="muted" role="status">{t("update.available")} <strong>{app.update}</strong></small>
      {/if}
    </section>

    <section id="legal">
      <h2 class="big">{t("app.legal")}</h2>
      <p>{t("app.unofficial")}</p>
      <!-- Trademark notice required by the RSI Fankit Agreement: kept verbatim, in English. -->
      <p lang="en">
        Star Citizen®, Squadron 42®, Roberts Space Industries®, and Cloud Imperium® are registered
        trademarks of Cloud Imperium Rights LLC. All rights reserved.
      </p>
      <p>{t("app.official_site")}</p>
      <p>{t("app.image_credits")}</p>
    </section>
  </div>
{/if}
