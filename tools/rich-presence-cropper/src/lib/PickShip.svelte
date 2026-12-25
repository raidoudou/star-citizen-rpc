<script lang="ts">
  import { onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { matches } from "./names";
  import type { Ship } from "./progress";
  import { thumbnail } from "./thumbs";

  let { ships, name, onpick, onclose }: {
    ships: Ship[];
    name: string;
    onpick: (s: Ship) => void;
    onclose: () => void;
  } = $props();

  const SHOWN = 4;
  let dialog: HTMLDialogElement;
  let list = $state<HTMLElement | null>(null);
  let query = $state("");
  let picked = $state(0);
  let shown = $derived(ships.filter((s) => !query.trim() || matches(query, [s.name])));
  /** The same name in two folders: the folder tells them apart. */
  const twice = (s: Ship) => ships.some((o) => o !== s && o.name === s.name);

  onMount(() => dialog.showModal());

  function keydown(e: KeyboardEvent) {
    e.stopPropagation(); // The shortcuts of the image behind stay quiet.
    if (e.key === "Escape") onclose();
    else if (e.key === "ArrowDown" && shown.length) picked = (picked + 1) % shown.length;
    else if (e.key === "ArrowUp" && shown.length) picked = (picked || shown.length) - 1;
    else if (e.key === "Enter" && e.target instanceof HTMLInputElement) {
      if (!e.repeat && shown[picked]) onpick(shown[picked]);
    } else return;
    e.preventDefault();
    list?.children[picked]?.scrollIntoView({ block: "nearest" });
  }
</script>

<dialog bind:this={dialog} {onclose} onkeydown={keydown} aria-labelledby="pick-ship">
  <h2 id="pick-ship"><span class="target">{name}</span> : mêmes images que quel vaisseau ?</h2>
  <p class="muted small">Il prend toutes ses images, et celles que tu lui ajouteras plus tard.</p>
  <!-- svelte-ignore a11y_autofocus -->
  <input
    autofocus
    bind:value={query}
    oninput={() => (picked = 0)}
    placeholder="Chercher un vaisseau"
    aria-label="Chercher un vaisseau"
    role="combobox"
    aria-expanded="true"
    aria-controls="ships"
    aria-activedescendant={shown.length ? `ship-${picked}` : undefined}
    spellcheck="false"
    autocomplete="off"
  />
  {#if shown.length}
    <div class="ships" id="ships" role="listbox" aria-label="Vaisseaux qui ont des images" bind:this={list}>
      {#each shown as s, i (`${s.dir}|${s.name}`)}
        <!-- The keyboard works from the search field. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="ship" class:on={i === picked} id="ship-{i}" role="option" tabindex="-1" aria-selected={i === picked} onclick={() => onpick(s)}>
          <span class="what">
            <span>{s.name}</span>
            <span class="muted small">{s.images.length} image{s.images.length > 1 ? "s" : ""}{twice(s) ? ` · ${s.dir}` : ""}</span>
          </span>
          {#each s.images.slice(0, SHOWN) as d (d.path)}
            <canvas width="112" height="112" use:thumbnail={convertFileSrc(d.path)}></canvas>
          {/each}
        </div>
      {/each}
    </div>
  {:else}
    <p class="muted none">
      {ships.length ? "Aucun vaisseau de ce nom." : "Aucune image exportée n'est encore dans le dossier output."}
    </p>
  {/if}
  <div class="row"><button onclick={onclose}>Annuler</button></div>
</dialog>

<style>
  dialog {
    width: min(560px, calc(100vw - 48px)); height: min(620px, calc(100vh - 48px)); padding: 20px;
    color: var(--text); background: var(--panel); border: 1px solid var(--line); border-radius: 12px;
  }
  dialog[open] { display: flex; flex-direction: column; gap: 12px; }
  dialog::backdrop { background: rgba(10, 12, 20, 0.7); }
  h2 { margin: 0; font-size: 16px; }
  p { margin: 0; }
  .target { color: var(--accent); overflow-wrap: anywhere; }
  .ships, .none { flex: 1; min-height: 0; }
  .ships { overflow-y: auto; border: 1px solid var(--line); border-radius: 8px; }
  .ship { display: flex; align-items: center; gap: 6px; padding: 6px 10px; cursor: pointer; }
  .ship:hover, .ship:focus-visible { background: var(--panel-2); }
  .ship.on { background: var(--line); }
  canvas { flex: none; width: 48px; height: 48px; border-radius: 5px; background: var(--bg); }
  .what { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .row { justify-content: flex-end; }
</style>
