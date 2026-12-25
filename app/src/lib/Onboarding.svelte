<script lang="ts">
  import { tick } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { fade, fly } from "svelte/transition";
  import { api, type Presence, type Settings } from "./api";
  import CardLinks from "./CardLinks.svelte";
  import ErrorBox from "./ErrorBox.svelte";
  import GameSetup from "./GameSetup.svelte";
  import Preview from "./Preview.svelte";
  import { activeProfile, pickProfile, PROFILE_IDS } from "./profiles";
  import { app, t, update } from "./store.svelte";
  import Voyage from "./Voyage.svelte";

  const STEPS = ["welcome", "profile", "links", "telemetry", "game", "ready"] as const;
  let index = $state(0);
  let direction = $state(1);
  /** The telemetry step shows the card with it or without it. */
  let compareWith = $state(true);
  /** A link typed on the buttons step was not understood. */
  let badLink = $state(false);
  let sample = $state<Presence | null>(null);
  let heading = $state<HTMLElement>();

  const id = $derived(STEPS[index]);
  const s = $derived(app.settings);
  const consent = $derived(s?.telemetry_consent ?? null);
  const blocked = $derived(id === "telemetry" && consent === null);
  const motion = (ms: number) => (prefersReducedMotion.current ? 0 : ms);

  // The real card builder, on a sample flight, with the settings picked so far.
  $effect(() => {
    if (!app.settings) return;
    const telemetry = id === "telemetry" ? compareWith : id !== "ready" || consent === true;
    let stale = false;
    api
      .samplePresence($state.snapshot(app.settings), telemetry)
      .then((p) => !stale && (sample = p))
      .catch(() => !stale && (sample = null));
    return () => (stale = true);
  });

  async function go(to: number) {
    direction = to > index ? 1 : -1;
    index = to;
    await tick();
    heading?.focus({ preventScroll: true });
  }

  async function answer(yes: boolean) {
    await update({ telemetry_consent: yes });
    // A failed save puts the old answer back: stay here, the error shows.
    if (app.settings?.telemetry_consent === yes) await go(index + 1);
  }
</script>

{#snippet card()}
  {#if sample}
    <div class="sample">
      <p class="muted small">{t("onb.sample")}</p>
      {#key `${sample.details}|${sample.state}|${sample.large_image}`}
        <div in:fade={{ duration: motion(260) }}><Preview {sample} /></div>
      {/key}
    </div>
  {/if}
{/snippet}

<main class="onboarding">
  <Voyage step={index} steps={STEPS.length} />

  {#key index}
    <div class="content" in:fly={{ x: direction * 56, duration: motion(420), delay: motion(120) }}>
      <div class="page">
        <header>
          <p class="muted small">{t("onb.step").replace("{0}", String(index + 1)).replace("{1}", String(STEPS.length))}</p>
          <h1 bind:this={heading} tabindex="-1">{t(`onb.${id}_title`)}</h1>
          <p>{t(id === "game" && !consent ? "onb.game_text_log" : `onb.${id}_text`)}</p>
        </header>

        {#if app.error}<ErrorBox error={app.error} />{/if}

        {#if s && id === "welcome"}
          {@render card()}
          <label class="field">
            <span>{t("settings.language")}</span>
            <select value={s.lang} onchange={(e) => update({ lang: e.currentTarget.value as Settings["lang"] })}>
              <option value="fr">Français</option>
              <option value="en">English</option>
            </select>
          </label>
        {:else if s && id === "profile"}
          <section>
            <div class="profiles" role="group" aria-label={t("profile.title")}>
              {#each PROFILE_IDS as p (p)}
                <button aria-pressed={activeProfile(s) === p} onclick={() => update(pickProfile(s, p))}>
                  {t(`profile.${p}`)}
                </button>
              {/each}
            </div>
            <p role="status">
              {activeProfile(s) === "custom" ? t("onb.profile_custom") : t(`profile.${activeProfile(s)}_hint`)}
            </p>
          </section>
          {@render card()}
        {:else if id === "links"}
          {@render card()}
          <section class="fields"><CardLinks bind:invalid={badLink} /></section>
        {:else if id === "telemetry"}
          <section>
            <div class="profiles two" role="group" aria-label={t("onb.compare")}>
              <button aria-pressed={compareWith} onclick={() => (compareWith = true)}>{t("onb.with")}</button>
              <button aria-pressed={!compareWith} onclick={() => (compareWith = false)}>{t("onb.without")}</button>
            </div>
            {@render card()}
          </section>
          <section aria-labelledby="consent">
            <h2 id="consent">{t("consent.title")}</h2>
            <p>{t("consent.text")}</p>
            <!-- Same weight for both answers: this is the player's choice. -->
            <div class="answers">
              <button aria-pressed={consent === true} onclick={() => answer(true)}>{t("consent.yes")}</button>
              <button aria-pressed={consent === false} onclick={() => answer(false)}>{t("consent.no")}</button>
            </div>
            <p class="muted small">{t("consent.later")}</p>
          </section>
        {:else if id === "game"}
          <GameSetup versions={consent === true} />
          {#if consent}
            <section>
              <h2>{t("onb.ingame_title")}</h2>
              <p>{t("tele.ingame")}</p>
            </section>
          {/if}
        {:else if s && id === "ready"}
          {@render card()}
          <label class="field">
            <span>{t("settings.theme")}</span>
            <select value={s.theme} onchange={(e) => update({ theme: e.currentTarget.value as Settings["theme"] })}>
              <option value="auto">{t("settings.theme_auto")}</option>
              <option value="light">{t("settings.theme_light")}</option>
              <option value="dark">{t("settings.theme_dark")}</option>
            </select>
          </label>
          <label class="inline">
            <input
              type="checkbox"
              checked={s.autostart}
              onchange={(e) => update({ autostart: e.currentTarget.checked })}
            />
            <span>{t("settings.autostart")}</span>
          </label>
          <p class="muted">{t("onb.ready_tray")}</p>
        {/if}
      </div>
    </div>
  {/key}

  <div class="steps">
    {#if index > 0}<button onclick={() => go(index - 1)}>{t("onb.back")}</button>{/if}
    {#if index < STEPS.length - 1}
      {#if !blocked}
        <button class="primary" disabled={badLink} onclick={() => go(index + 1)}>{t(index === 0 ? "onb.start" : "onb.next")}</button>
      {/if}
    {:else}
      <button class="primary" onclick={() => (app.onboarding = false)}>{t("onb.finish")}</button>
    {/if}
  </div>
  <footer>{t("app.notice")}</footer>
</main>

<style>
  .onboarding { overflow: hidden; }
  .content { overflow-x: hidden; }
  h1 { margin: 0 0 8px; font-size: 26px; font-weight: 700; line-height: 1.2; text-wrap: balance; outline: none; }
  header p { max-width: 62ch; margin-bottom: 0; }
  header .small { margin-bottom: 2px; }
  .sample > p { margin-bottom: 6px; }
  .two { grid-template-columns: 1fr 1fr; }
  .answers { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; margin: 12px 0; }
  .answers button { min-height: 46px; font-weight: 600; border-width: 2px; }
  .answers button[aria-pressed="true"] { border-color: var(--text); }
  .steps { flex: none; display: flex; gap: 10px; padding: 12px 20px; background: var(--panel); }
  .steps button { min-height: 42px; padding: 0 20px; }
  .steps .primary { margin-left: auto; }
  footer { padding-top: 0; padding-bottom: 10px; }
</style>
