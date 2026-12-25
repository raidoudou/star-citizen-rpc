<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { fileName, fileStem, originalStem } from "./names";
  import { isExtra, type Marked } from "./progress";
  import { thumbnail } from "./thumbs";

  let { marked, onreplace, onunmark }: {
    marked: Marked[];
    onreplace: (m: Marked) => void;
    onunmark: (m: Marked) => void;
  } = $props();
</script>

<section class="replace">
  <h2>{marked.length} image{marked.length > 1 ? "s" : ""} à remplacer</h2>
  <p class="muted">Choisis une nouvelle image : le nom est repris, et l'ancienne version est remplacée dans <code>output</code>.</p>
  <ul>
    {#each marked as m (m.path)}
      <li>
        <canvas width="112" height="112" use:thumbnail={convertFileSrc(m.path)}></canvas>
        <div class="what">
          <span class="stem">{fileStem(m.name, m.temp) || originalStem(m.path)}</span>
          {#if isExtra(m)}<span class="small">Image supplémentaire{m.out?.fileName ? ` : ${m.out.fileName}` : ""}</span>{/if}
          {#if m.links.length}<span class="small">Aussi pour : {m.links.join(", ")}</span>{/if}
          <span class="muted small" title={m.path}>{m.subDir ? `${m.subDir}\\` : ""}{fileName(m.path)}</span>
        </div>
        <button class="link" onclick={() => onunmark(m)} title="La retirer de cette liste">Garder l'actuelle</button>
        <button onclick={() => onreplace(m)}>Choisir une image</button>
      </li>
    {/each}
  </ul>
</section>

<style>
  .replace { display: flex; flex-direction: column; gap: 10px; width: min(720px, 100%); }
  h2 { margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: 8px; }
  li { display: flex; align-items: center; gap: 14px; padding: 10px 12px; }
  li + li { border-top: 1px solid var(--line); }
  canvas { flex: none; width: 56px; height: 56px; border-radius: 6px; background: var(--panel-2); }
  .what { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px; overflow-wrap: anywhere; }
  .stem { font-weight: 600; }
  li button { flex: none; }
</style>