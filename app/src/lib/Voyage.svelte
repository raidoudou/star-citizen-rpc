<script lang="ts">
  import { onMount } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";

  /** The app's mark flies from station to station, one per step. */
  let { step, steps }: { step: number; steps: number } = $props();

  const at = (i: number) => 9 + (i * 82) / (steps - 1);
  /** The last stop is a planet: the ship halts just short of it. */
  const halt = $derived(step === steps - 1 ? 34 : 0);

  let canvas: HTMLCanvasElement;
  let jumping = $state(false);
  let jump: (direction: number) => void = () => {};

  onMount(() => {
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const stars = Array.from({ length: 90 }, () => ({
      x: Math.random(),
      y: Math.random(),
      depth: 0.25 + Math.random() * 0.75,
    }));
    let speed = 0;
    let frame = 0;
    let last = 0;

    function draw() {
      const { clientWidth: w, clientHeight: h } = canvas;
      const scale = window.devicePixelRatio || 1;
      if (canvas.width !== Math.round(w * scale) || canvas.height !== Math.round(h * scale)) {
        canvas.width = Math.round(w * scale);
        canvas.height = Math.round(h * scale);
      }
      ctx!.setTransform(scale, 0, 0, scale, 0, 0);
      ctx!.clearRect(0, 0, w, h);
      ctx!.lineCap = "round";
      for (const s of stars) {
        const size = 0.6 + s.depth * 1.5;
        ctx!.lineWidth = size;
        ctx!.strokeStyle = `rgba(230, 234, 245, ${0.25 + s.depth * 0.65})`;
        ctx!.beginPath();
        ctx!.moveTo(s.x * w, s.y * h);
        ctx!.lineTo(s.x * w + 0.01 + speed * s.depth * 90, s.y * h);
        ctx!.stroke();
      }
    }

    // Runs only during a jump: at rest, nothing is computed next to the game.
    function tick(now: number) {
      const dt = Math.min(0.05, (now - last) / 1000);
      last = now;
      for (const s of stars) s.x = (((s.x - speed * s.depth * dt * 1.6) % 1) + 1) % 1;
      speed *= Math.exp(-3.2 * dt);
      if (Math.abs(speed) < 0.015) {
        speed = 0;
        frame = 0;
        jumping = false;
      } else {
        frame = requestAnimationFrame(tick);
      }
      draw();
    }

    jump = (direction) => {
      if (prefersReducedMotion.current) return;
      speed = direction;
      jumping = true;
      if (!frame) {
        last = performance.now();
        frame = requestAnimationFrame(tick);
      }
    };

    const resize = new ResizeObserver(draw);
    resize.observe(canvas);
    jump(1);
    return () => {
      cancelAnimationFrame(frame);
      resize.disconnect();
    };
  });

  let previous = 0;
  $effect(() => {
    if (step !== previous) jump(step > previous ? 1 : -1);
    previous = step;
  });
</script>

<div class="voyage" class:jumping aria-hidden="true">
  <canvas bind:this={canvas}></canvas>
  <div class="route">
    <span class="flown" style:transform="scaleX({step / (steps - 1)})"></span>
  </div>
  {#each { length: steps }, i}
    <span class="station" class:reached={i <= step} class:planet={i === steps - 1} style:left="{at(i)}%"></span>
  {/each}
  <span class="ship" style:left="calc({at(step)}% - {halt}px)">
    <svg viewBox="-530 -190 750 380">
      <g class="trail" stroke="#F2A93B" stroke-linecap="round">
        <path d="M-201 0 H-498" stroke-width="50" />
        <path d="M-198 -141 H-348 M-198 141 H-348" stroke-width="32" />
      </g>
      <path
        transform="rotate(90) scale(1.06)"
        d="M0 -184 L144 120 L50 82 L0 120 L-50 82 L-144 120 Z"
        fill="#E6EAF5"
        stroke="#E6EAF5"
        stroke-width="18"
        stroke-linejoin="round"
      />
    </svg>
  </span>
</div>

<style>
  .voyage { position: relative; flex: none; height: clamp(96px, 19vh, 170px); overflow: hidden; background: #1b2656; }
  canvas { position: absolute; inset: 0; width: 100%; height: 100%; }
  .route { position: absolute; left: 9%; right: 9%; top: 50%; height: 2px; margin-top: -1px; background: #59628a; }
  .flown { display: block; height: 100%; background: #f2a93b; transform-origin: left; transition: transform 900ms cubic-bezier(0.6, 0, 0.2, 1); }
  .station {
    position: absolute; top: 50%; width: 12px; height: 12px; margin: -6px; border-radius: 50%;
    background: #1b2656; border: 2px solid #a9b1ca; transition: background-color 200ms 500ms, border-color 200ms 500ms;
  }
  .station.reached { background: #f2a93b; border-color: #f2a93b; }
  .station.planet { width: 34px; height: 34px; margin: -17px; background: #7faeff; border: 0; }
  .ship { position: absolute; top: 50%; width: 76px; transform: translate(-70%, -50%); transition: left 900ms cubic-bezier(0.6, 0, 0.2, 1); }
  .ship svg { display: block; width: 100%; overflow: visible; }
  .trail { transform-origin: -190px 0; transition: transform 500ms ease-out; }
  .jumping .trail { transform: scaleX(1.7); }
  @media (prefers-reduced-motion: reduce) {
    .flown, .station, .ship, .trail { transition: none; }
  }
</style>
