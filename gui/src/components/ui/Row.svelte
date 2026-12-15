<script lang="ts">
  import type { Snippet } from "svelte";

  /** `alts` are the other texts the hint can show; they sit unseen in the same cell, so the row stays as tall as the longest and nothing below it jumps. */
  let { label, hint, alts = [], labelFor, dataRow, children }: { label: string; hint?: string; alts?: string[]; labelFor?: string; dataRow?: string; children: Snippet } = $props();
</script>

<div class="row" data-row={dataRow}>
  <svelte:element this={labelFor ? "label" : "span"} for={labelFor} class="label" class:strong={!!hint}>{label}{#if hint}<small><span>{hint}</span>{#each alts as a}<span class="alt" aria-hidden="true">{a}</span>{/each}</small>{/if}</svelte:element>
  <div class="ctl">{@render children()}</div>
</div>

<style>
  .row { display: flex; flex-wrap: wrap; gap: 8px 16px; align-items: center; justify-content: space-between; padding: 9px 0; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .label { flex: 1 1 280px; min-width: 0; color: var(--mute); }
  .strong { color: var(--text); font-weight: 500; }
  small { display: grid; /* every text in one cell */ color: var(--mute); font-size: var(--fs-medium); font-weight: 400; }
  small > :global(span) { grid-area: 1 / 1; }
  .alt { visibility: hidden; }
  .ctl { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; justify-content: flex-end; max-width: 100%; margin-left: auto; }
</style>
