<script lang="ts">
  import type { Snippet } from "svelte";

  /** The column headers of a list. `cols` is the grid the rows use too; left out, it comes from an ancestor's `--cols`, which a page can change with its own media or container queries. `flush` takes off the gap above. */
  let { cols, flush = false, children }: { cols?: string; flush?: boolean; children: Snippet } = $props();
</script>

<div class="head" class:flush style:--cols={cols}>{@render children()}</div>

<style>
  /* The header rounds the top, so the list's own top edge is square and the header's bottom border is the list's top. */
  .head { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; margin-top: 12px; padding: 12px 14px; box-sizing: border-box; border: 1px solid var(--line); border-radius: var(--r-card) var(--r-card) 0 0; background: var(--panel); color: var(--mute); font-size: var(--fs-small); font-weight: 500; }
  .flush { margin-top: 0; }
  .head :global(input[type="checkbox"]) { flex: none; width: auto; accent-color: var(--brass); }
</style>
