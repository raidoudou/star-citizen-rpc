<script lang="ts">
  import { onMount, tick } from "svelte";
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { open } from "@tauri-apps/plugin-dialog";
  import Cropper from "./lib/Cropper.svelte";
  import Links from "./lib/Links.svelte";
  import PickShip from "./lib/PickShip.svelte";
  import Picker from "./lib/Picker.svelte";
  import Strip from "./lib/Strip.svelte";
  import ToReplace from "./lib/ToReplace.svelte";
  import { fullSquare, scaleAround, type Size } from "./lib/geometry";
  import { baseOf, extraOf, fileName, fileStem, originalStem, slugify, stemOf, TEMP_PREFIX } from "./lib/names";
  import {
    copiesOf, disown, extrasIn, followers, foldersOf, forget, isExtra, markedIn, nextTodo, outFiles, readProgress, remember, replacement, settle, share, shipsIn, toItem, unmark, writeProgress,
    type Folder, type Item, type Marked, type Saved, type Ship, type ShipLinks, type Source,
  } from "./lib/progress";
  import { EXTRA_KEYS, imagesNote, isShip, suggest, type Known } from "./lib/suggest";

  const OUT_SIZE = 1024;
  const EXTENSIONS = ["jpg", "jpeg", "png", "webp", "bmp"];

  type Format = "auto" | "jpg" | "png";
  type Batch = { files: Source[]; outDir: string | null };
  type ShipFiles = { output: string[]; app: string[] };
  type Removed = { item: Item; index: number };

  let items = $state<Item[]>([]);
  let index = $state(0);
  let view = $state<"empty" | "pick" | "crop" | "done" | "replace">("empty");
  /** Opened folder waiting for the choice of subfolders, and the view to go back to. */
  let pending = $state.raw<{ batch: Batch; folders: Folder[]; back: "empty" | "crop" | "done" | "replace" } | null>(null);
  const progress = readProgress();
  /** The images waiting for a better one, all folders together. */
  let marked = $state.raw(markedIn(progress));
  let beforeReplace: "empty" | "crop" | "done" = "empty";
  let batchId = $state(0);
  let outDir = $state<string | null>(null);
  let natural = $state<Size | null>(null);

  let format = $state<Format>((localStorage.getItem("format") as Format) ?? "auto");
  let circle = $state(localStorage.getItem("circle") === "1");
  let tempMode = $state(localStorage.getItem("temp") === "1");
  /** Send each original to the recycle bin once its crop is saved. */
  let tidy = $state(localStorage.getItem("tidy") !== "0");
  $effect(() => localStorage.setItem("tidy", tidy ? "1" : "0"));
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

  let linkText = $state("");
  let linkInput = $state<HTMLInputElement | null>(null);
  let searchInput = $state<HTMLInputElement | null>(null);
  /** The ships to choose from, while the name on screen is being linked to one. */
  let choices = $state.raw<Ship[] | null>(null);
  let shipLinks = $state<ShipLinks>(JSON.parse(localStorage.getItem("shipLinks") ?? "{}"));

  let item = $derived(items[index] as Item | undefined);
  let stem = $derived(item ? fileStem(item.name, item.temp) || originalStem(item.path) : "");
  let known = $derived(typed && nameFocused && item ? suggest(item.name).filter((k) => k.key !== item.name || item.temp) : []);
  /** The names linked to the one on screen: they get this image too. */
  let linked = $derived(item && !item.temp ? followers(shipLinks, stem) : []);
  let lastTodo = $derived(!items.some((it, i) => i !== index && it.status === "todo"));
  let savedCount = $derived(items.filter((i) => i.status === "saved").length);
  let skippedCount = $derived(items.filter((i) => i.status === "skipped").length);
  let markedCount = $derived(items.filter((i) => i.status === "replace").length);
  let leftCount = $derived(items.length - savedCount - skippedCount - markedCount);

  function prepare(i: number) {
    const it = items[i];
    if (it && it.status === "todo" && !it.name) {
      it.temp = tempMode;
      it.name = tempMode ? "" : slugify(stemOf(it.path));
    }
  }

  let shown = "";
  /** The image on screen, or the last one that was. */
  let current: Item | null = null;
  /** Originals in the recycle bin, or about to go there. */
  let gone = $state<Record<string, boolean>>({});
  /** Images saved since the app opened: only their originals are cleaned up by themselves. */
  const validated = new Set<string>();
  let originals = $derived(items.filter((it) => it.status === "saved" && it.out && !gone[it.path]));
  let turn = 0;

  /** Runs after the exports already waiting. */
  function discard(it: Item) {
    gone[it.path] = true;
    queue = queue.then(async () => {
      if (it.status === "saved" && it.out) {
        try {
          await invoke("trash_file", { path: it.path });
          return;
        } catch (e) {
          saveError = `L'original de ${fileName(it.path)} n'a pas pu être mis à la corbeille. ${e}`;
        }
      }
      gone[it.path] = false;
    });
  }

  function leave() {
    const it = current;
    current = null;
    if (it && tidy && it.status === "saved" && validated.has(it.path) && !gone[it.path]) discard(it);
  }

  /** Takes an original back from the recycle bin, to show its image again. */
  async function bringBack(it: Item): Promise<boolean> {
    await queue;
    if (!gone[it.path]) return true;
    try {
      await invoke("restore_file", { path: it.path });
      gone[it.path] = false;
      return true;
    } catch (e) {
      error = `L'original de ${fileName(it.path)} n'est plus disponible. ${e}`;
      return false;
    }
  }

  async function go(i: number) {
    const mine = ++turn;
    error = null;
    if (i < 0 || i >= items.length) {
      leave();
      view = "done";
      return;
    }
    const key = `${batchId}:${items[i].path}`;
    if (view === "crop" && shown === key) return;
    const target = items[i];
    if (gone[target.path]) {
      const back = await bringBack(target);
      if (mine !== turn) return;
      if (!back) {
        // The image on screen may be the one that was just saved or removed.
        if (!current || current.status !== "todo") view = "done";
        return;
      }
      i = items.indexOf(target);
    }
    if (current !== target) leave();
    current = target;
    typed = false;
    edited = false;
    picked = -1;
    linkText = "";
    linkInput?.blur(); // So the shortcuts work on the next image.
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

  function start(batch: Batch, subDirs?: string[]) {
    const files = batch.files.filter((f) => !subDirs || subDirs.includes(f.subDir));
    return begin(batch, files.map((f) => toItem(progress, f, tempMode)));
  }

  async function begin(batch: Batch, list: Item[]) {
    leave();
    choices = null;
    items = list;
    for (const it of list) gone[it.path] = false;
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

  function openReplace() {
    if (view === "empty" || view === "crop" || view === "done") beforeReplace = view;
    pending = null;
    view = "replace";
  }

  function closeReplace() {
    shown = "";
    natural = null;
    view = beforeReplace;
  }

  /** Crops a new image under the names of a marked one. */
  async function replace(m: Marked) {
    const path = await open({ multiple: false, filters: [{ name: "Images", extensions: EXTENSIONS }] });
    if (typeof path !== "string") return;
    try {
      const { files } = await invoke<Batch>("expand_paths", { paths: [path] });
      if (!files.length) return void (error = "Ce fichier n'est pas une image acceptée.");
      const source = { ...files[0], subDir: m.subDir };
      await begin({ files: [source], outDir: m.outDir }, [replacement(source, m)]);
    } catch (e) {
      error = String(e);
    }
  }

  function unmarkOne(m: Marked) {
    unmark(progress, m.path);
    for (const it of items) if (it.path === m.path && it.status === "replace") it.status = it.out ? "saved" : "todo";
    keep();
    if (!marked.length && view === "replace") closeReplace();
  }

  /** Marks the image on screen as "to replace" and goes on, or takes the mark off. */
  async function toggleMark() {
    const it = item;
    if (!it || busy) return;
    if (it.status === "replace") {
      const m = marked.find((x) => x.path === it.path);
      if (m) unmarkOne(m);
      return;
    }
    if (!fileStem(it.name, it.temp)) {
      it.temp = false;
      it.name = originalStem(it.path);
    }
    it.status = "replace";
    keep(it);
    flash(`À remplacer : ${fileStem(it.name, it.temp)}`);
    await go(nextTodo(items, index + 1));
  }

  function keep(it?: Item) {
    if (it) remember(progress, $state.snapshot(it) as Item, outDir ?? "");
    marked = markedIn(progress);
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

  async function copyOutDir() {
    if (!outDir) return;
    try {
      await navigator.clipboard.writeText(outDir);
      flash("Chemin du dossier output copié");
    } catch (e) {
      error = `Le chemin n'a pas pu être copié. ${e}`;
    }
  }

  /** Checks the names of the image on screen before it is saved. */
  function namesReady(it: Item): boolean {
    if (linkText.trim()) {
      error = `« ${linkText.trim()} » n'est pas encore ajouté : Entrée dans ce champ pour l'ajouter, Échap pour le vider.`;
      linkInput?.focus();
      return false;
    }
    // Left empty: the original name is kept.
    if (!fileStem(it.name, it.temp)) {
      it.temp = false;
      it.name = originalStem(it.path);
    }
    return true;
  }

  /** The files an image replaces when saved: its own earlier ones, or those of the image it takes the place of. */
  function previousOf(it: Item): string[] {
    // An extra image of its own is added to the ones taken from a linked ship.
    const own = isExtra(it) && it.out?.shared ? [] : outFiles(it.out);
    return [...own, ...(it.replaces?.files ?? [])];
  }

  /** How the names of an image become files: as its main image, or as an extra one with the next free number. */
  function naming(it: Item, dir: string) {
    const extra = isExtra(it);
    // Numbers used by the RPC or by other images stay taken, even once `output` is emptied.
    return { extra, taken: extra ? [...EXTRA_KEYS, ...extrasIn(progress, dir, it.subDir, it.path)] : [] };
  }

  function toggleExtra() {
    if (item && !item.temp) item.extra = !item.extra;
  }

  /** The numbers the image on screen and its other names would get as extra images. */
  let numbers = $state.raw<number[] | null>(null);
  $effect(() => {
    const it = item;
    void saving; // An image saved just before may have taken a number.
    if (view !== "crop" || !it || !isExtra(it) || !outDir || !stem) return void (numbers = null);
    const req = { stems: [stem, ...it.links], outDir, subDir: it.subDir, taken: naming(it, outDir).taken, previous: previousOf(it) };
    let stale = false;
    invoke<number[]>("extra_numbers", { req }).then((n) => !stale && (numbers = n), () => !stale && (numbers = null));
    return () => void (stale = true);
  });

  async function save() {
    const it = item;
    if (!it || !it.crop || !natural || busy || !outDir || !namesReady(it)) return;
    const { x, y, size } = it.crop;
    const main = fileStem(it.name, it.temp);
    if (!it.temp) {
      // A main image of its own: this name no longer takes the ones of another ship.
      if (!isExtra(it) && shipLinks[main]) {
        delete shipLinks[main];
        keepLinks();
      }
      it.links = [...new Set([...it.links, ...followers(shipLinks, main)])].filter((l) => l !== main);
    }
    const req = {
      source: it.path, x, y, size, format, fileStem: fileStem(it.name, it.temp), links: [...it.links],
      outDir, subDir: it.subDir, outSize: OUT_SIZE, ...naming(it, outDir),
    };
    await finish(it, () => write(it, "export_crop", req));
  }

  /** Opens the choice of the ship whose images the name on screen takes. */
  async function chooseShip() {
    const it = item;
    if (!it || busy || choices || !namesReady(it)) return;
    if (it.temp) return void (error = "Donne d'abord un nom final à cette image : une description ne peut pas être liée à un vaisseau.");
    await queue; // The images just saved are in the list too.
    const names = [fileStem(it.name, false), ...it.links];
    try {
      const files = await invoke<ShipFiles>("ship_images", { outDir, subDir: it.subDir });
      const ships = shipsIn(progress, files, names[0]).filter((s) => isShip(s.name) && !names.includes(s.name));
      if (view === "crop" && item === it) choices = ships;
    } catch (e) {
      error = String(e);
    }
  }

  /** Gives every image of a ship to the names of the image on screen, and the next ones too. */
  async function useShip(ship: Ship) {
    const it = item;
    choices = null;
    if (!it || !outDir) return;
    const dir = outDir;
    const names = [fileStem(it.name, false), ...it.links];
    it.extra = undefined;
    for (const name of names) shipLinks[name] = ship.name;
    keepLinks();
    await finish(it, () => copyShip(it, ship, names, dir));
  }

  async function copyShip(it: Item, ship: Ship, names: string[], dir: string) {
    let previous = previousOf(it);
    const copies: Saved[] = [];
    // One file list for the image on screen, whatever the number of images.
    const all = (): Saved => {
      const [first, ...rest] = copies.flatMap((c) => [{ path: c.path, fileName: c.fileName }, ...(c.links ?? [])]);
      return { ...first, links: rest, upscaled: copies.some((c) => c.upscaled), shared: ship.name };
    };
    try {
      release(it, previous);
      for (const from of ship.images) {
        const extra = extraOf(from.name) > 0;
        // Copied for an earlier link: those files are used again, unless `output` was emptied since.
        const had = copiesOf(progress, from, names);
        const there = await invoke<boolean[]>("files_exist", { paths: had.map((f) => f.path) });
        release(it, had.filter((_, i) => !there[i]).map((f) => f.path));
        const kept = had.filter((_, i) => there[i]);
        if (kept.length) copies.push({ ...kept[0], links: kept.slice(1), upscaled: from.upscaled, shared: ship.name });
        const missing = names.filter((n) => !kept.some((f) => baseOf(stemOf(f.path)) === n));
        if (!missing.length) continue;
        if (!extra) {
          // The main image these names had, whatever it was made from, makes way for the one of the ship.
          const { output } = await invoke<ShipFiles>("ship_images", { outDir: dir, subDir: it.subDir });
          const mains = output.filter((p) => missing.includes(stemOf(p)));
          release(it, mains);
          previous = [...previous, ...mains];
        }
        const req = {
          image: from.path, fileStem: missing[0], links: missing.slice(1), outDir: dir, subDir: it.subDir, previous,
          extra, taken: extra ? [...EXTRA_KEYS, ...extrasIn(progress, dir, it.subDir, it.path)] : [],
        };
        const res = await invoke<Saved>("copy_image", { req });
        previous = [];
        copies.push(res);
        share(progress, items, from, res, missing);
      }      it.out = all();
      if (it.replaces && it.replaces.path !== it.path) settle(progress, it.replaces.path);
      it.replaces = undefined;
      flash(`${names.join(", ")} : ${copies.length} image${copies.length > 1 ? "s" : ""} de ${ship.name}`);
      keep(it);
    } catch (e) {
      if (copies.length) it.out = all(); // Trying again replaces the copies already made.
      if (it.status === "saved") it.status = "todo";
      saveError = `Les images de ${ship.name} n'ont pas toutes été copiées pour ${names[0]}, l'image reste à faire. ${e}`;
      keep();
    }
  }

  /** These files are about to go: the images they were made from stop keeping them up to date. */
  function release(it: Item, files: string[]) {
    for (const owner of [...Object.values(progress), ...items]) if (owner !== it) disown(owner, files);
  }

  function keepLinks() {
    localStorage.setItem("shipLinks", JSON.stringify(shipLinks));
  }

  /** The files already saved stay; the next images of the ship are no longer copied. */
  function unlink(name: string) {
    delete shipLinks[name];
    if (item) item.links = item.links.filter((l) => l !== name);
    keepLinks();
  }
  /** Goes on to the next image while this one is saved. */
  async function finish(it: Item, task: () => Promise<void>) {
    it.status = "saved";
    validated.add(it.path);
    saving++;
    queue = queue.then(task).finally(() => saving--);
    await go(nextTodo(items, index + 1));
  }

  async function write(it: Item, command: "export_crop", req: object) {
    try {
      const previous = previousOf(it);
      const res = await invoke<Saved>(command, { req: { ...req, previous } });
      release(it, previous);
      for (const other of items) if (other !== it) disown(other, outFiles(res));
      it.out = res;
      if (it.replaces && it.replaces.path !== it.path) settle(progress, it.replaces.path);
      it.replaces = undefined;
      const more = res.links?.length ?? 0;
      flash(`Enregistrée : ${res.fileName}${more ? ` et ${more} autre${more > 1 ? "s" : ""} nom${more > 1 ? "s" : ""}` : ""}`);
      keep(it);
    } catch (e) {
      if (it.status === "saved") it.status = "todo";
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
      current = null;
      removed.push({ item: it, index });
      flash(`Mise à la corbeille : ${fileName(it.path)}`, true);
      await go(it.status === "todo" ? nextTodo(items, index) : index);
      // A marked image stays on the list: a new one is still to be found.
      if (it.status !== "replace") forget(progress, [it.path]);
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
      if (last.item.status !== "todo" && last.item.status !== "replace") keep(last.item);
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
    if (choices) return;
    if (e.ctrlKey && e.key.toLowerCase() === "f" && view === "crop" && searchInput) {
      e.preventDefault();
      searchInput.focus();
      searchInput.select();
      return;
    }
    if (view !== "crop") {
      if (view === "replace" && e.key === "Escape") closeReplace();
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
    else if (k === "m") toggleMark();
    else if (k === "l") linkInput?.focus();
    else if (k === "i") chooseShip();
    else if (k === "e") toggleExtra();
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
    {#if items.length && view !== "pick" && view !== "replace"}
      <span class="count">
        {#if view === "crop"}Image {index + 1} / {items.length}{:else}{items.length} images{/if}
        <span class="muted">· {savedCount} enregistrée{savedCount > 1 ? "s" : ""}{skippedCount ? ` · ${skippedCount} passée${skippedCount > 1 ? "s" : ""}` : ""}{markedCount ? ` · ${markedCount} à remplacer` : ""}</span>
      </span>
      <div class="progress"><span style:width="{(items.length - leftCount) / items.length * 100}%"></span></div>
    {/if}
    <div class="spacer"></div>
    {#if marked.length && view !== "empty" && view !== "replace"}
      <button onclick={openReplace}>À remplacer ({marked.length})</button>
    {/if}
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
      {#if marked.length}<ToReplace {marked} onreplace={replace} onunmark={unmarkOne} />{/if}
    </section>
  {:else if view === "replace"}
    <section class="done">
      <ToReplace {marked} onreplace={replace} onunmark={unmarkOne} />
      <div class="row"><button onclick={closeReplace}>Retour</button></div>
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
        {#if items.length > 1}<Strip {items} {index} onpick={go} bind:input={searchInput} />{/if}
      </div>

      <aside>
        <div class="source" title={item.path}>
          <span class="muted small">Source</span>
          <span class="file">{fileName(item.path)}</span>
          {#if item.subDir}<span class="muted small">Dossier : {item.subDir}</span>{/if}
          {#if natural}<span class="muted small">{natural.w} × {natural.h}</span>{/if}
          {#if item.status === "saved"}<span class="tag ok">{item.out ? `déjà enregistrée : ${item.out.fileName}` : "enregistrement en cours"}</span>{/if}
          {#if item.status === "saved" && item.out?.shared}<span class="tag">mêmes images que {item.out.shared}</span>{/if}
          {#if item.status === "skipped"}<span class="tag">passée</span>{/if}
          {#if item.status === "replace"}<span class="tag warn">à remplacer</span>{/if}
          {#if item.replaces}<span class="tag warn">remplace : {fileName(item.replaces.path)}</span>{/if}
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
                    <span class="muted small">{k.label || k.kind}{imagesNote(k)}</span>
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
          <label class="inline" title="Enregistre le recadrage comme une image de plus pour ce nom, sans toucher à son image principale (E)">
            <input type="checkbox" checked={isExtra(item)} disabled={item.temp} onchange={toggleExtra} /> Image supplémentaire
          </label>
          <p class="out small">
            → <code>{stem || "…"}{isExtra(item) ? `-${numbers?.[0] ?? "n"}` : ""}.{format === "auto" ? "jpg/png" : format}</code>
            {#if isExtra(item)}<span class="muted">· premier numéro libre{item.links.length ? ", pour chaque nom" : ""}</span>{/if}
          </p>
          <Links bind:links={item.links} bind:text={linkText} bind:input={linkInput} main={stem} />
          {#if linked.length}
            <p class="small linked">
              <span class="muted">Aussi pour les vaisseaux liés :</span>
              {#each linked as name (name)}
                <span>{name} <button class="link" aria-label="Délier {name}" onclick={() => unlink(name)}>délier</button></span>
              {/each}
            </p>
          {/if}
          <button onclick={chooseShip} disabled={busy} title="Ce nom prend toutes les images d'un autre vaisseau, et les prochaines (I)">Mêmes images que…</button>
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
          <button onclick={toggleMark} disabled={busy} title="Garde le nom et passe à la suivante : l'image attend une remplaçante (M)">
            {item.status === "replace" ? "Garder" : "À remplacer"}
          </button>
          <button class="primary" onclick={save} disabled={busy || !item.crop}>
            {lastTodo ? "Valider et terminer" : "Valider"} ⏎
          </button>
        </div>
        <div class="row-links">
          <button class="link danger" onclick={remove} disabled={busy} title="Met l'image source à la corbeille et passe à la suivante (Suppr)">Supprimer l'image</button>
          <button class="link" onclick={() => (view = "done")}>Terminer maintenant</button>
        </div>
        <label class="inline"><input type="checkbox" bind:checked={tidy} /> Mettre l'original à la corbeille après validation</label>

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
          <dt>M</dt><dd>marquer à remplacer</dd>
          <dt>N · L</dt><dd>nom · même image pour d'autres</dd>
          <dt>I</dt><dd>mêmes images qu'un autre vaisseau</dd>
          <dt>E</dt><dd>image supplémentaire (nom-2, nom-3…)</dd>
          <dt>Ctrl+F</dt><dd>chercher dans le lot</dd>
          <dt>T · C · R</dt><dd>description · rond · tout le cadre</dd>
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
        {#if markedCount}· {markedCount} à remplacer{/if}
        {#if leftCount}· {leftCount} pas encore vue{leftCount > 1 ? "s" : ""}{/if}
      </p>
      {#if saving}<p class="muted" role="status">Enregistrement en cours, encore {saving} image{saving > 1 ? "s" : ""}.</p>{/if}
      <p class="muted small">Dans <code>{outDir}</code></p>
      <ul class="list">
        {#each items as it, i (it.path)}
          {#if it.status === "saved" && it.out}
            <li>
              <button class="link" onclick={() => go(i)}>{it.out.fileName}</button>
              {#if it.out.links?.length}<span class="small">+ {it.out.links.map((l) => l.fileName).join(", ")}</span>{/if}
              {#if it.out.fileName.startsWith(TEMP_PREFIX)}<span class="tag">à renommer</span>{/if}
              {#if it.out.upscaled}<span class="tag warn">agrandie</span>{/if}
              <span class="muted small">← {it.subDir ? `${it.subDir}\\` : ""}{fileName(it.path)}</span>
            </li>
          {/if}
        {/each}
      </ul>
      <div class="row">
        {#if outDir}<button class="primary" onclick={() => invoke("open_folder", { path: outDir })}>Ouvrir le dossier output</button>
          <button onclick={copyOutDir}>Copier le chemin du dossier</button>{/if}
        {#if items.length}<button onclick={() => go(Math.min(index, items.length - 1))}>Revenir aux images</button>{/if}
        {#if removed.length}<button onclick={undoRemove} disabled={busy}>Récupérer la dernière supprimée</button>{/if}
        {#if marked.length}<button onclick={openReplace}>Images à remplacer ({marked.length})</button>{/if}
        {#if originals.length && !saving}
          <button onclick={() => originals.forEach(discard)}>
            Mettre {originals.length} {originals.length > 1 ? "originaux enregistrés" : "original enregistré"} à la corbeille
          </button>
        {/if}
        <button onclick={openFolder}>Nouveau lot</button>
      </div>
    </section>
  {/if}

  {#if choices && item}
    <PickShip ships={choices} name={stem} onpick={useShip} onclose={() => (choices = null)} />
  {/if}
  {#if dragging}<div class="dropping">Lâche pour ouvrir</div>{/if}
  {#if toast}
    <div class="toast" role="status">
      {toast.text}
      {#if toast.undo && removed.length}<button class="link" onclick={undoRemove}>Annuler</button>{/if}
    </div>
  {/if}
</main>
