<script lang="ts">
  import type { Snippet } from "svelte";

  let { label, children }: { label: string; children: Snippet } = $props();
</script>

<div class="row">
  <span class="label">{label}</span>
  <div class="ctl">{@render children()}</div>
</div>

<style>
  .row { display: flex; gap: 16px; align-items: center; justify-content: space-between; padding: 9px 0; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .label { color: var(--mute); }
  .ctl { display: flex; gap: 10px; align-items: center; min-width: 0; }
</style>
