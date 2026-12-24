import type { Crop } from "./geometry";

export type SavedFile = { path: string; fileName: string };
/** `links`: the copies saved under other names (missing in progress kept before they existed). */
export type Saved = SavedFile & { upscaled: boolean; links?: SavedFile[] };
export type Source = { path: string; subDir: string; modified: number };
export type Item = Source & {
  crop: Crop | null;
  name: string;
  temp: boolean;
  /** Other names to save the same image under. */
  links: string[];
  /** `replace`: a new image has to be found for this one. */
  status: "todo" | "saved" | "skipped" | "replace";
  out?: Saved;
  /** The marked image this one takes the place of, and its exported files. */
  replaces?: { path: string; files: string[] };
};

type Place = { path: string; subDir: string; outDir: string };
type Entry = Pick<Item, "modified" | "crop" | "name" | "temp" | "status" | "out"> & {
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
  const { name = "", links = [], crop = null, status = "todo", out, temp: wasTemp = temp } = entryFor(progress, source) ?? {};
  return { ...source, crop, name, temp: wasTemp, links: [...links], status, out };
}

/** Every file an image was exported to. */
export function outFiles(out?: Saved): string[] {
  return out ? [out.path, ...(out.links ?? []).map((l) => l.path)].filter(Boolean) : [];
}

/** An output file belongs to the last image saved there: an older one must not replace it. */
export function disown(out: Saved | undefined, files: string[]) {
  if (!out) return;
  if (files.includes(out.path)) out.path = "";
  if (out.links) out.links = out.links.filter((l) => !files.includes(l.path));
}

export function remember(progress: Progress, item: Item, outDir = "") {
  const files = outFiles(item.out);
  if (files.length) for (const entry of Object.values(progress)) disown(entry.out, files);
  const { path, subDir, modified, crop, name, temp, links, status, out } = item;
  progress[keyOf(path)] = {
    modified, name, temp, status,
    links: [...links],
    crop: crop && { ...crop },
    out: out && { ...out, links: out.links?.map((l) => ({ ...l })) },
    ...(status === "replace" && { place: { path, subDir, outDir } }),
  };
}

/** An image waiting for a better one. */
export type Marked = Place & Pick<Item, "name" | "temp" | "links" | "out">;

export function markedIn(progress: Progress): Marked[] {
  return Object.values(progress).flatMap(({ status, place, name, temp, links = [], out }) =>
    status === "replace" && place ? [{ ...place, name, temp, links, out }] : [],
  );
}

/** The new image for a marked one: same names, and it takes over the exported files. */
export function replacement(source: Source, old: Pick<Marked, "path" | "name" | "temp" | "out"> & { links?: string[] }): Item {
  const { path, name, temp, links = [], out } = old;
  return { ...source, crop: null, name, temp, links: [...links], status: "todo", replaces: { path, files: outFiles(out) } };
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
