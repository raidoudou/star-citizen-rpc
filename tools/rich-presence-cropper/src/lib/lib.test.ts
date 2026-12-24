import { describe, expect, it } from "vitest";
import { fileStem, originalStem, slugify, stemOf } from "./names";
import { foldersOf, forget, markedIn, nextTodo, remember, replacement, settle, toItem, unmark, type Item, type Progress } from "./progress";
import { suggest } from "./suggest";
import { fullSquare, resizeFrom, scaleAround } from "./geometry";

describe("names", () => {
  it("slugifies like the RPC keys", () => {
    expect(slugify("New Babbage")).toBe("new_babbage");
    expect(slugify("ANVL Carrack-Expedition")).toBe("anvl_carrack_expedition");
    expect(slugify("Port d'Olisar")).toBe("port_dolisar");
    expect(slugify("  Été  ")).toBe("ete");
  });
  it("builds file stems", () => {
    expect(stemOf("C:\\imgs\\Screenshot 2026.10.png")).toBe("Screenshot 2026.10");
    expect(fileStem("Vaisseau rouge Drake", true)).toBe("TMP_vaisseau_rouge_drake");
    expect(fileStem("anvl carrack", false)).toBe("anvl_carrack");
    expect(fileStem("!!!", true)).toBe("");
    expect(originalStem("C:\\imgs\\Drake Cutlass.PNG")).toBe("drake_cutlass");
    expect(originalStem("C:\\imgs\\???.png")).toBe("image");
  });
});

describe("geometry", () => {
  const img = { w: 2000, h: 1000 };
  it("starts with the largest centred square", () => {
    expect(fullSquare(img)).toEqual({ x: 500, y: 0, size: 1000 });
  });
  it("zooms around the centre and stays inside", () => {
    expect(scaleAround({ x: 500, y: 0, size: 1000 }, 0.5, img)).toEqual({ x: 750, y: 250, size: 500 });
    expect(scaleAround({ x: 0, y: 0, size: 500 }, 4, img)).toEqual({ x: 0, y: 0, size: 1000 });
  });
  it("resizes from a corner, keeping the opposite one", () => {
    const start = { x: 1000, y: 200, size: 400 };
    expect(resizeFrom(start, "nw", -100, -50, img)).toEqual({ x: 900, y: 100, size: 500 });
    expect(resizeFrom(start, "se", 1000, 0, img)).toEqual({ x: 1000, y: 200, size: 800 });
  });
});

describe("progress", () => {
  const source = (path: string, modified = 1, subDir = "") => ({ path, subDir, modified });
  const saved = (path: string, out: string): Item => ({
    ...source(path), crop: { x: 1, y: 2, size: 3 }, name: "ita", temp: false, links: [], status: "saved",
    out: { path: out, fileName: "ita.jpg", upscaled: false },
  });
  it("takes back earlier work, unless the file was replaced", () => {
    const progress: Progress = {};
    remember(progress, saved("C:\\a.png", "o\\ita.jpg"));
    expect(toItem(progress, source("c:\\A.png"), true)).toMatchObject({ status: "saved", name: "ita", temp: false, crop: { size: 3 } });
    expect(toItem(progress, source("C:\\a.png", 2), true)).toMatchObject({ status: "todo", name: "", temp: true });
    forget(progress, ["C:\\a.png"]);
    expect(toItem(progress, source("C:\\a.png"), false).status).toBe("todo");
  });
  it("gives an output file to the last image saved there", () => {
    const progress: Progress = {};
    remember(progress, saved("a.png", "o\\ita.jpg"));
    remember(progress, saved("b.png", "o\\ita.jpg"));
    expect(toItem(progress, source("a.png"), false).out?.path).toBe("");
    expect(toItem(progress, source("b.png"), false).out?.path).toBe("o\\ita.jpg");
  });
  it("reads progress kept before linked names existed", () => {
    const progress = { "a.png": { modified: 1, crop: null, name: "ita", temp: false, status: "saved" } } as Progress;
    expect(toItem(progress, source("a.png"), false)).toMatchObject({ status: "saved", links: [] });
  });
  it("takes a linked file back from the image that had it", () => {
    const progress: Progress = {};
    const out = { path: "o\\x.jpg", fileName: "x.jpg", upscaled: false, links: [{ path: "o\\ita.jpg", fileName: "ita.jpg" }] };
    remember(progress, { ...saved("a.png", ""), links: ["ita"], out });
    remember(progress, saved("b.png", "o\\ita.jpg"));
    expect(toItem(progress, source("a.png"), false).out).toMatchObject({ path: "o\\x.jpg", links: [] });
  });
  it("lists the images to replace and hands their names and files over", () => {
    const progress: Progress = {};
    const bad: Item = { ...saved("C:\\Ships\\a.png", "o\\ita.jpg"), subDir: "ships", links: ["ita_gs"], status: "replace" };
    remember(progress, bad, "o");
    const [m] = markedIn(progress);
    expect(m).toMatchObject({ path: "C:\\Ships\\a.png", subDir: "ships", outDir: "o", name: "ita", links: ["ita_gs"] });

    const replaces = { path: bad.path, files: ["o\\ita.jpg"] };
    const expected = { status: "todo", name: "ita", links: ["ita_gs"], crop: null, replaces };
    expect(replacement(source("new.png"), m)).toMatchObject({ path: "new.png", ...expected });
    // The marked file overwritten by a new one counts as its replacement.
    expect(toItem(progress, source(bad.path, 2), false)).toMatchObject(expected);

    settle(progress, bad.path);
    expect(markedIn(progress)).toEqual([]);
    expect(toItem(progress, source(bad.path), false)).toMatchObject({ status: "skipped", out: undefined });
  });
  it("takes the mark off", () => {
    const progress: Progress = {};
    remember(progress, { ...saved("a.png", "x"), status: "replace" });
    remember(progress, { ...saved("b.png", "y"), status: "replace", out: undefined });
    unmark(progress, "a.png");
    unmark(progress, "b.png");
    expect(markedIn(progress)).toEqual([]);
    expect(toItem(progress, source("a.png"), false).status).toBe("saved");
    expect(toItem(progress, source("b.png"), false).status).toBe("todo");
  });
  it("finds the next image to do, wrapping around", () => {
    const items = (["todo", "saved", "todo", "skipped"] as const).map((status) => ({ status }));
    expect(nextTodo(items, 1)).toBe(2);
    expect(nextTodo(items, 3)).toBe(0);
    expect(nextTodo([{ status: "saved" }], 0)).toBe(-1);
  });
  it("counts images per folder", () => {
    const progress: Progress = {};
    remember(progress, saved("a.png", "x"));
    expect(foldersOf(progress, [source("a.png"), source("b.png"), source("c.png", 1, "ships")])).toEqual([
      { subDir: "", total: 2, handled: 1 },
      { subDir: "ships", total: 1, handled: 0 },
    ]);
  });
});

describe("suggestions", () => {
  it("finds RPC names by key or by ship name", () => {
    expect(suggest("carrack").map((k) => k.key)).toContain("anvl_carrack");
    expect(suggest("Avenger Stalker")[0].key).toBe("aegs_avenger_stalker");
    expect(suggest("new babb")[0]).toMatchObject({ key: "new_babbage", hasImage: true });
    expect(suggest("a")).toEqual([]);
  });
});