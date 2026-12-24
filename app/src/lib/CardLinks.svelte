<script lang="ts">
  import type { Settings } from "./api";
  import { httpsUrl, referralCode } from "./format";
  import { app, t, update } from "./store.svelte";

  /** The buttons under the card: the org's page and "Join the 'Verse!".
   * `invalid`: a field holds text that was not saved. */
  let { invalid = $bindable(false) }: { invalid?: boolean } = $props();

  const enlistChoices: Settings["enlist"][] = ["official", "own", "support", "hidden"];
  let badUrl = $state(false);
  let badCode = $state(false);
  const s = $derived(app.settings);

  $effect(() => {
    invalid = badUrl || badCode;
    return () => (invalid = false);
  });

  function setOrg(text: string) {
    const url = httpsUrl(text);
    badUrl = !url && text.trim() !== "";
    if (!badUrl) update({ org_url: url });
  }

  function setReferral(text: string) {
    const code = referralCode(text);
    badCode = !code && text.trim() !== "";
    if (!badCode) update({ referral_code: code });
  }

  function setEnlist(enlist: Settings["enlist"]) {
    badCode = false;
    update({ enlist });
  }
</script>

{#if s}
  <label class="field">
    <span>{t("settings.org_url")}</span>
    <input
      type="url"
      aria-invalid={badUrl}
      aria-describedby="org-note"
      placeholder="https://robertsspaceindustries.com/orgs/..."
      value={s.org_url ?? ""}
      onchange={(e) => setOrg(e.currentTarget.value)}
    />
    <small id="org-note" class={badUrl ? "warn" : "muted"} role="status">
      {t(badUrl ? "settings.org_url_bad" : "settings.org_url_hint")}
    </small>
  </label>

  <fieldset>
    <legend>{t("enlist.title")}</legend>
    {#each enlistChoices as id (id)}
      <label class="inline">
        <input type="radio" name="enlist" checked={s.enlist === id} onchange={() => setEnlist(id)} />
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
{/if}
