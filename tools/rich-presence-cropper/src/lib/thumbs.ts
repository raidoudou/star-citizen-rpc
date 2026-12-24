/** Draws small thumbnails, two at a time: decoding hundreds of full-size images at once would freeze the app. */
const MAX_RUNNING = 2;
let running = 0;
const waiting: (() => Promise<void>)[] = [];

function pump() {
  while (running < MAX_RUNNING && waiting.length) {
    const job = waiting.shift()!;
    running++;
    job().finally(() => {
      running--;
      pump();
    });
  }
}

async function draw(canvas: HTMLCanvasElement, src: string) {
  const img = new Image();
  img.src = src;
  try {
    await img.decode();
  } catch {
    return; // Unreadable image: the thumbnail stays empty.
  }
  const { naturalWidth: w, naturalHeight: h } = img;
  const side = Math.min(w, h);
  const ctx = canvas.getContext("2d")!;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(img, (w - side) / 2, (h - side) / 2, side, side, 0, 0, canvas.width, canvas.height);
}

/** Svelte action: draws the image into the canvas once it is about to scroll into view. */
export function thumbnail(canvas: HTMLCanvasElement, src: string) {
  let visible = false;
  let queued = false;
  const observer = new IntersectionObserver(
    (entries) => {
      visible = entries[entries.length - 1].isIntersecting;
      if (!visible || queued) return;
      queued = true;
      waiting.push(async () => {
        queued = false;
        if (!visible) return; // Scrolled past: drawn if it comes back.
        observer.disconnect();
        await draw(canvas, src);
      });
      pump();
    },
    { root: canvas.closest(".strip"), rootMargin: "0px 300px" },
  );
  observer.observe(canvas);
  return {
    destroy() {
      visible = false;
      observer.disconnect();
    },
  };
}
