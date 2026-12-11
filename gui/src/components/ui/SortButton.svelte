<script lang="ts">
  import type { Snippet } from "svelte";

  let { active = false, descending = false, right = false, cls = "", label, onclick, children }: { active?: boolean; descending?: boolean; right?: boolean; cls?: string; label: string; onclick: () => void; children: Snippet } = $props();
</script>

<button type="button" class="{cls} sort" class:on={active} class:r={right} aria-label={label} {onclick}>
  {@render children()}{#if active}<span class="dir" aria-hidden="true">{descending ? "▼" : "▲"}</span>{/if}
</button>

<style>
  .sort { display: inline-flex; gap: 5px; align-items: center; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .r { justify-content: flex-end; }
  .sort:hover, .on { color: var(--text); }
  .dir { font-size: 9px; }
</style>
