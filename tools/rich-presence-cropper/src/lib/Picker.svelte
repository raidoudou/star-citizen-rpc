<script lang="ts">
  import type { Folder } from "./progress";

  let {
    folders,
    onstart,
    onreset,
    oncancel,
  }: {
    folders: Folder[];
    onstart: (subDirs: string[]) => void;
    onreset: (subDirs: string[]) => void;
    oncancel: () => void;
  } = $props();

  let off = $state<Record<string, boolean>>({});
  let chosen = $derived(folders.filter((f) => !off[f.subDir]));
  let total = $derived(chosen.reduce((n, f) => n + f.total, 0));
  let handled = $derived(chosen.reduce((n, f) => n + f.handled, 0));
  let left = $derived(total - handled);
  let subDirs = $derived(chosen.map((f) => f.subDir));

  function setAll(on: boolean) {
    off = on ? {} : Object.fromEntries(folders.map((f) => [f.subDir, true]));
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Escape") oncancel();
    else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement) && total) onstart(subDirs);
    else return;
    e.preventDefault();
  }
</script>

<svelte:window onkeydown={keydown} />

<section class="picker">
  <h2>{folders.length > 1 ? "Quels dossiers recadrer ?" : "Reprendre ce lot ?"}</h2>
  {#if folders.length > 1}
    <div class="row">
      <button class="link" onclick={() => setAll(true)}>Tout cocher</button>
      <button class="link" onclick={() => setAll(false)}>Tout décocher</button>
    </div>
    <ul>
      {#each folders as f (f.subDir)}
        <li>
          <label>
            <input type="checkbox" checked={!off[f.subDir]} onchange={(e) => (off[f.subDir] = !e.currentTarget.checked)} />
            <span class="name">{f.subDir || "Dossier principal"}</span>
            <span class="muted">
              {f.total} image{f.total > 1 ? "s" : ""}{f.handled ? `, ${f.handled === f.total ? "tout est fait" : `${f.total - f.handled} à faire`}` : ""}
            </span>
          </label>
        </li>
      {/each}
    </ul>
  {/if}
  {#if handled}
    <p class="muted">
      {handled} image{handled > 1 ? "s" : ""} déjà traitée{handled > 1 ? "s" : ""} sur {total}. {left ? "On reprend à la première qui reste." : "Il ne reste rien à faire."}
    </p>
  {/if}
  <div class="row">
    <button class="primary" disabled={!total} onclick={() => onstart(subDirs)}>
      {#if !handled}Commencer ({total}){:else if left}Reprendre ({left}){:else}Revoir les images{/if}
    </button>
    {#if handled}<button onclick={() => onreset(subDirs)}>Repartir de zéro</button>{/if}
    <button onclick={oncancel}>Annuler</button>
  </div>
</section>

<style>
  .picker { flex: 1; min-height: 0; padding: 32px; display: flex; flex-direction: column; gap: 12px; width: min(620px, 100%); }
  ul { list-style: none; margin: 0; padding: 0; overflow-y: auto; border: 1px solid var(--line); border-radius: 8px; }
  li + li { border-top: 1px solid var(--line); }
  label { display: flex; align-items: center; gap: 10px; padding: 9px 12px; cursor: pointer; }
  label:hover, label:focus-within { background: var(--panel); }
  .name { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .muted { font-variant-numeric: tabular-nums; }
</style>
