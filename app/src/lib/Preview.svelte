<script lang="ts">
  import { onMount } from "svelte";
  import { app, t } from "./store.svelte";
  import type { Presence } from "./api";
  import { formatClock, systemTimeMs } from "./format";

  /** Shown instead of the live presence. */
  let { sample }: { sample?: Presence | null } = $props();

  let now = $state(Date.now());
  onMount(() => {
    const id = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(id);
  });

  const presence = $derived(sample !== undefined ? sample : (app.status?.presence ?? null));
  const timer = $derived.by(() => {
    if (!presence) return null;
    if (presence.end) {
      const left = (systemTimeMs(presence.end) - now) / 1000;
      return `${formatClock(left)} ${t("preview.remaining")}`;
    }
    if (presence.start) {
      return `${formatClock((now - systemTimeMs(presence.start)) / 1000)} ${t("preview.elapsed")}`;
    }
    return null;
  });
</script>

<section class="preview" aria-label={t("preview.title")}>
  {#if presence}
    <div class="card">
      <div class="playing">{t("preview.playing")} <strong>{t("preview.game_name")}</strong></div>
      <div class="row">
        <div class="art" title={presence.large_text ?? ""}>
          {#if presence.large_image.startsWith("https://")}
            <img class="art-img" src={presence.large_image} alt="" />
          {:else}
            <span class="art-key">{presence.large_image}</span>
          {/if}
          {#if presence.small_image}
            <img class="badge-img" src={presence.small_image} alt="" title={presence.small_text ?? ""} />
          {/if}
        </div>
        <div class="lines">
          {#if presence.details}<div class="l1">{presence.details}</div>{/if}
          {#if presence.state}
            <div class="l2">
              {presence.state}{#if presence.party}
                ({t("preview.party").replace("{0}", String(presence.party[0])).replace("{1}", String(presence.party[1]))}){/if}
            </div>
          {/if}
          {#if timer}<div class="l3">{timer}</div>{/if}
        </div>
      </div>
      {#if presence.buttons.length}
        <div class="buttons">
          {#each presence.buttons as [label]}
            <span class="btn">{label}</span>
          {/each}
        </div>
      {/if}
    </div>
  {:else}
    <div class="card"><p class="idle">{t("preview.idle")}</p></div>
  {/if}
  {#if app.info?.demo && sample === undefined}<p class="muted small demo">{t("preview.demo")}</p>{/if}
</section>

<style>
  .demo { margin-top: 8px; }
</style>
