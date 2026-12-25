/** Prefix of a file saved with a description instead of its final name, to rename later. */
export const TEMP_PREFIX = "TMP_";

/** Same rules as the RPC keys: lowercase, no accents or apostrophes, other runs become `_`. */
export function slugify(text: string): string {
  return text
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "")
    .toLowerCase()
    .replace(/['’]/g, "")
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^_+|_+$/g, "");
}

/**
 * An extra image of a name is saved as `name-2`, `name-3`…, next to the main image `name`.
 * `slugify` never leaves a dash, so only these files have one.
 */
const EXTRA = /-(\d+)$/;

/** The number of an extra image (`anvl_carrack-2` gives 2); 0 for any other name. */
export function extraOf(stem: string): number {
  return Number(EXTRA.exec(stem)?.[1] ?? 0);
}

/** The name an extra image belongs to; any other name as it is. */
export function baseOf(stem: string): string {
  return stem.replace(EXTRA, "");
}


/** File name of a path, without its folder or extension. */
export function stemOf(path: string): string {
  const name = path.split(/[\\/]/).pop() ?? path;
  return name.replace(/\.[^.]+$/, "");
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** Whether every word typed is in one of the texts, written like the RPC keys. */
export function matches(query: string, texts: string[]): boolean {
  const all = texts.map(slugify).join(" ");
  return slugify(query).split("_").every((word) => all.includes(word));
}

/** Name of the source file, cleaned: used when no name is given. */
export function originalStem(path: string): string {
  return slugify(stemOf(path)) || "image";
}

/** The file name (without extension) an image is saved under; empty when there is no usable name. */
export function fileStem(name: string, temp: boolean): string {
  const slug = slugify(name);
  if (!slug) return "";
  return temp ? TEMP_PREFIX + slug : slug;
}
