import type { Crop } from "./geometry";

export type Saved = { path: string; fileName: string; upscaled: boolean };
export type Source = { path: string; subDir: string; modified: number };
export type Item = Source & {
  crop: Crop | null;
  name: string;
  temp: boolean;
  status: "todo" | "saved" | "skipped";
  out?: Saved;
};

type Entry = Pick<Item, "modified" | "crop" | "name" | "temp" | "status" | "out">;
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
  return { crop: null, name: "", temp, status: "todo", ...entryFor(progress, source), ...source };
}

export function remember(progress: Progress, item: Item) {
  // An output file belongs to the last image saved there: an older one must not replace it.
  if (item.out) {
    for (const entry of Object.values(progress)) if (entry.out?.path === item.out.path) entry.out.path = "";
  }
  const { modified, crop, name, temp, status, out } = item;
  progress[keyOf(item.path)] = {
    modified, name, temp, status,
    crop: crop && { ...crop },
    out: out && { ...out },
  };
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
