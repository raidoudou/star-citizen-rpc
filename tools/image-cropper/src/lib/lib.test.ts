import { describe, expect, it } from "vitest";
import { fileStem, slugify, stemOf } from "./names";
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
