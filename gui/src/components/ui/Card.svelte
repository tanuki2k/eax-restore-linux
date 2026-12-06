<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, children }: { title?: string; children: Snippet } = $props();
</script>

<section>
  {#if title}<h3>{title}</h3>{/if}
  {@render children()}
</section>

<style>
  section { padding: 18px 20px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  h3 { margin-bottom: 12px; font-size: var(--fs-head); font-weight: 600; }
</style>
