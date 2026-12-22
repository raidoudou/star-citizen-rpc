<script lang="ts">
  import { telemetryProblem } from "./format";
  import { app, t } from "./store.svelte";

  let { onopen }: { onopen: () => void } = $props();

  /** The game takes a while to start its server, and reconnections are short. */
  const DELAY_MS = 90_000;

  const problem = $derived(telemetryProblem(app.status));
  const failing = $derived(problem !== null);
  let shown = $state(false);

  $effect(() => {
    if (!failing) return;
    const id = setTimeout(() => (shown = true), DELAY_MS);
    return () => {
      clearTimeout(id);
      shown = false;
    };
  });
</script>

{#if shown && problem}
  <div class="alert" role="status">
    <span>{t("tele.alert")} <span class="muted">{t(problem)}</span></span>
    <button onclick={onopen}>{t("tele.alert_open")}</button>
  </div>
{/if}

<style>
  .alert {
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
    padding: 8px 16px; background: var(--panel-2); border-bottom: 1px solid var(--warn);
    font-size: 13px;
  }
  button { flex: none; }
</style>
