<script lang="ts">
  import mark from "../assets/mark.svg";
  import { isPhoto } from "./format";
  import { app } from "./store.svelte";

  /** `always`: shows the app's mark when the presence has no picture. */
  let { always = false }: { always?: boolean } = $props();

  const image = $derived(app.status?.presence?.large_image ?? "");
</script>

{#if isPhoto(image)}
  <img class="scene" src={image} alt="" />
{:else if always}
  <div class="scene"><img src={mark} alt="" /></div>
{/if}

<style>
  .scene { --height: clamp(140px, 27vh, 260px); display: block; width: 100%; height: var(--height); }
  img.scene { object-fit: cover; object-position: 50% 40%; }
  div.scene { background: #1b2656; }
  /* Clear of the card, which covers the bottom 72px. */
  div.scene img { display: block; height: calc(var(--height) - 72px); margin: 0 auto; padding: 6px 0; }
</style>
