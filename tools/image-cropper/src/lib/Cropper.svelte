<script lang="ts">
  import { fullSquare, moveBy, resizeFrom, scaleAround, type Crop, type Handle, type Size } from "./geometry";

  let {
    src,
    crop = $bindable(),
    natural = $bindable(),
    circle = false,
  }: { src: string; crop: Crop | null; natural: Size | null; circle?: boolean } = $props();

  const PAD = 28;
  let sw = $state(0);
  let sh = $state(0);
  let failed = $state(false);

  let scale = $derived(natural ? Math.min((sw - 2 * PAD) / natural.w, (sh - 2 * PAD) / natural.h) : 1);
  let ox = $derived(natural ? (sw - natural.w * scale) / 2 : 0);
  let oy = $derived(natural ? (sh - natural.h * scale) / 2 : 0);

  $effect(() => {
    void src;
    failed = false;
  });

  function loaded(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    natural = { w: img.naturalWidth, h: img.naturalHeight };
    if (!crop) crop = fullSquare(natural);
  }

  type Drag = { mode: "move" | Handle; x: number; y: number; start: Crop };
  let drag: Drag | null = null;

  function down(e: PointerEvent, mode: Drag["mode"]) {
    if (!crop || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    drag = { mode, x: e.clientX, y: e.clientY, start: { ...crop } };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up, { once: true });
  }

  function move(e: PointerEvent) {
    if (!drag || !natural) return;
    const dx = (e.clientX - drag.x) / scale;
    const dy = (e.clientY - drag.y) / scale;
    crop = drag.mode === "move" ? moveBy(drag.start, dx, dy, natural) : resizeFrom(drag.start, drag.mode, dx, dy, natural);
  }

  function up() {
    drag = null;
    window.removeEventListener("pointermove", move);
  }

  function wheel(e: WheelEvent) {
    if (!crop || !natural) return;
    e.preventDefault();
    const step = e.shiftKey ? 1.015 : 1.06;
    crop = scaleAround(crop, e.deltaY < 0 ? 1 / step : step, natural);
  }

  /** Click outside the square: centre it there. */
  function jump(e: PointerEvent) {
    if (!crop || !natural || e.button !== 0) return;
    const rect = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const px = (e.clientX - rect.left - ox) / scale;
    const py = (e.clientY - rect.top - oy) / scale;
    crop = moveBy(crop, px - (crop.x + crop.size / 2), py - (crop.y + crop.size / 2), natural);
    down(e, "move");
  }
</script>

<div class="stage" bind:clientWidth={sw} bind:clientHeight={sh} onwheel={wheel} onpointerdown={jump}
  ondblclick={() => natural && (crop = fullSquare(natural))} role="presentation">
  {#if failed}
    <p class="failed">Impossible d'afficher cette image.</p>
  {/if}
  <img
    {src}
    alt=""
    draggable="false"
    onload={loaded}
    onerror={() => (failed = true)}
    style:left="{ox}px"
    style:top="{oy}px"
    style:width={natural ? `${natural.w * scale}px` : "auto"}
    style:visibility={natural ? "visible" : "hidden"}
  />
  {#if natural && crop}
    <div
      class="box"
      class:circle
      style:left="{ox + crop.x * scale}px"
      style:top="{oy + crop.y * scale}px"
      style:width="{crop.size * scale}px"
      style:height="{crop.size * scale}px"
      onpointerdown={(e) => down(e, "move")}
      role="presentation"
    >
      <span class="third v1"></span><span class="third v2"></span>
      <span class="third h1"></span><span class="third h2"></span>
      {#if circle}<span class="ring"></span>{/if}
      {#each ["nw", "ne", "sw", "se"] as const as h (h)}
        <span class="handle {h}" onpointerdown={(e) => down(e, h)} role="presentation"></span>
      {/each}
      <span class="dims">{Math.round(crop.size)} px</span>
    </div>
  {/if}
</div>

<style>
  .stage {
    position: relative; flex: 1; min-height: 0; overflow: hidden; user-select: none;
    background:
      repeating-conic-gradient(#171b27 0 25%, #1c2130 0 50%) 0 0 / 24px 24px;
    cursor: crosshair;
  }
  img { position: absolute; max-width: none; pointer-events: none; }
  .failed { position: absolute; inset: 0; display: grid; place-items: center; color: var(--bad); margin: 0; }
  .box {
    position: absolute; cursor: move; outline: 1px solid rgba(255, 255, 255, 0.9);
    box-shadow: 0 0 0 9999px rgba(8, 10, 16, 0.62);
  }
  .third { position: absolute; background: rgba(255, 255, 255, 0.22); pointer-events: none; }
  .v1, .v2 { top: 0; bottom: 0; width: 1px; }
  .h1, .h2 { left: 0; right: 0; height: 1px; }
  .v1 { left: 33.333%; } .v2 { left: 66.666%; }
  .h1 { top: 33.333%; } .h2 { top: 66.666%; }
  .ring {
    position: absolute; inset: 0; border-radius: 50%; pointer-events: none;
    outline: 2px dashed var(--accent); outline-offset: -1px;
    box-shadow: 0 0 0 9999px rgba(8, 10, 16, 0.35);
  }
  .box.circle { overflow: hidden; }
  .box.circle .handle { z-index: 1; }
  .handle {
    position: absolute; width: 14px; height: 14px; background: #fff; border: 2px solid var(--accent);
    border-radius: 3px;
  }
  .nw { left: -7px; top: -7px; cursor: nwse-resize; }
  .se { right: -7px; bottom: -7px; cursor: nwse-resize; }
  .ne { right: -7px; top: -7px; cursor: nesw-resize; }
  .sw { left: -7px; bottom: -7px; cursor: nesw-resize; }
  .box.circle .nw { left: 0; top: 0; } .box.circle .se { right: 0; bottom: 0; }
  .box.circle .ne { right: 0; top: 0; } .box.circle .sw { left: 0; bottom: 0; }
  .dims {
    position: absolute; left: 6px; bottom: 6px; padding: 2px 6px; border-radius: 4px;
    background: rgba(8, 10, 16, 0.7); color: var(--text); font-size: 11px; pointer-events: none;
    font-variant-numeric: tabular-nums;
  }
</style>
