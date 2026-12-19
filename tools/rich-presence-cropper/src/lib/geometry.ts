/** A square in source-image pixels. */
export type Crop = { x: number; y: number; size: number };
export type Size = { w: number; h: number };

export type Handle = "nw" | "ne" | "sw" | "se";

const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi);

/** Smallest crop side allowed, in source pixels. */
export function minSide(img: Size): number {
  return Math.min(32, img.w, img.h);
}

/** The largest square, centred. */
export function fullSquare(img: Size): Crop {
  const size = Math.min(img.w, img.h);
  return { x: (img.w - size) / 2, y: (img.h - size) / 2, size };
}

export function clampCrop(c: Crop, img: Size): Crop {
  const size = clamp(c.size, minSide(img), Math.min(img.w, img.h));
  return { x: clamp(c.x, 0, img.w - size), y: clamp(c.y, 0, img.h - size), size };
}

export function moveBy(start: Crop, dx: number, dy: number, img: Size): Crop {
  return clampCrop({ ...start, x: start.x + dx, y: start.y + dy }, img);
}

/** Resize around the centre; factor < 1 shrinks the square (zooms in). */
export function scaleAround(c: Crop, factor: number, img: Size): Crop {
  const size = clamp(c.size * factor, minSide(img), Math.min(img.w, img.h));
  const cx = c.x + c.size / 2;
  const cy = c.y + c.size / 2;
  return clampCrop({ x: cx - size / 2, y: cy - size / 2, size }, img);
}

/** Drag a corner: the opposite corner stays put and the square stays square. */
export function resizeFrom(start: Crop, handle: Handle, dx: number, dy: number, img: Size): Crop {
  const right = start.x + start.size;
  const bottom = start.y + start.size;
  const lo = minSide(img);
  switch (handle) {
    case "se": {
      const size = clamp(start.size + Math.max(dx, dy), lo, Math.min(img.w - start.x, img.h - start.y));
      return { x: start.x, y: start.y, size };
    }
    case "nw": {
      const size = clamp(start.size + Math.max(-dx, -dy), lo, Math.min(right, bottom));
      return { x: right - size, y: bottom - size, size };
    }
    case "ne": {
      const size = clamp(start.size + Math.max(dx, -dy), lo, Math.min(img.w - start.x, bottom));
      return { x: start.x, y: bottom - size, size };
    }
    case "sw": {
      const size = clamp(start.size + Math.max(-dx, dy), lo, Math.min(right, img.h - start.y));
      return { x: right - size, y: start.y, size };
    }
  }
}
