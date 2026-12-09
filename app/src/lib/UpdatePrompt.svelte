<script lang="ts">
  import { app, installUpdate, t } from "./store.svelte";
</script>

{#if app.update}
  <div class="update" role="status">
    <span>{t("update.available")} <strong>{app.update}</strong></span>
    <span class="actions">
      <button class="primary" disabled={app.updating} onclick={installUpdate}>
        {app.updating ? t("update.installing") : t("update.install")}
      </button>
      <button disabled={app.updating} onclick={() => (app.update = null)}>{t("update.later")}</button>
    </span>
  </div>
{/if}

<style>
  .update {
    display: flex; align-items: center; justify-content: space-between; gap: 8px;
    padding: 8px 16px; background: var(--panel-2); border-bottom: 1px solid var(--line);
    font-size: 13px;
  }
  .actions { display: flex; gap: 6px; }
</style>
