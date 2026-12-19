<script lang="ts">
  import type { IconName } from "../../lib/icons";
  import Icon from "./Icon.svelte";
  // Controlled: the parent owns `value` and changes it when the choice has really been made.
  let { options, value, label, compact = false, onchange }: { options: { id: string; label: string; icon?: IconName }[]; value: string; label: string; compact?: boolean; onchange?: (id: string) => void } = $props();
</script>

<div class="seg" class:compact role="radiogroup" aria-label={label}>
  {#each options as o}
    <button type="button" role="radio" aria-checked={value === o.id} class:on={value === o.id} onclick={() => onchange?.(o.id)}>{#if o.icon}<Icon name={o.icon} size={14} />{/if}{o.label}</button>
  {/each}
</div>

<style>
  .seg { display: inline-flex; border: 1px solid var(--line); border-radius: var(--r-btn); overflow: hidden; background: var(--panel); }
  button { display: inline-flex; gap: 7px; align-items: center; padding: 6px 14px; border: 0; border-left: 1px solid var(--line); background: none; color: var(--mute); font-size: var(--fs-medium); white-space: nowrap; cursor: pointer; }
  .compact button { padding: 3px 11px; font-size: var(--fs-small); }
  button:first-child { border-left: 0; }
  button.on { background: var(--brass); color: var(--on-accent); font-weight: 600; }
  button:focus-visible { outline-offset: -2px; }
</style>
