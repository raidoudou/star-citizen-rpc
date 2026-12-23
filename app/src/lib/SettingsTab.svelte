<script lang="ts">
  import type { Settings } from "./api";
  import ErrorBox from "./ErrorBox.svelte";
  import Preview from "./Preview.svelte";
  import { activeProfile, pickProfile, PROFILE_IDS, setSwitch, type SwitchKey } from "./profiles";
  import { referralCode } from "./format";
  import { app, checkUpdate, t, update } from "./store.svelte";

  // Order from spec §6.
  const toggles: SwitchKey[] = [
    "show_activity",
    "show_ship",
    "show_role",
    "show_system",
    "show_zone",
    "show_quantum",
    "show_flight",
    "show_life",
    "show_contract",
    "show_contract_details",
    "show_prison",
    "show_crime_stat",
    "show_vehicle_stats",
    "show_mood",
    "show_session_time",
    "show_region",
    "show_handle",
    "show_profile_button",
    "show_kills",
    "show_uec",
  ];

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

  const channels: [string, string][] = [
    ["LIVE", "LIVE"],
    ["PTU", "PTU"],
    ["EPTU", "EPTU"],
    ["TECH-PREVIEW", "Tech Preview"],
  ];

  const enlistChoices: Settings["enlist"][] = ["official", "own", "support", "hidden"];
  let badCode = $state(false);

  function setReferral(text: string) {
    const code = referralCode(text);
    badCode = !code && text.trim() !== "";
    if (!badCode) update({ referral_code: code });
  }

  function toggleChannel(list: string[], channel: string, on: boolean) {
    update({ show_channel: on ? [...list, channel] : list.filter((c) => c !== channel) });
  }

  const s = $derived(app.settings);
  const profile = $derived(s ? activeProfile(s) : null);
</script>

<Preview />

{#if s}
  <section>
    <h2 id="profiles">{t("profile.title")}</h2>
    <div class="profiles" role="group" aria-labelledby="profiles">
      {#each PROFILE_IDS as id (id)}
        <button aria-pressed={profile === id} onclick={() => update(pickProfile(s, id))}>
          {t(`profile.${id}`)}
        </button>
      {/each}
    </div>
    <p class="muted small" role="status">{t(`profile.${profile}_hint`)}</p>
  </section>

  <section>
    {#if profile === "custom"}
      <h2>{t("settings.show")}</h2>
      <ul class="checks">
        {#each toggles as key (key)}
          <li>
            <label>
              <input
                type="checkbox"
                checked={s[key]}
                onchange={(e) => update(setSwitch(key, e.currentTarget.checked))}
              />
              <span>{t(`settings.${key}`)}</span>
              {#if needsTelemetry.has(key)}
                <span class="tele-badge" title={t("settings.needs_telemetry_hint")}>{t("settings.needs_telemetry")}</span>
              {/if}
            </label>
            {#if key === "show_uec"}
              <span class="note warn">{t("settings.show_uec_note")}</span>
            {/if}
          </li>
        {/each}
      </ul>
    {/if}
    <ul class="checks">
      <li class="channels">
        <span>{t("settings.show_channel")}</span>
        {#each channels as [id, label] (id)}
          <label>
            <input
              type="checkbox"
              checked={s.show_channel.includes(id)}
              onchange={(e) => toggleChannel(s.show_channel, id, e.currentTarget.checked)}
            />
            <span>{label}</span>
          </label>
        {/each}
      </li>
    </ul>
  </section>

  <section class="fields">
    <label class="field">
      <span>{t("settings.org_url")}</span>
      <input
        type="url"
        placeholder="https://"
        value={s.org_url ?? ""}
        onchange={(e) => update({ org_url: e.currentTarget.value.trim() || null })}
      />
      <small class="muted">{t("settings.org_url_hint")}</small>
    </label>

    <fieldset class="enlist">
      <legend>{t("enlist.title")}</legend>
      {#each enlistChoices as id (id)}
        <label class="inline">
          <input type="radio" name="enlist" checked={s.enlist === id} onchange={() => update({ enlist: id })} />
          <span>{t(`enlist.${id}`)}</span>
        </label>
        {#if id === "own" && s.enlist === "own"}
          <input
            type="text"
            aria-label={t("enlist.own")}
            aria-invalid={badCode}
            aria-describedby="referral-note"
            placeholder="STAR-XXXX-XXXX"
            value={s.referral_code ?? ""}
            onchange={(e) => setReferral(e.currentTarget.value)}
          />
          <small id="referral-note" class={badCode ? "warn" : "muted"} role="status">
            {t(badCode ? "enlist.bad_code" : "enlist.own_hint")}
          </small>
        {/if}
      {/each}
      <small class="muted">{t("enlist.hint")}</small>
    </fieldset>

    <label class="field">
      <span>{t("settings.language")}</span>
      <select value={s.lang} onchange={(e) => update({ lang: e.currentTarget.value as Settings["lang"] })}>
        <option value="fr">Français</option>
        <option value="en">English</option>
      </select>
      <small class="muted">{t("settings.language_hint")}</small>
    </label>

    <label class="inline">
      <input
        type="checkbox"
        checked={s.autostart}
        onchange={(e) => update({ autostart: e.currentTarget.checked })}
      />
      <span>{t("settings.autostart")}</span>
    </label>
  </section>

  <section class="fields">
    <h2>{t("update.title")}</h2>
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

  {#if app.error}<ErrorBox error={app.error} />{/if}
{/if}
