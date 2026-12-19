<script lang="ts">
  import { onMount, tick } from "svelte";
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { open } from "@tauri-apps/plugin-dialog";
  import Cropper from "./lib/Cropper.svelte";
  import { fullSquare, scaleAround, type Crop, type Size } from "./lib/geometry";
  import { fileName, fileStem, slugify, stemOf, TEMP_PREFIX } from "./lib/names";

  const OUT_SIZE = 1024;
  const EXTENSIONS = ["jpg", "jpeg", "png", "webp", "bmp"];

  type Format = "auto" | "jpg" | "png";
  type Saved = { path: string; fileName: string; upscaled: boolean };
  type Item = {
    path: string;
    crop: Crop | null;
    name: string;
    temp: boolean;
    status: "todo" | "saved" | "skipped";
    out?: Saved;
  };

  let items = $state<Item[]>([]);
  let index = $state(0);
  let view = $state<"empty" | "crop" | "done">("empty");
  let outDir = $state<string | null>(null);
  let natural = $state<Size | null>(null);

  let format = $state<Format>((localStorage.getItem("format") as Format) ?? "auto");
  let circle = $state(localStorage.getItem("circle") === "1");
  let tempMode = $state(localStorage.getItem("temp") === "1");
  $effect(() => localStorage.setItem("format", format));
  $effect(() => localStorage.setItem("circle", circle ? "1" : "0"));
  $effect(() => localStorage.setItem("temp", tempMode ? "1" : "0"));

  let busy = $state(false);
  let error = $state<string | null>(null);
  let toast = $state<string | null>(null);
  let dragging = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);
  let trashedCount = $state(0);

  let item = $derived(items[index] as Item | undefined);
  let stem = $derived(item ? fileStem(item.name, item.temp) : "");
  let savedCount = $derived(items.filter((i) => i.status === "saved").length);
  let skippedCount = $derived(items.filter((i) => i.status === "skipped").length);

  function prepare(i: number) {
    const it = items[i];
    if (it && it.status === "todo" && !it.name) {
      it.temp = tempMode;
      it.name = tempMode ? "" : slugify(stemOf(it.path));
    }
  }

  async function go(i: number) {
    error = null;
    if (i >= items.length) {
      view = "done";
      return;
    }
    index = Math.max(0, i);
    natural = null;
    prepare(index);
    view = "crop";
    if (items[index].temp && !items[index].name) {
      await tick();
      nameInput?.focus();
    }
  }

  async function load(paths: string[]) {
    if (!paths.length) return;
    try {
      const batch = await invoke<{ files: string[]; outDir: string | null }>("expand_paths", { paths });
      if (!batch.files.length) {
        error = "Aucune image trouvée (formats acceptés : " + EXTENSIONS.join(", ") + ").";
        return;
      }
      items = batch.files.map((path) => ({ path, crop: null, name: "", temp: tempMode, status: "todo" }));
      trashedCount = 0;
      outDir = batch.outDir;
      await go(0);
    } catch (e) {
      error = String(e);
    }
  }

  async function openFiles() {
    const picked = await open({ multiple: true, filters: [{ name: "Images", extensions: EXTENSIONS }] });
    if (picked) await load(Array.isArray(picked) ? picked : [picked]);
  }

  async function openFolder() {
    const picked = await open({ directory: true });
    if (typeof picked === "string") await load([picked]);
  }

  async function changeOutDir() {
    const picked = await open({ directory: true, defaultPath: outDir ?? undefined });
    if (typeof picked === "string") outDir = picked;
  }

  function flash(text: string) {
    toast = text;
    setTimeout(() => toast === text && (toast = null), 1800);
  }

  async function save() {
    const it = item;
    if (!it || !it.crop || !natural || busy || !outDir) return;
    if (!stem) {
      error = it.temp ? "Écris une petite description de l'image." : "Donne un nom à l'image.";
      nameInput?.focus();
      return;
    }
    busy = true;
    error = null;
    try {
      const res = await invoke<Saved>("export_crop", {
        req: {
          source: it.path,
          x: it.crop.x,
          y: it.crop.y,
          size: it.crop.size,
          format,
          fileStem: stem,
          outDir,
          outSize: OUT_SIZE,
          previous: it.out?.path ?? null,
        },
      });
      it.status = "saved";
      it.out = res;
      flash(`Enregistrée : ${res.fileName}`);
      await go(index + 1);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function skip() {
    if (!item) return;
    if (item.status === "todo") item.status = "skipped";
    await go(index + 1);
  }

  async function remove() {
    const it = item;
    if (!it || busy) return;
    busy = true;
    error = null;
    try {
      await invoke("trash_file", { path: it.path });
      items.splice(index, 1);
      trashedCount++;
      flash(`Mise à la corbeille : ${fileName(it.path)}`);
      if (!items.length) view = "done";
      else await go(index);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function toggleTemp() {
    const it = item;
    if (!it) return;
    it.temp = !it.temp;
    tempMode = it.temp;
    const auto = slugify(stemOf(it.path));
    if (it.temp && it.name === auto) it.name = "";
    if (!it.temp && !it.name) it.name = auto;
    await tick();
    nameInput?.focus();
  }

  function zoom(factor: number) {
    if (item?.crop && natural) item.crop = scaleAround(item.crop, factor, natural);
  }

  function typing(t: EventTarget | null) {
    return t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement;
  }

  function keydown(e: KeyboardEvent) {
    if (view !== "crop") {
      if (view === "done" && e.key === "Escape" && items.length) go(Math.min(index, items.length - 1));
      return;
    }
    if (e.key === "Enter") {
      e.preventDefault();
      save();
      return;
    }
    if (e.key === "Escape") {
      e.preventDefault();
      if (typing(document.activeElement)) (document.activeElement as HTMLElement).blur();
      else view = "done";
      return;
    }
    if (typing(e.target) || e.ctrlKey || e.altKey || e.metaKey) return;
    const k = e.key.toLowerCase();
    if (e.key === "ArrowLeft") go(index - 1);
    else if (e.key === "ArrowRight" || k === "s") skip();
    else if (e.key === "Delete") remove();
    else if (e.key === "+" || e.key === "=") zoom(1 / 1.06);
    else if (e.key === "-") zoom(1.06);
    else if (k === "c") circle = !circle;
    else if (k === "t") toggleTemp();
    else if (k === "r" && natural && item) item.crop = fullSquare(natural);
    else if (k === "n") {
      nameInput?.focus();
      nameInput?.select();
    } else return;
    e.preventDefault();
  }

  onMount(() => {
    invoke<string[]>("startup_paths").then(load);
    const off = getCurrentWebview().onDragDropEvent((event) => {
      const p = event.payload;
      if (p.type === "enter") dragging = true;
      else if (p.type === "leave") dragging = false;
      else if (p.type === "drop") {
        dragging = false;
        load(p.paths);
      }
    });
    return () => {
      off.then((f) => f());
    };
  });

  // Preview: the crop scaled to a fixed box with CSS.
  const PREVIEW = 220;
  let pv = $derived(item?.crop && natural ? PREVIEW / item.crop.size : 0);
</script>

<svelte:window onkeydown={keydown} />

<main>
  <header>
    <h1>Rich Presence Cropper</h1>
    {#if items.length}
      <span class="count">
        {#if view === "crop"}Image {index + 1} / {items.length}{:else}{items.length} images{/if}
        <span class="muted">· {savedCount} enregistrée{savedCount > 1 ? "s" : ""}{skippedCount ? ` · ${skippedCount} passée${skippedCount > 1 ? "s" : ""}` : ""}</span>
      </span>
      <div class="progress"><span style:width="{(savedCount + skippedCount) / items.length * 100}%"></span></div>
    {/if}
    <div class="spacer"></div>
    <button onclick={openFiles}>Ouvrir des images</button>
    <button onclick={openFolder}>Ouvrir un dossier</button>
  </header>

  {#if error}
    <div class="error" role="alert">{error}<button class="link" onclick={() => (error = null)}>Fermer</button></div>
  {/if}

  {#if view === "empty"}
    <section class="empty">
      <div class="drop">
        <p class="big">Glisse une image ou un dossier ici</p>
        <p class="muted">ou</p>
        <div class="row">
          <button class="primary" onclick={openFiles}>Ouvrir des images</button>
          <button onclick={openFolder}>Ouvrir un dossier</button>
        </div>
        <p class="muted small">
          Chaque image est recadrée en carré puis exportée en {OUT_SIZE}×{OUT_SIZE} dans un dossier
          <code>output</code> à côté des images.
        </p>
      </div>
    </section>
  {:else if view === "crop" && item}
    <section class="work">
      {#key item.path}
        <Cropper src={convertFileSrc(item.path)} bind:crop={item.crop} bind:natural {circle} />
      {/key}

      <aside>
        <div class="source" title={item.path}>
          <span class="muted small">Source</span>
          <span class="file">{fileName(item.path)}</span>
          {#if natural}<span class="muted small">{natural.w} × {natural.h}</span>{/if}
          {#if item.status === "saved"}<span class="tag ok">déjà enregistrée : {item.out?.fileName}</span>{/if}
          {#if item.status === "skipped"}<span class="tag">passée</span>{/if}
        </div>

        <span class="muted small">Aperçu du résultat</span>
        <div class="preview" class:round={circle} style:width="{PREVIEW}px" style:height="{PREVIEW}px">
          {#if item.crop && natural}
            <img
              src={convertFileSrc(item.path)}
              alt="Aperçu"
              style:width="{natural.w * pv}px"
              style:left="{-item.crop.x * pv}px"
              style:top="{-item.crop.y * pv}px"
            />
          {/if}
        </div>
        {#if item.crop && item.crop.size < OUT_SIZE}
          <p class="warn small">
            Zone de {Math.round(item.crop.size)} px : elle sera agrandie à {OUT_SIZE} px, donc un peu moins nette.
          </p>
        {/if}

        <fieldset>
          <legend>Nom</legend>
          <div class="seg">
            <button class:on={!item.temp} onclick={() => item.temp && toggleTemp()}>Nom final</button>
            <button class:on={item.temp} onclick={() => !item.temp && toggleTemp()}>Description</button>
          </div>
          <input
            bind:this={nameInput}
            bind:value={item.name}
            placeholder={item.temp ? "ex. vaisseau rouge Drake vu de face" : "ex. anvl_carrack"}
            spellcheck="false"
          />
          <p class="muted small">
            {#if item.temp}
              Décris ce que c'est : le fichier commence par <code>{TEMP_PREFIX}</code> pour être renommé plus tard.
            {:else}
              Minuscules, sans accents, <code>_</code> à la place des espaces.
            {/if}
          </p>
          <p class="out small">
            → <code>{stem || "…"}.{format === "auto" ? "jpg/png" : format}</code>
          </p>
        </fieldset>

        <fieldset>
          <legend>Format</legend>
          <div class="seg">
            <button class:on={format === "auto"} onclick={() => (format = "auto")} title="PNG si l'image a de la transparence, sinon JPG">Auto</button>
            <button class:on={format === "jpg"} onclick={() => (format = "jpg")}>JPG</button>
            <button class:on={format === "png"} onclick={() => (format = "png")}>PNG</button>
          </div>
          <label class="inline"><input type="checkbox" bind:checked={circle} /> Guide rond (logos)</label>
        </fieldset>

        <div class="actions">
          <button onclick={() => go(index - 1)} disabled={index === 0}>← Précédente</button>
          <button onclick={skip}>Passer</button>
          <button class="primary" onclick={save} disabled={busy || !item.crop}>
            {index === items.length - 1 ? "Valider et terminer" : "Valider"} ⏎
          </button>
        </div>
        <div class="row-links">
          <button class="link danger" onclick={remove} disabled={busy} title="Met l'image source à la corbeille et passe à la suivante (Suppr)">Supprimer l'image</button>
          <button class="link" onclick={() => (view = "done")}>Terminer maintenant</button>
        </div>

        <div class="outdir small">
          <span class="muted">Sortie :</span>
          <span class="path" title={outDir}>{outDir}</span>
          <button class="link" onclick={changeOutDir}>Changer</button>
        </div>

        <dl class="keys small">
          <dt>Entrée</dt><dd>valider et passer à la suivante</dd>
          <dt>Molette, + −</dt><dd>agrandir ou réduire le cadre</dd>
          <dt>Glisser</dt><dd>déplacer, ou tirer un coin</dd>
          <dt>← / → ou S</dt><dd>précédente / passer</dd>
          <dt>Suppr</dt><dd>mettre la source à la corbeille</dd>
          <dt>N · T · C · R</dt><dd>nom · description · rond · tout le cadre</dd>
          <dt>Échap</dt><dd>terminer</dd>
        </dl>
      </aside>
    </section>
  {:else if view === "done"}
    <section class="done">
      <h2>Terminé</h2>
      <p>
        {savedCount} image{savedCount > 1 ? "s" : ""} enregistrée{savedCount > 1 ? "s" : ""}
        {#if skippedCount}· {skippedCount} passée{skippedCount > 1 ? "s" : ""}{/if}
        {#if trashedCount}· {trashedCount} mise{trashedCount > 1 ? "s" : ""} à la corbeille{/if}
        {#if items.length - savedCount - skippedCount}· {items.length - savedCount - skippedCount} pas encore vue{items.length - savedCount - skippedCount > 1 ? "s" : ""}{/if}
      </p>
      <p class="muted small">Dans <code>{outDir}</code></p>
      <ul class="list">
        {#each items as it, i (it.path)}
          {#if it.status === "saved" && it.out}
            <li>
              <button class="link" onclick={() => go(i)}>{it.out.fileName}</button>
              {#if it.out.fileName.startsWith(TEMP_PREFIX)}<span class="tag">à renommer</span>{/if}
              {#if it.out.upscaled}<span class="tag warn">agrandie</span>{/if}
              <span class="muted small">← {fileName(it.path)}</span>
            </li>
          {/if}
        {/each}
      </ul>
      <div class="row">
        {#if outDir}<button class="primary" onclick={() => invoke("open_folder", { path: outDir })}>Ouvrir le dossier output</button>{/if}
        <button onclick={() => go(Math.min(index, items.length - 1))}>Revenir aux images</button>
        <button onclick={openFolder}>Nouveau lot</button>
      </div>
    </section>
  {/if}

  {#if dragging}<div class="dropping">Lâche pour ouvrir</div>{/if}
  {#if toast}<div class="toast">{toast}</div>{/if}
</main>
