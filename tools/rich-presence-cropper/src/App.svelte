<script lang="ts">
  import { onMount, tick } from "svelte";
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-dialog";
  import Cropper from "./lib/Cropper.svelte";
  import Picker from "./lib/Picker.svelte";
  import Strip from "./lib/Strip.svelte";
  import { fullSquare, scaleAround, type Size } from "./lib/geometry";
  import { fileName, fileStem, originalStem, slugify, stemOf, TEMP_PREFIX } from "./lib/names";
  import {
    foldersOf, forget, nextTodo, readProgress, remember, toItem, writeProgress,
    type Folder, type Item, type Saved, type Source,
  } from "./lib/progress";
  import { suggest, type Known } from "./lib/suggest";

  const OUT_SIZE = 1024;
  const EXTENSIONS = ["jpg", "jpeg", "png", "webp", "bmp"];

  type Format = "auto" | "jpg" | "png";
  type Batch = { files: Source[]; outDir: string | null };
  type Removed = { item: Item; index: number };

  let items = $state<Item[]>([]);
  let index = $state(0);
  let view = $state<"empty" | "pick" | "crop" | "done">("empty");
  /** Opened folder waiting for the choice of subfolders, and the view to go back to. */
  let pending = $state.raw<{ batch: Batch; folders: Folder[]; back: "empty" | "crop" | "done" } | null>(null);
  const progress = readProgress();
  let batchId = $state(0);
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
  /** Exports run one after the other in the background, while the next image is already on screen. */
  let queue: Promise<void> = Promise.resolve();
  let saving = $state(0);
  let saveError = $state<string | null>(null);
  let toast = $state.raw<{ text: string; undo: boolean } | null>(null);
  let dragging = $state(false);
  let nameInput = $state<HTMLInputElement | null>(null);
  let removed = $state<Removed[]>([]);

  /** Suggestions show while a name is being typed. */
  let typed = $state(false);
  /** The name of the image on screen was changed: the arrows then move in the text. */
  let edited = false;
  let nameFocused = $state(false);
  let picked = $state(-1);

  let item = $derived(items[index] as Item | undefined);
  let stem = $derived(item ? fileStem(item.name, item.temp) || originalStem(item.path) : "");
  let known = $derived(typed && nameFocused && item ? suggest(item.name).filter((k) => k.key !== item.name || item.temp) : []);
  let lastTodo = $derived(!items.some((it, i) => i !== index && it.status === "todo"));
  let savedCount = $derived(items.filter((i) => i.status === "saved").length);
  let skippedCount = $derived(items.filter((i) => i.status === "skipped").length);

  function prepare(i: number) {
    const it = items[i];
    if (it && it.status === "todo" && !it.name) {
      it.temp = tempMode;
      it.name = tempMode ? "" : slugify(stemOf(it.path));
    }
  }

  let shown = "";

  async function go(i: number) {
    error = null;
    typed = false;
    edited = false;
    picked = -1;
    if (i < 0 || i >= items.length) {
      view = "done";
      return;
    }
    const key = `${batchId}:${items[i].path}`;
    if (view === "crop" && shown === key) return;
    shown = key;
    index = i;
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
      const batch = await invoke<Batch>("expand_paths", { paths });
      if (!batch.files.length) {
        error = "Aucune image trouvée, sous-dossiers compris (formats acceptés : " + EXTENSIONS.join(", ") + ").";
        return;
      }
      error = null;
      const folders = foldersOf(progress, batch.files);
      if (folders.length > 1 || (batch.files.length > 1 && folders.some((f) => f.handled))) {
        pending = { batch, folders, back: view === "pick" ? (pending?.back ?? "empty") : view };
        view = "pick";
      } else await start(batch);
    } catch (e) {
      error = String(e);
    }
  }

  async function start(batch: Batch, subDirs?: string[]) {
    items = batch.files.filter((f) => !subDirs || subDirs.includes(f.subDir)).map((f) => toItem(progress, f, tempMode));
    removed = [];
    outDir = batch.outDir;
    pending = null;
    batchId++;
    await go(Math.max(0, nextTodo(items, 0)));
  }

  /** Forgets the earlier work on the chosen folders. The files already exported stay. */
  function reset(subDirs: string[]) {
    if (!pending) return;
    const { batch } = pending;
    forget(progress, batch.files.filter((f) => subDirs.includes(f.subDir)).map((f) => f.path));
    keep();
    start(batch, subDirs);
  }

  function cancelPick() {
    const back = pending?.back ?? "empty";
    pending = null;
    shown = "";
    natural = null;
    view = back;
  }

  function keep(it?: Item) {
    if (it) remember(progress, $state.snapshot(it) as Item);
    try {
      writeProgress(progress);
    } catch (e) {
      error = `La progression n'a pas pu être enregistrée : ${e}`;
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

  function flash(text: string, undo = false) {
    const mine = { text, undo };
    toast = mine;
    setTimeout(() => toast === mine && (toast = null), undo ? 6000 : 1800);
  }

  async function save() {
    const it = item;
    if (!it || !it.crop || !natural || busy || !outDir) return;
    // Left empty: the original name is kept.
    if (!fileStem(it.name, it.temp)) {
      it.temp = false;
      it.name = originalStem(it.path);
    }
    const { x, y, size } = it.crop;
    const req = { source: it.path, x, y, size, format, fileStem: fileStem(it.name, it.temp), outDir, subDir: it.subDir, outSize: OUT_SIZE };
    it.status = "saved";
    saving++;
    queue = queue.then(() => write(it, req)).finally(() => saving--);
    await go(nextTodo(items, index + 1));
  }

  async function write(it: Item, req: object) {
    try {
      const res = await invoke<Saved>("export_crop", { req: { ...req, previous: it.out?.path || null } });
      for (const other of items) if (other !== it && other.out?.path === res.path) other.out.path = "";
      it.out = res;
      flash(`Enregistrée : ${res.fileName}`);
      keep(it);
    } catch (e) {
      it.status = "todo";
      saveError = `${fileName(it.path)} n'a pas été enregistrée, elle reste à faire. ${e}`;
    }
  }

  async function skip() {
    const it = item;
    if (!it) return;
    if (it.status !== "todo") return go(index + 1);
    it.status = "skipped";
    await go(nextTodo(items, index + 1));
    keep(it);
  }

  async function remove() {
    const it = item;
    if (!it || busy) return;
    busy = true;
    error = null;
    try {
      await queue; // The export may still be reading this image.
      await invoke("trash_file", { path: it.path });
      items.splice(index, 1);
      removed.push({ item: it, index });
      flash(`Mise à la corbeille : ${fileName(it.path)}`, true);
      await go(it.status === "todo" ? nextTodo(items, index) : index);
      forget(progress, [it.path]);
      keep();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function undoRemove() {
    const last = removed[removed.length - 1];
    if (!last || busy) return;
    busy = true;
    error = null;
    try {
      await invoke("restore_file", { path: last.item.path });
      removed.pop();
      items.splice(last.index, 0, last.item);
      flash(`Image récupérée : ${fileName(last.item.path)}`);
      await go(last.index);
      if (last.item.status !== "todo") keep(last.item);
    } catch (e) {
      error = `Récupération impossible : ${e}`;
    } finally {
      busy = false;
    }
  }

  function useName(k: Known) {
    if (!item) return;
    item.name = k.key;
    item.temp = false;
    typed = false;
    picked = -1;
  }

  /** Keys of the suggestion list; true when the key was used. */
  function suggestKey(key: string): boolean {
    if (!known.length) return false;
    if (key === "ArrowDown") picked = (picked + 1) % known.length;
    else if (key === "ArrowUp") picked = picked <= 0 ? known.length - 1 : picked - 1;
    else if (key === "Escape") typed = false;
    else if (key === "Enter" && picked >= 0) useName(known[picked]);
    else return false;
    return true;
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
    if (e.defaultPrevented) return;
    // A key held down must not save or delete one image after the other.
    if (e.repeat && view === "crop" && (e.key === "Enter" || (e.key === "Delete" && !typing(e.target)))) {
      e.preventDefault();
      return;
    }
    const editing = e.target instanceof HTMLInputElement && e.target.value !== "";
    if (e.ctrlKey && e.key.toLowerCase() === "z" && view !== "pick" && removed.length && !editing) {
      e.preventDefault();
      undoRemove();
      return;
    }
    if (view !== "crop") {
      if (view === "done" && e.key === "Escape" && items.length) go(Math.min(index, items.length - 1));
      return;
    }
    if (e.target === nameInput && suggestKey(e.key)) {
      e.preventDefault();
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
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    const arrow = (e.key === "ArrowLeft" || e.key === "ArrowRight") && !e.shiftKey;
    const freeName = e.target === nameInput && (!edited || !nameInput?.value);
    if (typing(e.target) && !(arrow && freeName)) return;
    const k = e.key.toLowerCase();
    if (e.key === "ArrowLeft") go(Math.max(0, index - 1));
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

  // The next image is loaded ahead, so it shows at once.
  let nextPath = $derived(items[nextTodo(items, index + 1)]?.path);
  let ahead: HTMLImageElement | null = null;
  $effect(() => {
    if (view !== "crop" || !nextPath) return;
    ahead = new Image();
    ahead.src = convertFileSrc(nextPath);
    ahead.decode().catch(() => {});
  });

  onMount(() => {
    // Closing waits for the exports still running.
    const closing = getCurrentWindow().onCloseRequested(async () => {
      await queue;
    });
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
      closing.then((f) => f());
    };
  });

  // Preview: the crop scaled to a fixed box with CSS.
  const PREVIEW = 150;
  let pv = $derived(item?.crop && natural ? PREVIEW / item.crop.size : 0);
</script>

<svelte:window onkeydown={keydown} />

<main>
  <header>
    <h1>Rich Presence Cropper</h1>
    {#if items.length && view !== "pick"}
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

  {#if saveError}
    <div class="error" role="alert">{saveError}<button class="link" onclick={() => (saveError = null)}>Fermer</button></div>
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
          <code>output</code> à côté des images. Les sous-dossiers sont inclus, et repris dans <code>output</code>.
        </p>
      </div>
    </section>
  {:else if view === "pick" && pending}
    {#key pending.batch}
      <Picker folders={pending.folders} onstart={(dirs) => pending && start(pending.batch, dirs)} onreset={reset} oncancel={cancelPick} />
    {/key}
  {:else if view === "crop" && item}
    <section class="work">
      <div class="canvas">
        {#key `${batchId}:${item.path}`}
          <Cropper src={convertFileSrc(item.path)} bind:crop={item.crop} bind:natural {circle} />
        {/key}
        {#if items.length > 1}<Strip {items} {index} onpick={go} />{/if}
      </div>

      <aside>
        <div class="source" title={item.path}>
          <span class="muted small">Source</span>
          <span class="file">{fileName(item.path)}</span>
          {#if item.subDir}<span class="muted small">Dossier : {item.subDir}</span>{/if}
          {#if natural}<span class="muted small">{natural.w} × {natural.h}</span>{/if}
          {#if item.status === "saved"}<span class="tag ok">{item.out ? `déjà enregistrée : ${item.out.fileName}` : "enregistrement en cours"}</span>{/if}
          {#if item.status === "skipped"}<span class="tag">passée</span>{/if}
        </div>

        <div class="previews">
          <figure>
            <figcaption class="muted small">Image d'origine</figcaption>
            <div class="preview whole" style:width="{PREVIEW}px" style:height="{PREVIEW}px">
              <img src={convertFileSrc(item.path)} alt="Origine" />
            </div>
          </figure>
          <figure>
            <figcaption class="muted small">Résultat</figcaption>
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
          </figure>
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
          <div class="name">
            <input
              bind:this={nameInput}
              bind:value={item.name}
              oninput={() => { typed = true; edited = true; picked = -1; }}
              onfocus={() => (nameFocused = true)}
              onblur={() => (nameFocused = false)}
              placeholder={item.temp ? "ex. vaisseau rouge Drake vu de face" : originalStem(item.path)}
              spellcheck="false"
              autocomplete="off"
              aria-label="Nom de l'image"
              role="combobox"
              aria-expanded={known.length > 0}
              aria-controls="known-names"
              aria-activedescendant={picked >= 0 ? `known-${picked}` : undefined}
            />
            {#if known.length}
              <div class="known" id="known-names" role="listbox" aria-label="Noms connus">
                {#each known as k, i (k.kind + k.key)}
                  <div class="option" class:on={i === picked} id="known-{i}" role="option" tabindex="-1" aria-selected={i === picked}
                    onpointerdown={(e) => { e.preventDefault(); useName(k); }}>
                    <span>{k.key}</span>
                    <span class="muted small">{k.label || k.kind}{k.hasImage ? " · a déjà une image" : ""}</span>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
          <p class="muted small">
            {#if item.temp}
              Décris ce que c'est : le fichier commence par <code>{TEMP_PREFIX}</code> pour être renommé plus tard. Vide : le nom d'origine est gardé.
            {:else}
              Minuscules, sans accents, <code>_</code> à la place des espaces. Vide : le nom d'origine est gardé.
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
            {lastTodo ? "Valider et terminer" : "Valider"} ⏎
          </button>
        </div>
        <div class="row-links">
          <button class="link danger" onclick={remove} disabled={busy} title="Met l'image source à la corbeille et passe à la suivante (Suppr)">Supprimer l'image</button>
          <button class="link" onclick={() => (view = "done")}>Terminer maintenant</button>
        </div>

        <div class="outdir small">
          <span class="muted">Sortie :</span>
          <span class="path" title={outDir}>{outDir}{item.subDir ? `\\${item.subDir}` : ""}</span>
          <button class="link" onclick={changeOutDir}>Changer</button>
        </div>

        <dl class="keys small">
          <dt>Entrée</dt><dd>valider et passer à la suivante</dd>
          <dt>Molette, + −</dt><dd>agrandir ou réduire le cadre</dd>
          <dt>Glisser</dt><dd>déplacer, ou tirer un coin</dd>
          <dt>← / → ou S</dt><dd>précédente / passer</dd>
          <dt>Suppr</dt><dd>mettre la source à la corbeille</dd>
          <dt>Ctrl+Z</dt><dd>récupérer la dernière supprimée</dd>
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
        {#if removed.length}· {removed.length} mise{removed.length > 1 ? "s" : ""} à la corbeille{/if}
        {#if items.length - savedCount - skippedCount}· {items.length - savedCount - skippedCount} pas encore vue{items.length - savedCount - skippedCount > 1 ? "s" : ""}{/if}
      </p>
      {#if saving}<p class="muted" role="status">Enregistrement en cours, encore {saving} image{saving > 1 ? "s" : ""}.</p>{/if}
      <p class="muted small">Dans <code>{outDir}</code></p>
      <ul class="list">
        {#each items as it, i (it.path)}
          {#if it.status === "saved" && it.out}
            <li>
              <button class="link" onclick={() => go(i)}>{it.out.fileName}</button>
              {#if it.out.fileName.startsWith(TEMP_PREFIX)}<span class="tag">à renommer</span>{/if}
              {#if it.out.upscaled}<span class="tag warn">agrandie</span>{/if}
              <span class="muted small">← {it.subDir ? `${it.subDir}\\` : ""}{fileName(it.path)}</span>
            </li>
          {/if}
        {/each}
      </ul>
      <div class="row">
        {#if outDir}<button class="primary" onclick={() => invoke("open_folder", { path: outDir })}>Ouvrir le dossier output</button>{/if}
        {#if items.length}<button onclick={() => go(Math.min(index, items.length - 1))}>Revenir aux images</button>{/if}
        {#if removed.length}<button onclick={undoRemove} disabled={busy}>Récupérer la dernière supprimée</button>{/if}
        <button onclick={openFolder}>Nouveau lot</button>
      </div>
    </section>
  {/if}

  {#if dragging}<div class="dropping">Lâche pour ouvrir</div>{/if}
  {#if toast}
    <div class="toast" role="status">
      {toast.text}
      {#if toast.undo && removed.length}<button class="link" onclick={undoRemove}>Annuler</button>{/if}
    </div>
  {/if}
</main>
