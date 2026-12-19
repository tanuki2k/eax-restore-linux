<script lang="ts">
  import type { Snippet } from "svelte";

  /** One labelled control inside a filter panel. */
  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div class="field"><span>{label}</span>{@render children()}</div>

<style>
  .field { display: grid; gap: 4px; }
  span { color: var(--mute); font-size: var(--fs-small); }
  .field :global(.rs) { width: 100%; }
</style>
