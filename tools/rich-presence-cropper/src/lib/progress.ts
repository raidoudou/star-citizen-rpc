import type { Crop } from "./geometry";
import { baseOf, extraOf, slugify, stemOf } from "./names";

export type SavedFile = { path: string; fileName: string };
/** `links`: the copies saved under other names (missing in progress kept before they existed). */
/** `shared`: the image these files were copied from; that image keeps them up to date. */
export type Saved = SavedFile & { upscaled: boolean; links?: SavedFile[]; shared?: string };
export type Source = { path: string; subDir: string; modified: number };
export type Item = Source & {
  crop: Crop | null;
  name: string;
  temp: boolean;
  /** Other names to save the same image under. */
  links: string[];
  /** Saved as an extra image of its names (`name-2`, `name-3`…) instead of their main image. */
  extra?: boolean;
  /** `replace`: a new image has to be found for this one. */
  status: "todo" | "saved" | "skipped" | "replace";
  out?: Saved;
  /** The marked image this one takes the place of, and its exported files. */
  replaces?: { path: string; files: string[] };
};

type Place = { path: string; subDir: string; outDir: string };
type Entry = Pick<Item, "modified" | "crop" | "name" | "temp" | "status" | "out" | "extra"> & {
  links?: string[];
  /** Kept for the images to replace, so they are found again without opening their folder. */
  place?: Place;
};
/** What was done with each source image, by path. Kept between runs. */
export type Progress = Record<string, Entry>;

const STORE = "progress";
const keyOf = (path: string) => path.toLowerCase();

export function readProgress(): Progress {
  try {
    return JSON.parse(localStorage.getItem(STORE) ?? "{}") ?? {};
  } catch {
    return {};
  }
}

export function writeProgress(progress: Progress) {
  localStorage.setItem(STORE, JSON.stringify(progress));
}

/** The earlier work on an image, unless the file was replaced since. */
function entryFor(progress: Progress, source: Source): Entry | undefined {
  const entry = progress[keyOf(source.path)];
  return entry?.modified === source.modified ? entry : undefined;
}

export function isHandled(progress: Progress, source: Source): boolean {
  return !!entryFor(progress, source);
}

export function toItem(progress: Progress, source: Source, temp: boolean): Item {
  const old = progress[keyOf(source.path)];
  // A marked image overwritten by a new file: that is its replacement.
  if (old?.status === "replace" && old.modified !== source.modified) return replacement(source, { ...old, path: source.path });
  const { name = "", links = [], crop = null, status = "todo", out, extra, temp: wasTemp = temp } = entryFor(progress, source) ?? {};
  return { ...source, crop, name, temp: wasTemp, links: [...links], status, out, ...(extra && { extra }) };
}

/** Every file an image was exported to. */
export function outFiles(out?: Saved): string[] {
  return out ? [out.path, ...(out.links ?? []).map((l) => l.path)].filter(Boolean) : [];
}

/** An output file belongs to the last image saved there: an older one must not replace it. */
export function disown(owner: { links?: string[]; out?: Saved }, files: string[]) {
  const { out } = owner;
  if (!out || out.shared) return;
  if (files.includes(out.path)) out.path = "";
  const lost = (out.links ?? []).filter((l) => files.includes(l.path));
  if (!lost.length) return;
  out.links = out.links!.filter((l) => !lost.includes(l));
  const names = lost.map((l) => baseOf(stemOf(l.fileName)));
  owner.links = owner.links?.filter((name) => !names.includes(name));
}

/** An image already exported, to use for other names too. */
export type Done = { key: string; name: string; path: string; links: string[]; upscaled: boolean };

/** The exported images, the ones named most like `name` first. */
export function doneIn(progress: Progress, name: string, except: string): Done[] {
  const words = new Set(slugify(name).split("_"));
  const alike = (d: Done) => new Set(slugify(d.name).split("_").filter((w) => words.has(w))).size;
  return Object.entries(progress)
    .flatMap(([key, { out, links = [], status }]) =>
      status === "saved" && out?.path && !out.shared && key !== keyOf(except)
        ? [{ key, name: stemOf(out.fileName), path: out.path, links, upscaled: out.upscaled }]
        : [],
    )
    .sort((a, b) => alike(b) - alike(a) || a.name.localeCompare(b.name));
}

const dirOf = (path: string) => path.slice(0, Math.max(path.lastIndexOf("\\"), path.lastIndexOf("/"))).toLowerCase();
const sameDir = (a: string, b: string) => a.replace(/\//g, "\\").replace(/\\+$/, "") === b.replace(/\//g, "\\").replace(/\\+$/, "");

/** Whether an image is saved as an extra one: a description is never one. */
export function isExtra(item: Pick<Item, "extra" | "temp">): boolean {
  return !!item.extra && !item.temp;
}

/**
 * The extra images (`name-2`) other images were exported to in a folder.
 * Their numbers stay taken once `output` is emptied. `except`: the image being saved.
 */
export function extrasIn(progress: Progress, outDir: string, subDir: string, except: string): string[] {
  const dir = (subDir ? `${outDir}\\${subDir}` : outDir).toLowerCase();
  return Object.entries(progress).flatMap(([key, { out }]) =>
    key === keyOf(except)
      ? []
      : outFiles(out).filter((path) => sameDir(dirOf(path), dir)).map(stemOf).filter(extraOf),
  );
}

/**
 * Hands the copies of an image over to it: saving or replacing it later updates them too.
 * Copies made in another folder stay on their own, and so do extra images, which are
 * numbered one by one. `items` are the images on screen.
 */
export function share(progress: Progress, items: Item[], from: Done, copy: Saved, names: string[]) {
  const files = outFiles(copy);
  const owners = [...Object.values(progress), ...items];
  for (const owner of owners) if (owner.out !== copy) disown(owner, files);
  copy.upscaled = from.upscaled;
  if (dirOf(copy.path) !== dirOf(from.path) || [copy.path, from.path].some((p) => extraOf(stemOf(p)))) return;
  copy.shared = from.name;
  const saved = [{ path: copy.path, fileName: copy.fileName }, ...(copy.links ?? [])];
  for (const owner of [progress[from.key], items.find((it) => keyOf(it.path) === from.key)]) {
    if (!owner?.out) continue;
    owner.links = [...new Set([...(owner.links ?? []), ...names])];
    owner.out.links = [...(owner.out.links ?? []), ...saved.map((f) => ({ ...f }))];
  }
}

export function remember(progress: Progress, item: Item, outDir = "") {
  const files = item.out?.shared ? [] : outFiles(item.out);
  if (files.length) for (const entry of Object.values(progress)) disown(entry, files);
  const { path, subDir, modified, crop, name, temp, links, status, out, extra } = item;
  progress[keyOf(path)] = {
    modified, name, temp, status,
    ...(extra && { extra }),
    links: [...links],
    crop: crop && { ...crop },
    out: out && { ...out, links: out.links?.map((l) => ({ ...l })) },
    ...(status === "replace" && { place: { path, subDir, outDir } }),
  };
}

/** An image waiting for a better one. */
export type Marked = Place & Pick<Item, "name" | "temp" | "links" | "out" | "extra">;

export function markedIn(progress: Progress): Marked[] {
  return Object.values(progress).flatMap(({ status, place, name, temp, links = [], out, extra }) =>
    status === "replace" && place ? [{ ...place, name, temp, links, out, ...(extra && { extra }) }] : [],
  );
}

/** The new image for a marked one: same names, and it takes over the exported files. */
export function replacement(source: Source, old: Pick<Marked, "path" | "name" | "temp" | "out" | "extra"> & { links?: string[] }): Item {
  const { path, name, temp, links = [], out, extra } = old;
  return { ...source, crop: null, name, temp, links: [...links], status: "todo", ...(extra && { extra }), replaces: { path, files: outFiles(out) } };
}

/** Takes an image off the list: back to saved when it was exported, else to do again. */
export function unmark(progress: Progress, path: string) {
  const entry = progress[keyOf(path)];
  if (entry?.status !== "replace") return;
  if (!entry.out) return forget(progress, [path]);
  entry.status = "saved";
  delete entry.place;
}

/** The marked image got its replacement: nothing left to do with it. */
export function settle(progress: Progress, path: string) {
  const entry = progress[keyOf(path)];
  if (entry?.status !== "replace") return;
  entry.status = "skipped";
  delete entry.out;
  delete entry.place;
}

export function forget(progress: Progress, paths: string[]) {
  for (const path of paths) delete progress[keyOf(path)];
}

/** Next image to do after `from`, going back to the start if needed; -1 when none is left. */
export function nextTodo(items: Pick<Item, "status">[], from: number): number {
  const after = items.findIndex((it, i) => i >= from && it.status === "todo");
  return after >= 0 ? after : items.findIndex((it) => it.status === "todo");
}

export type Folder = { subDir: string; total: number; handled: number };

export function foldersOf(progress: Progress, sources: Source[]): Folder[] {
  const folders = new Map<string, Folder>();
  for (const source of sources) {
    let folder = folders.get(source.subDir);
    if (!folder) folders.set(source.subDir, (folder = { subDir: source.subDir, total: 0, handled: 0 }));
    folder.total++;
    if (isHandled(progress, source)) folder.handled++;
  }
  return [...folders.values()];
}
