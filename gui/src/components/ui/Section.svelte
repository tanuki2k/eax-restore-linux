<script lang="ts">
  import type { Snippet } from "svelte";

  /** A titled block of a settings page. */
  let { title, children }: { title: string; children: Snippet } = $props();
</script>

<section>
  <h2>{title}</h2>
  {@render children()}
</section>

<style>
  section { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
</style>
