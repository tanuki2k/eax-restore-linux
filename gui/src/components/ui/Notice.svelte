<script lang="ts">
  import type { Snippet } from "svelte";

  /** A message pinned to the bottom right of the window, with its buttons. */
  let { children }: { children: Snippet } = $props();
</script>

<div class="notice" role="alert">{@render children()}</div>

<style>
  .notice { position: fixed; right: 20px; bottom: 20px; z-index: 60; display: flex; flex-wrap: wrap; gap: 8px; max-width: 380px; padding: 14px; border: 1px solid var(--brass-line); border-radius: 10px; background: var(--brass-bg); }
  .notice :global(p) { flex-basis: 100%; margin: 0; }
</style>
