<script lang="ts">
  import type { Snippet } from "svelte";

  /** A page whose header (and optional footer) stay put while only the middle scrolls, so the scrollbar runs between them and not behind them. */
  let { header, children, footer }: { header: Snippet; children: Snippet; footer?: Snippet } = $props();
  // Sticky panels inside size themselves to what is visible, as `--scroll-h`, not to the window.
  let visible = $state(0);
</script>

<div class="screen">
  {@render header()}
  <div class="scroll" bind:clientHeight={visible} style:--scroll-h="{visible}px">{@render children()}</div>
  {#if footer}{@render footer()}{/if}
</div>

<style>
  /* Fills `main`, which then has nothing of its own to scroll. */
  .screen { display: flex; flex-direction: column; height: 100%; min-height: 0; }
  .scroll { flex: 1; min-height: 0; overflow: auto; }
</style>
