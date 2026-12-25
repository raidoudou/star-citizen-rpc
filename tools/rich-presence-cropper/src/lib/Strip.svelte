<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { fileName, matches } from "./names";
  import type { Item } from "./progress";
  import { thumbnail } from "./thumbs";

  let { items, index, onpick, input = $bindable() }: {
    items: Item[];
    index: number;
    onpick: (i: number) => void;
    input: HTMLInputElement | null;
  } = $props();

  let query = $state("");
  let shown = $derived(
    items
      .map((it, i) => ({ it, i }))
      .filter(({ it }) => !query.trim() || matches(query, [fileName(it.path), it.name, it.subDir, ...it.links, it.out?.fileName ?? ""])),
  );

  const LABEL = { todo: "à faire", saved: "enregistrée", skipped: "passée", replace: "à remplacer" };
  const MARK = { todo: "", saved: "✓", skipped: "–", replace: "!" };
  let strip: HTMLElement;

  $effect(() => {
    void shown.length;
    void index;
    strip.querySelector(".current")?.scrollIntoView({ inline: "center", block: "nearest" });
  });

  function keydown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      // Never saves the image on screen from here.
      if (query.trim() && shown.length) {
        onpick(shown[0].i);
        input?.blur();
      }
    } else if (e.key === "Escape" && query) query = "";
    else return;
    e.preventDefault();
  }

  function wheel(e: WheelEvent) {
    if (!e.deltaY) return;
    e.preventDefault();
    strip.scrollLeft += e.deltaY;
  }
</script>

<div class="bar">
<div class="search">
  <input bind:this={input} bind:value={query} onkeydown={keydown} placeholder="Chercher une image" aria-label="Chercher une image du lot" spellcheck="false" autocomplete="off" />
  <span class="muted small" role="status">{query.trim() ? (shown.length ? `${shown.length} sur ${items.length}` : "Aucune image") : "Ctrl+F"}</span>
</div>
<nav class="strip" bind:this={strip} onwheel={wheel} aria-label="Images du lot">
  {#each shown as { it, i } (it.path)}
    {@const title = `${it.subDir ? `${it.subDir}\\` : ""}${fileName(it.path)} (${LABEL[it.status]}${it.status === "saved" && it.out ? ` : ${it.out.fileName}` : ""})`}
    <button
      class={it.status}
      class:current={i === index}
      aria-current={i === index}
      aria-label={title}
      {title}
      tabindex={i === index ? 0 : -1}
      onclick={() => onpick(i)}
    >
      <canvas width="112" height="112" use:thumbnail={convertFileSrc(it.path)}></canvas>
      {#if it.status !== "todo"}<span class="mark">{MARK[it.status]}</span>{/if}
    </button>
  {/each}
</nav>
</div>

<style>
  .bar { flex: none; display: flex; background: var(--panel); border-top: 1px solid var(--line); }
  .search { flex: none; width: 170px; padding: 8px 0 8px 12px; display: flex; flex-direction: column; justify-content: center; gap: 4px; }
  .strip { flex: 1; min-width: 0; min-height: 76px; display: flex; gap: 6px; overflow-x: auto; padding: 8px 12px; }
  button { position: relative; flex: none; width: 60px; height: 60px; padding: 0; overflow: hidden; background: var(--bg); }
  canvas { display: block; width: 100%; height: 100%; }
  .saved canvas, .skipped canvas { opacity: 0.45; }
  .current { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
  .current canvas { opacity: 1; }
  .mark {
    position: absolute; right: 3px; bottom: 3px; width: 16px; height: 16px; border-radius: 4px;
    display: grid; place-items: center; font-size: 11px; font-weight: 700; line-height: 1; color: #0b1020;
  }
  .saved .mark { background: var(--ok); }
  .skipped .mark { background: var(--muted); }
  .replace .mark { background: var(--warn); }
</style>
