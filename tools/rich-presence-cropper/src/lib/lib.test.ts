import { describe, expect, it } from "vitest";
import { baseOf, extraOf, fileStem, matches, originalStem, slugify, stemOf } from "./names";
import { copiesOf, extrasIn, followers, foldersOf, forget, isExtra, markedIn, nextTodo, remember, replacement, settle, share, shipsIn, toItem, unmark, type Item, type Progress } from "./progress";
import { imagesNote, isShip, suggest, type Known } from "./suggest";
import { fullSquare, resizeFrom, scaleAround } from "./geometry";

describe("names", () => {
  it("slugifies like the RPC keys", () => {
    expect(slugify("New Babbage")).toBe("new_babbage");
    expect(slugify("ANVL Carrack-Expedition")).toBe("anvl_carrack_expedition");
    expect(slugify("Port d'Olisar")).toBe("port_dolisar");
    expect(slugify("  Été  ")).toBe("ete");
  });
  it("searches every word in any text", () => {
    expect(matches("cors dra", ["Drake Corsair.png", ""])).toBe(true);
    expect(matches("corsair rsi", ["Drake Corsair.png"])).toBe(false);
    expect(matches("", ["a"])).toBe(true);
  });
  it("builds file stems", () => {
    expect(stemOf("C:\\imgs\\Screenshot 2026.10.png")).toBe("Screenshot 2026.10");
    expect(fileStem("Vaisseau rouge Drake", true)).toBe("TMP_vaisseau_rouge_drake");
    expect(fileStem("anvl carrack", false)).toBe("anvl_carrack");
    expect(fileStem("!!!", true)).toBe("");
    expect(originalStem("C:\\imgs\\Drake Cutlass.PNG")).toBe("drake_cutlass");
    expect(originalStem("C:\\imgs\\???.png")).toBe("image");
  });
  it("tells an extra image by its dash and number", () => {
    expect([extraOf("anvl_carrack-2"), baseOf("anvl_carrack-2")]).toEqual([2, "anvl_carrack"]);
    expect([extraOf("anvl_carrack-12"), baseOf("anvl_carrack-12")]).toEqual([12, "anvl_carrack"]);
    // A class ending in digits, or a name numbered after a collision, is not one.
    expect([extraOf("aegs_idris_p_fw_25"), baseOf("aegs_idris_p_fw_25")]).toEqual([0, "aegs_idris_p_fw_25"]);
    expect(extraOf("ship_2")).toBe(0);
    // A typed name never gets the dash through.
    expect(fileStem("anvl_carrack-2", false)).toBe("anvl_carrack_2");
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
  it("shares an exported image with another name", () => {
    const progress: Progress = {};
    const corsair = { ...saved("C:\\corsair.png", "o\\ships\\corsair.jpg"), name: "corsair" };
    corsair.out = { ...corsair.out!, fileName: "corsair.jpg" };
    remember(progress, saved("C:\\ita.png", "o\\ships\\ita.jpg"));
    remember(progress, corsair);
    const from = shipsIn(progress, { output: ["o\\ships\\ita.jpg", "o\\ships\\corsair.jpg"], app: [] }, "corsair_se")[0].images[0];
    expect(from).toMatchObject({ key: "c:\\corsair.png", name: "corsair", path: "o\\ships\\corsair.jpg" });

    const copy = { path: "o\\ships\\corsair_se.jpg", fileName: "corsair_se.jpg", upscaled: false, links: [] };
    share(progress, [corsair], from, copy, ["corsair_se"]);
    const se: Item = { ...saved("C:\\se.png", ""), name: "corsair_se", out: copy };
    remember(progress, se);
    // The corsair now owns the copy, so saving it again updates both.
    const owner = toItem(progress, source(corsair.path), false);
    expect(owner).toMatchObject({ links: ["corsair_se"], out: { links: [{ path: copy.path }] } });
    expect(corsair.links).toEqual(["corsair_se"]);
    expect(toItem(progress, source(se.path), false).out).toMatchObject({ path: copy.path, shared: "corsair" });

    // Saved with its own picture after all: the corsair lets the name go.
    remember(progress, { ...se, out: { ...copy, shared: undefined } });
    expect(toItem(progress, source(corsair.path), false)).toMatchObject({ links: [], out: { links: [] } });
  });
  it("keeps copies made in another folder apart", () => {
    const progress: Progress = {};
    remember(progress, saved("a.png", "o\\ships\\ita.jpg"));
    const copy = { path: "o\\places\\x.jpg", fileName: "x.jpg", upscaled: false, links: [] };
    share(progress, [], shipsIn(progress, { output: ["o\\ships\\ita.jpg"], app: [] }, "")[0].images[0], copy, ["x"]);
    expect(copy).not.toHaveProperty("shared");
    expect(toItem(progress, source("a.png"), false).links).toEqual([]);
  });
  it("keeps the extra tick with the image, and through a replacement", () => {
    const progress: Progress = {};
    const extra: Item = { ...saved("a.png", "o\\ita-2.jpg"), extra: true };
    extra.out = { ...extra.out!, fileName: "ita-2.jpg" };
    remember(progress, extra);
    remember(progress, saved("b.png", "o\\ita.jpg"));
    expect(toItem(progress, source("a.png"), false)).toMatchObject({ extra: true, name: "ita", out: { fileName: "ita-2.jpg" } });
    expect(toItem(progress, source("b.png"), false)).not.toHaveProperty("extra");
    // The next image starts unticked; a description is never an extra image.
    expect(isExtra(toItem(progress, source("c.png"), false))).toBe(false);
    expect(isExtra({ extra: true, temp: true })).toBe(false);

    remember(progress, { ...extra, status: "replace" }, "o");
    const [m] = markedIn(progress);
    expect(m.extra).toBe(true);
    expect(replacement(source("new.png"), m)).toMatchObject({ extra: true, replaces: { files: ["o\\ita-2.jpg"] } });
  });
  it("lists the extra numbers other images took in a folder", () => {
    const progress: Progress = {};
    const extra = (path: string, out: string, links: string[] = []): Item => ({
      ...saved(path, out), extra: true,
      out: { path: out, fileName: out.split("\\").pop()!, upscaled: false, links: links.map((l) => ({ path: l, fileName: l.split("\\").pop()! })) },
    });
    remember(progress, extra("a.png", "C:\\Out\\ships\\ita-2.jpg", ["C:\\Out\\ships\\ita_gs-3.jpg"]));
    remember(progress, extra("b.png", "C:\\out\\ships\\ita-3.png"));
    remember(progress, extra("c.png", "C:\\out\\places\\ita-4.jpg"));
    remember(progress, saved("d.png", "C:\\out\\ships\\ita.jpg"));
    expect(extrasIn(progress, "C:\\out", "ships", "z.png").sort()).toEqual(["ita-2", "ita-3", "ita_gs-3"]);
    // Its own files are not in the way of the image being saved again.
    expect(extrasIn(progress, "C:\\out", "ships", "A.png")).toEqual(["ita-3"]);
    expect(extrasIn(progress, "C:/out/places/", "", "z.png")).toEqual(["ita-4"]);
  });
  it("keeps a copy apart when one of the two is an extra image", () => {
    const progress: Progress = {};
    remember(progress, saved("a.png", "o\\ita.jpg"));
    const from = shipsIn(progress, { output: ["o\\ita.jpg"], app: [] }, "")[0].images[0];
    const copy = { path: "o\\ita-2.jpg", fileName: "ita-2.jpg", upscaled: false, links: [] };
    share(progress, [], from, copy, ["ita"]);
    expect(copy).not.toHaveProperty("shared");
    expect(toItem(progress, source("a.png"), false)).toMatchObject({ links: [], out: { path: "o\\ita.jpg" } });
  });
  it("groups the images of a ship, linked copies included, the main one first", () => {
    const progress: Progress = {};
    const out = { path: "o\\other-2.jpg", fileName: "other-2.jpg", upscaled: false, links: [{ path: "o\\ita-2.jpg", fileName: "ita-2.jpg" }] };
    remember(progress, { ...saved("a.png", ""), name: "other", links: ["ita"], extra: true, out });
    // Files are read from the folders: the tool may not know how they were made.
    const files = { output: ["O\\ita-2.jpg", "o\\other-2.jpg"], app: ["a\\ita-2.jpg", "a\\ita.jpg", "a\\zeus.jpg"] };
    const ships = shipsIn(progress, files, "ita");
    expect(ships.map((s) => [s.name, s.app, s.images.map((d) => [d.path, d.key])])).toEqual([
      ["ita", false, [["a\\ita.jpg", ""], ["O\\ita-2.jpg", "a.png"]]],
      ["other", false, [["o\\other-2.jpg", "a.png"]]],
      ["zeus", true, [["a\\zeus.jpg", ""]]],
    ]);
  });
  it("offers the ship a variant comes from first", () => {
    const app = ["a\\drak_corsair_exec_stealth.jpg", "a\\drak_cutlass_exec_military.jpg", "a\\drak_corsair.jpg"];
    expect(shipsIn({}, { output: [], app }, "drak_corsair_exec_military")[0].name).toBe("drak_corsair");
  });
  it("keeps the extra images of a linked ship up to date", () => {
    const progress: Progress = {};
    const out = { path: "o\\ita-2.jpg", fileName: "ita-2.jpg", upscaled: false };
    remember(progress, { ...saved("a.png", ""), extra: true, out });
    const [from] = shipsIn(progress, { output: ["o\\ita-2.jpg"], app: [] }, "")[0].images;
    const copy = { path: "o\\ita_gs-2.jpg", fileName: "ita_gs-2.jpg", upscaled: false, links: [] };
    share(progress, [], from, copy, ["ita_gs"]);
    expect(copy).toHaveProperty("shared", "ita-2");
    // Linked again: the copy is found instead of being made twice.
    expect(copiesOf(progress, from, ["ita_gs", "ita_mil"])).toEqual([{ path: copy.path, fileName: "ita_gs-2.jpg" }]);
    expect(copiesOf(progress, from, ["ita_mil"])).toEqual([]);
    expect(toItem(progress, source("a.png"), false)).toMatchObject({ links: ["ita_gs"], out: { links: [{ path: copy.path }] } });
  });
  it("finds every name linked to a ship, without looping", () => {
    const links = { gs: "ita", gs_mil: "gs", other: "corsair", ita: "gs_mil" };
    expect(followers(links, "ita")).toEqual(["gs", "gs_mil"]);
    expect(followers(links, "corsair")).toEqual(["other"]);
    expect(followers({}, "ita")).toEqual([]);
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
  it("knows the ships of the RPC", () => {
    expect([isShip("drak_corsair"), isShip("zeus_mkii_es_flying_jpg"), isShip("new_babbage")]).toEqual([true, false, false]);
  });
  it("never offers an extra image as a name", () => {
    expect(suggest("carrack", undefined, 50).filter((k) => k.key.includes("-"))).toEqual([]);
  });
  it("says how many images a name has", () => {
    const k = (images: number): Known => ({ key: "x", label: "", kind: "vaisseau", hasImage: images > 0, images });
    expect([k(0), k(1), k(3)].map(imagesNote)).toEqual(["", " · a déjà une image", " · a déjà 3 images"]);
  });
});