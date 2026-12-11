<script lang="ts">
  import type { Snippet } from "svelte";

  /** What stays at the top of the scrolling part while the list moves: a filter bar and, under it, the column headers, as one block so neither needs the other's height. */
  let { children }: { children: Snippet } = $props();
</script>

<div class="pinned">{@render children()}</div>

<style>
  .pinned { position: sticky; top: 0; z-index: 10; background: var(--bg); }
</style>
