<script lang="ts">
  import type { Snippet } from "svelte";

  /** The row of buttons under a step's content: the way back on one side, the way on on the other. */
  let { children }: { children: Snippet } = $props();
</script>

<div class="bottom">{@render children()}</div>

<style>
  .bottom { display: flex; gap: 12px; align-items: center; justify-content: space-between; padding: 14px 18px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
</style>
