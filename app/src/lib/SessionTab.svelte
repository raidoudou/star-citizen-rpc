<script lang="ts">
  import { formatMinutes, systemTimeMs } from "./format";
  import Scene from "./Scene.svelte";
  import { app, lang, t } from "./store.svelte";

  const s = $derived(app.status?.session ?? null);
  const when = $derived.by(() => {
    if (!s) return "";
    const start = new Date(systemTimeMs(s.started));
    const day = start.toLocaleDateString(lang(), { weekday: "long", day: "numeric", month: "long" });
    const time = (d: Date) => d.toLocaleTimeString(lang(), { hour: "2-digit", minute: "2-digit" });
    const end = s.ended ? time(new Date(systemTimeMs(s.ended))) : t("session.running");
    return `${day}, ${time(start)} – ${end}`;
  });
  const duration = $derived.by(() => {
    if (!s) return "";
    // The status refreshes while the game runs, and with it this duration.
    const end = s.ended ? systemTimeMs(s.ended) : Date.now();
    return formatMinutes(Math.floor((end - systemTimeMs(s.started)) / 60_000));
  });
  const counts = $derived<[string, number][]>(
    s ? [["jumps", s.jumps], ["kills", s.kills], ["deaths", s.deaths]] : [],
  );
</script>

<Scene />
<div class="page">
  {#if !s}
    <p class="muted">{t("session.none")}</p>
  {:else}
    <section>
      <h2>{t(s.ended ? "session.last" : "session.current")}</h2>
      <p class="duration">{duration}</p>
      <p>{when}</p>
      <dl class="counts">
        {#each counts as [key, n] (key)}
          <div><dt>{t(`session.${key}`)}</dt><dd>{n}</dd></div>
        {/each}
      </dl>
    </section>

    <section>
      <h2>{t("session.ships")}</h2>
      {#if s.ships.length}
        <ul class="rows">
          {#each s.ships as [name, minutes] (name)}
            <li><span>{name}</span><span class="muted">{formatMinutes(minutes)}</span></li>
          {/each}
        </ul>
      {:else}
        <p class="muted">{t("session.no_ships")}</p>
      {/if}
    </section>

    <section>
      <h2>{t("session.places")}</h2>
      {#if s.places.length}
        <ul class="rows">
          {#each s.places as place (place)}<li>{place}</li>{/each}
        </ul>
      {:else}
        <p class="muted">{t("session.no_places")}</p>
      {/if}
    </section>
  {/if}
  <p class="muted small">{t("session.private")}</p>
</div>

<style>
  .duration { margin: 0; font-size: 44px; font-weight: 600; line-height: 1.1; }
  .counts { display: flex; gap: 32px; margin: 16px 0 0; }
  .counts div { display: flex; flex-direction: column-reverse; }
  .counts dt { color: var(--muted); }
  .counts dd { margin: 0; font-size: 26px; font-weight: 600; line-height: 1.15; font-variant-numeric: tabular-nums; }
</style>
