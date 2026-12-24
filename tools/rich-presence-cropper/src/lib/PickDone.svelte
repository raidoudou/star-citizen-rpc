<script lang="ts">
  import { onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { matches } from "./names";
  import type { Done } from "./progress";
  import { thumbnail } from "./thumbs";

  let { images, name, onpick, onclose }: {
    images: Done[];
    name: string;
    onpick: (d: Done) => void;
    onclose: () => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let list = $state<HTMLElement | null>(null);
  let query = $state("");
  let picked = $state(0);
  let shown = $derived(images.filter((d) => !query.trim() || matches(query, [d.name, ...d.links])));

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

<dialog bind:this={dialog} {onclose} onkeydown={keydown} aria-labelledby="pick-done">
  <h2 id="pick-done">Quelle image pour <span class="target">{name}</span> ?</h2>
  <!-- svelte-ignore a11y_autofocus -->
  <input
    autofocus
    bind:value={query}
    oninput={() => (picked = 0)}
    placeholder="Chercher une image déjà faite"
    aria-label="Chercher une image déjà faite"
    role="combobox"
    aria-expanded="true"
    aria-controls="done-images"
    aria-activedescendant={shown.length ? `done-${picked}` : undefined}
    spellcheck="false"
    autocomplete="off"
  />
  {#if shown.length}
    <div class="images" id="done-images" role="listbox" aria-label="Images déjà faites" bind:this={list}>
      {#each shown as d, i (d.key)}
        <!-- The keyboard works from the search field. -->
        <!-- svelte-ignore a11y_click_events_have_key_events -->
        <div class="image" class:on={i === picked} id="done-{i}" role="option" tabindex="-1" aria-selected={i === picked} onclick={() => onpick(d)}>
          <canvas width="112" height="112" use:thumbnail={convertFileSrc(d.path)}></canvas>
          <span class="what">
            <span>{d.name}</span>
            {#if d.links.length}<span class="muted small">Aussi pour : {d.links.join(", ")}</span>{/if}
          </span>
        </div>
      {/each}
    </div>
  {:else}
    <p class="muted none">
      {images.length ? "Aucune image de ce nom." : "Aucune image exportée n'est encore dans le dossier output."}
    </p>
  {/if}
  <div class="row"><button onclick={onclose}>Annuler</button></div>
</dialog>

<style>
  dialog {
    width: min(520px, calc(100vw - 48px)); height: min(620px, calc(100vh - 48px)); padding: 20px;
    color: var(--text); background: var(--panel); border: 1px solid var(--line); border-radius: 12px;
  }
  dialog[open] { display: flex; flex-direction: column; gap: 12px; }
  dialog::backdrop { background: rgba(10, 12, 20, 0.7); }
  h2 { margin: 0; font-size: 16px; }
  .target { color: var(--accent); overflow-wrap: anywhere; }
  .images, .none { flex: 1; min-height: 0; }
  .images { overflow-y: auto; border: 1px solid var(--line); border-radius: 8px; }
  .image { display: flex; align-items: center; gap: 12px; padding: 6px 10px; cursor: pointer; }
  .image:hover, .image:focus-visible { background: var(--panel-2); }
  .image.on { background: var(--line); }
  canvas { flex: none; width: 48px; height: 48px; border-radius: 5px; background: var(--bg); }
  .what { min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .row { justify-content: flex-end; }
</style>