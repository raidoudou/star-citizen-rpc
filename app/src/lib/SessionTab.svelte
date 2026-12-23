<script lang="ts">
  import { formatMinutes, systemTimeMs } from "./format";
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
  const counts = $derived<[string, number][]>(
    s ? [["jumps", s.jumps], ["kills", s.kills], ["deaths", s.deaths]] : [],
  );
</script>

{#if !s}
  <p class="muted">{t("session.none")}</p>
{:else}
  <section>
    <h2>{t(s.ended ? "session.last" : "session.current")}</h2>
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
      <ul class="recap">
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
      <ul class="recap">
        {#each s.places as place (place)}<li>{place}</li>{/each}
      </ul>
    {:else}
      <p class="muted">{t("session.no_places")}</p>
    {/if}
  </section>
{/if}
<p class="muted small">{t("session.private")}</p>
