<script lang="ts">
  import { slugify } from "./names";
  import { KNOWN, suggest } from "./suggest";

  let {
    links = $bindable(),
    text = $bindable(),
    input = $bindable(),
    main,
  }: { links: string[]; text: string; input: HTMLInputElement | null; main: string } = $props();

  let focused = $state(false);
  let closed = $state(false);
  let picked = $state(0);
  let free = $derived(KNOWN.filter((k) => k.key !== main && !links.includes(k.key)));
  let known = $derived(focused && !closed ? suggest(text, free) : []);

  function add(key: string) {
    if (key && key !== main && !links.includes(key)) links.push(key);
  }

  function keydown(e: KeyboardEvent) {
    if (e.key === "Enter" && text.trim()) {
      if (e.repeat) return;
      add(known[picked]?.key ?? slugify(text));
      text = "";
    } else if (e.key === "Escape" && text) text = "";
    else if (e.key === "Backspace" && !text && links.length) links.pop();
    else if (e.key === "ArrowDown" && known.length) picked = (picked + 1) % known.length;
    else if (e.key === "ArrowUp" && known.length) picked = (picked || known.length) - 1;
    else return;
    e.preventDefault();
  }
</script>

<div class="links">
  <span class="muted small" id="links-label">Même image aussi pour</span>
  {#if links.length}
    <ul>
      {#each links as link (link)}
        <li>
          <span>{link}</span>
          <button aria-label="Retirer {link}" title="Retirer" onclick={() => (links = links.filter((l) => l !== link))}>×</button>
        </li>
      {/each}
    </ul>
  {/if}
  <div class="name">
    <input
      bind:this={input}
      bind:value={text}
      oninput={() => { picked = 0; closed = false; }}
      onfocus={() => { focused = true; closed = false; }}
      onblur={() => (focused = false)}
      onkeydown={keydown}
      placeholder="ajouter un vaisseau"
      spellcheck="false"
      autocomplete="off"
      aria-labelledby="links-label"
      role="combobox"
      aria-expanded={known.length > 0}
      aria-controls="known-links"
      aria-activedescendant={known.length ? `link-${picked}` : undefined}
    />
    {#if known.length}
      <div class="known" id="known-links" role="listbox" aria-label="Noms connus">
        {#each known as k, i (k.kind + k.key)}
          <!-- A click keeps the list open, to add several variants in a row. -->
          <div class="option" class:on={i === picked} id="link-{i}" role="option" tabindex="-1" aria-selected={i === picked}
            onpointerdown={(e) => { e.preventDefault(); add(k.key); picked = 0; if (!suggest(text, free).length) text = ""; }}>
            <span>{k.key}</span>
            <span class="muted small">{k.label || k.kind}{k.hasImage ? " · a déjà une image" : ""}</span>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>

<style>
  .links { display: flex; flex-direction: column; gap: 6px; }
  ul { list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 4px; }
  li {
    display: flex; align-items: center; gap: 2px; max-width: 100%; padding-left: 8px;
    background: var(--panel-2); border: 1px solid var(--line); border-radius: 5px;
  }
  li span { overflow-wrap: anywhere; }
  li button { flex: none; width: 24px; height: 24px; padding: 0; border: 0; background: none; color: var(--muted); }
  li button:hover, li button:focus-visible { color: var(--text); }
</style>