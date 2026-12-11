<script lang="ts">
  import type { Snippet } from "svelte";

  /** A tool page: the list on the left, cards of things to know on the right. */
  let { main, side }: { main: Snippet; side?: Snippet } = $props();
</script>

<div class="split">
  <div class="main">{@render main()}</div>
  {#if side}<div class="side">{@render side()}</div>{/if}
</div>

<style>
  .split { display: flex; flex-wrap: wrap; gap: 22px; align-items: flex-start; }
  .main { flex: 1 1 560px; min-width: 0; }
  /* Stays in view while the list scrolls, level with the page's top padding; one taller than the window scrolls on its own.
     ToolFooter copies these widths so its buttons end where the list does. */
  .side { position: sticky; top: 24px; display: grid; flex: 1 1 300px; max-width: 360px; max-height: calc(var(--scroll-h, 100vh) - 48px); overflow-y: auto; gap: 18px; min-width: 0; }
</style>
