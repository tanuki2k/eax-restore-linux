<script lang="ts">
  import type { Snippet } from "svelte";

  let { label, hint, children }: { label: string; hint?: string; children: Snippet } = $props();
</script>

<label>
  <span class="label">{label}{#if hint}<small>{hint}</small>{/if}</span>
  <div class="ctl">{@render children()}</div>
</label>

<style>
  label { display: grid; grid-template-columns: 180px minmax(0, 1fr); gap: 16px; align-items: center; padding: 7px 0; }
  .label { color: var(--mute); }
  small { display: block; font-size: var(--fs-small); }
  .ctl { min-width: 0; }
  .ctl :global(input), .ctl :global(select), .ctl :global(textarea) { width: 100%; }
  .ctl :global(.rs) { display: block; width: 100%; }
</style>
