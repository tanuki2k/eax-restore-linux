<script lang="ts">
  import type { Snippet } from "svelte";

  /** A tool's bottom toolbar, drawn in the page's footer below the scrolling part so the scrollbar stops above it. */
  let { children }: { children: Snippet } = $props();
</script>

<div class="footer">
  <div class="row">
    <div class="content">{@render children()}</div>
    <div class="gap"></div>
  </div>
</div>

<style>
  .footer { padding: 12px 28px; border-top: 1px solid var(--line); background: var(--bg); }
  /* The same split as ToolSplit, so the buttons end where the list does. */
  .row { display: flex; flex-wrap: wrap; gap: 0 22px; }
  .content { display: flex; flex: 1 1 560px; flex-wrap: wrap; gap: 12px; align-items: center; justify-content: space-between; min-width: 0; }
  .gap { flex: 1 1 300px; max-width: 360px; }
</style>
