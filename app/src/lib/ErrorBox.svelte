<script lang="ts">
  import type { CmdError } from "./api";
  import { t } from "./store.svelte";

  let { error }: { error: CmdError } = $props();
</script>

<div class="error" role="alert">
  <div>{t(error.key)}</div>
  {#if error.details}
    <details>
      <summary>{t("error.details")}</summary>
      <pre>{error.details}</pre>
    </details>
  {/if}
</div>
