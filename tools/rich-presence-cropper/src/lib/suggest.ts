// Names the RPC knows, read from its data file when the tool is built.
import { images, ships } from "../../../../data/sc-rpc-data.json";
import { slugify } from "./names";

export type Known = { key: string; label: string; kind: string; hasImage: boolean };

const KINDS: Record<string, string> = {
  ships: "vaisseau",
  locations: "lieu",
  planets: "planète",
  jurisdictions: "juridiction",
  manufacturers: "constructeur",
  icons: "icône",
};

function build(): Known[] {
  const known = new Map<string, Known>();
  for (const [folder, keys] of Object.entries(images)) {
    if (!Array.isArray(keys)) continue;
    const kind = KINDS[folder] ?? folder;
    for (const key of keys as string[]) known.set(`${kind}/${key}`, { key, label: "", kind, hasImage: true });
  }
  for (const [id, ship] of Object.entries(ships)) {
    const key = id.toLowerCase();
    const hasImage = known.has(`${KINDS.ships}/${key}`);
    known.set(`${KINDS.ships}/${key}`, { key, label: ship.name, kind: KINDS.ships, hasImage });
  }
  return [...known.values()];
}

export const KNOWN = build();

/** Known names containing every word typed, best matches first. */
export function suggest(typed: string, known: Known[] = KNOWN, max = 6): Known[] {
  const slug = slugify(typed);
  if (slug.length < 2) return [];
  const words = slug.split("_");
  const rank = (k: Known) => {
    const label = slugify(k.label);
    if (k.key === slug || label === slug) return 0;
    return k.key.startsWith(slug) || label.startsWith(slug) ? 1 : 2;
  };
  return known
    .filter((k) => words.every((w) => `${k.key}_${slugify(k.label)}`.includes(w)))
    .sort((a, b) => rank(a) - rank(b) || a.key.length - b.key.length || a.key.localeCompare(b.key))
    .slice(0, max);
}
