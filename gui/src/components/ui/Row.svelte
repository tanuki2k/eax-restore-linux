<script lang="ts">
  import type { Snippet } from "svelte";

  let { label, hint, labelFor, dataRow, children }: { label: string; hint?: string; labelFor?: string; dataRow?: string; children: Snippet } = $props();
</script>

<div class="row" data-row={dataRow}>
  <svelte:element this={labelFor ? "label" : "span"} for={labelFor} class="label" class:strong={!!hint}>{label}{#if hint}<small>{hint}</small>{/if}</svelte:element>
  <div class="ctl">{@render children()}</div>
</div>

<style>
  .row { display: flex; flex-wrap: wrap; gap: 8px 16px; align-items: center; justify-content: space-between; padding: 9px 0; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .label { flex: 1 1 280px; min-width: 0; color: var(--mute); }
  .strong { color: var(--text); font-weight: 500; }
  small { display: block; color: var(--mute); font-size: 13px; font-weight: 400; }
  .ctl { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; justify-content: flex-end; max-width: 100%; margin-left: auto; }
</style>
