<script lang="ts">
  import type { IconName } from "../../lib/icons";
  import Icon from "../ui/Icon.svelte";
  type Option = { id: string; label: string; icon?: IconName; note?: string; count?: number; edited?: boolean; problem?: boolean; disabled?: boolean; title?: string };
  let { options, value, onchange }: { options: Option[]; value: string; onchange: (id: string) => void } = $props();
</script>

<div class="subtabs" role="tablist">
  {#each options as o (o.id)}
    <button type="button" role="tab" aria-selected={o.id === value} class:on={o.id === value} disabled={o.disabled} title={o.title} onclick={() => onchange(o.id)}>
      {#if o.icon}<Icon name={o.icon} />{/if}
      {o.label}
      {#if o.note}<small>{o.note}</small>{/if}
      {#if o.count !== undefined}<small>{o.count}</small>{/if}
      {#if o.edited}<i class="dot edited" aria-hidden="true"></i>{/if}
      {#if o.problem}<i class="dot problem" aria-hidden="true"></i>{/if}
    </button>
  {/each}
</div>

<style>
  .subtabs { display: inline-flex; gap: 2px; max-width: 100%; margin-top: 18px; padding: 3px; overflow-x: auto; scrollbar-width: none; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  button { display: inline-flex; flex: none; gap: 7px; align-items: center; padding: 6px 16px; border: 0; border-radius: var(--r-input); background: none; color: var(--mute); white-space: nowrap; cursor: pointer; }
  .on :global(svg) { color: var(--brass); }
  .on { background: var(--panel2); color: var(--text); box-shadow: inset 0 0 0 1px var(--line-strong); }
  button:disabled { opacity: 0.4; cursor: default; }
  small { color: var(--dim); }
</style>
