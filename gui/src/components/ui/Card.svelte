<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, children, ...rest }: { title?: string; children: Snippet; [attr: string]: unknown } = $props();
</script>

<section {...rest}>
  {#if title}<h3>{title}</h3>{/if}
  {@render children()}
</section>

<style>
  section { min-width: 0; padding: 18px 20px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  h3 { margin-bottom: 12px; font-size: var(--fs-head); font-weight: 600; }
</style>
