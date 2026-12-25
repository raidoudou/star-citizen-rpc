// Names the RPC knows, read from its data file when the tool is built.
import { images, ships } from "../../../../data/sc-rpc-data.json";
import { baseOf, extraOf, slugify } from "./names";

/** `images`: how many images the name has in the RPC, the main one and the extra ones. */
export type Known = { key: string; label: string; kind: string; hasImage: boolean; images: number };

/** Extra images the RPC already has (`anvl_carrack-2`): their numbers are taken, even with `output` emptied. */
export const EXTRA_KEYS: string[] = [];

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
    for (const full of keys as string[]) {
      // An extra image is not a name of its own: it counts for the name it belongs to.
      const key = baseOf(full);
      if (extraOf(full)) EXTRA_KEYS.push(full);
      const k = known.get(`${kind}/${key}`) ?? { key, label: "", kind, hasImage: true, images: 0 };
      k.images++;
      known.set(`${kind}/${key}`, k);
    }
  }
  for (const [id, ship] of Object.entries(ships)) {
    const key = id.toLowerCase();
    const images = known.get(`${KINDS.ships}/${key}`)?.images ?? 0;
    known.set(`${KINDS.ships}/${key}`, { key, label: ship.name, kind: KINDS.ships, hasImage: images > 0, images });
  }
  return [...known.values()];
}

export const KNOWN = build();

const SHIPS = new Set(KNOWN.filter((k) => k.kind === KINDS.ships).map((k) => k.key));

/** Whether the RPC knows a ship of this name. */
export function isShip(name: string): boolean {
  return SHIPS.has(name);
}

/** What a suggestion says about the images its name already has. */
export function imagesNote(k: Known): string {
  if (!k.hasImage) return "";
  return k.images > 1 ? ` · a déjà ${k.images} images` : " · a déjà une image";
}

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
