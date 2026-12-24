<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { fileName } from "./names";
  import type { Item } from "./progress";
  import { thumbnail } from "./thumbs";

  let { items, index, onpick }: { items: Item[]; index: number; onpick: (i: number) => void } = $props();

  const LABEL = { todo: "à faire", saved: "enregistrée", skipped: "passée", replace: "à remplacer" };
  const MARK = { todo: "", saved: "✓", skipped: "–", replace: "!" };
  let strip: HTMLElement;

  $effect(() => {
    void items.length;
    strip.children[index]?.scrollIntoView({ inline: "center", block: "nearest" });
  });

  function wheel(e: WheelEvent) {
    if (!e.deltaY) return;
    e.preventDefault();
    strip.scrollLeft += e.deltaY;
  }
</script>

<nav class="strip" bind:this={strip} onwheel={wheel} aria-label="Images du lot">
  {#each items as it, i (it.path)}
    {@const title = `${it.subDir ? `${it.subDir}\\` : ""}${fileName(it.path)} (${LABEL[it.status]})`}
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

<style>
  .strip {
    display: flex; gap: 6px; flex: none; overflow-x: auto; padding: 8px 12px;
    background: var(--panel); border-top: 1px solid var(--line);
  }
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
