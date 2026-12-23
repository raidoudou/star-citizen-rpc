<script lang="ts">
  import Preview from "./Preview.svelte";
  import { activeProfile, pickProfile, PROFILE_IDS, setSwitch, SWITCH_GROUPS, type SwitchKey } from "./profiles";
  import Scene from "./Scene.svelte";
  import { app, t, update } from "./store.svelte";

  // Info that only the game telemetry provides (Game.log does not have it).
  const needsTelemetry = new Set<SwitchKey>([
    "show_ship",
    "show_role",
    "show_quantum",
    "show_flight",
    "show_contract_details",
    "show_crime_stat",
    "show_vehicle_stats",
    "show_mood",
    "show_uec",
  ]);

  const s = $derived(app.settings);
  const profile = $derived(s ? activeProfile(s) : null);

  /** The switches in one state, by name, without what the names say in brackets. */
  function names(on: boolean): string {
    const keys = SWITCH_GROUPS.flatMap(([, keys]) => keys).filter((k) => s?.[k] === on);
    return keys.map((k) => t(`settings.${k}`).split(/ ?[(:]/)[0]).join(", ");
  }
</script>

<Scene always />
<div class="page over-scene">
  <Preview />

  {#if s}
    <section>
      <h2 id="profiles" class="big">{t("profile.title")}</h2>
      <div class="profiles" role="group" aria-labelledby="profiles">
        {#each PROFILE_IDS as id (id)}
          <button aria-pressed={profile === id} onclick={() => update(pickProfile(s, id))}>
            {t(`profile.${id}`)}
          </button>
        {/each}
      </div>
      <p role="status">{t(`profile.${profile}_hint`)}</p>
    </section>

    {#if profile === "custom"}
      {#each SWITCH_GROUPS as [group, keys] (group)}
        <section>
          <h2>{t(`group.${group}`)}</h2>
          <ul class="checks">
            {#each keys as key (key)}
              <li>
                <label>
                  <span>
                    {t(`settings.${key}`)}
                    {#if needsTelemetry.has(key)}
                      <small class="muted" title={t("settings.needs_telemetry_hint")}>{t("settings.needs_telemetry")}</small>
                    {/if}
                    {#if key === "show_uec"}<small class="warn">{t("settings.show_uec_note")}</small>{/if}
                  </span>
                  <input
                    type="checkbox"
                    role="switch"
                    checked={s[key]}
                    onchange={(e) => update(setSwitch(key, e.currentTarget.checked))}
                  />
                </label>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    {:else}
      <div class="shown">
        <section>
          <h2>{t("profile.shown")}</h2>
          <p>{names(true)}</p>
        </section>
        <section>
          <h2>{t("profile.hidden")}</h2>
          <p class="muted">{names(false)}</p>
        </section>
      </div>
    {/if}
  {/if}
</div>

<style>
  .over-scene { margin-top: -72px; }
  .shown { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
  small { display: block; }
</style>
