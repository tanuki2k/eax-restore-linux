<script lang="ts">
  import type { Snippet } from "svelte";

  /** The rows under a ListHead: a `li` each, laid out on the same `cols` grid. An `li` with class `span` takes the whole row. */
  let { cols, as = "ul", children }: { cols?: string; as?: "ul" | "div"; children: Snippet } = $props();
</script>

<svelte:element this={as} class="rows" style:--cols={cols}>{@render children()}</svelte:element>

<style>
  .rows { overflow: clip; margin: 0; padding: 0; border: 1px solid var(--line); border-top: 0; border-radius: 0 0 var(--r-card) var(--r-card); background: var(--panel); list-style: none; }
  .rows :global(li) { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; padding: 8px 14px; border-top: 1px solid var(--line); }
  .rows :global(li:first-child) { border-top: 0; }
  .rows :global(li.span) { display: block; }
  .rows :global(input[type="checkbox"]) { flex: none; width: auto; accent-color: var(--brass); }
  .rows :global(li > img), .rows :global(li > .noart) { flex: none; width: 34px; height: var(--h-ctl); border-radius: var(--r-btn); object-fit: cover; background: var(--panel2); }
  .rows :global(li > .noart) { display: grid; place-items: center; color: var(--mute); font-weight: 600; }
</style>
