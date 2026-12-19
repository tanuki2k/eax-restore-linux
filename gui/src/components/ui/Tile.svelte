<script lang="ts">
  import type { Snippet } from "svelte";
  import Card from "./Card.svelte";

  /** One tool in a grid of them: an icon, a name, a line about it, and its button along the bottom. Tiles in a row stretch to the same height. */
  let { icon, title, blurb, children }: { icon: string; title: string; blurb: string; children: Snippet } = $props();
</script>

<div class="tile">
  <Card>
    <span class="icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path d={icon} /></svg></span>
    <h3>{title}</h3>
    <p>{blurb}</p>
    <div class="act">{@render children()}</div>
  </Card>
</div>

<style>
  .tile { display: grid; }
  .tile :global(section) { display: grid; gap: 8px; grid-template-rows: auto auto 1fr auto; padding: 20px; }
  .icon { display: grid; place-items: center; width: 48px; height: 48px; margin-bottom: 4px; border-radius: var(--r-btn); background: var(--panel2); color: var(--brass); }
  svg { width: 28px; height: 28px; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  h3 { margin: 0; font-size: var(--fs-section); font-weight: 600; }
  p { margin: 0; color: var(--mute); font-size: var(--fs-medium); }
  .act { margin-top: 6px; }
</style>
