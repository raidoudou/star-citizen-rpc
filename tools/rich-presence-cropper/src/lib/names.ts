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
