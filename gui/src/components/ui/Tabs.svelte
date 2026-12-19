<script lang="ts">
  import type { IconName } from "../../lib/icons";
  import Icon from "./Icon.svelte";
  let { tabs, active = $bindable(), onchange }: { tabs: { id: string; label: string; icon?: IconName; count?: number; edited?: boolean; problem?: boolean }[]; active: string; onchange?: (id: string) => void } = $props();
</script>

<div class="tabs" role="tablist">
  {#each tabs as t}
    <button role="tab" aria-selected={active === t.id} class:on={active === t.id} onclick={() => { active = t.id; onchange?.(t.id); }}>{#if t.icon}<Icon name={t.icon} />{/if}{t.label}{#if t.count}<span class="count">{t.count}</span>{/if}{#if t.edited}<i class="dot edited" aria-hidden="true"></i>{/if}{#if t.problem}<i class="dot problem" aria-hidden="true"></i>{/if}</button>
  {/each}
</div>

<style>
  .tabs { display: flex; gap: 22px; overflow-x: auto; scrollbar-width: none; border-bottom: 1px solid var(--line); }
  button { flex: none; padding: 10px 0; white-space: nowrap; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--mute); font-weight: 500; cursor: pointer; }
  button :global(svg) { margin-right: 7px; vertical-align: -3px; }
  button.on :global(svg) { color: var(--brass); }
  .dot { margin-left: 7px; }
  .count { margin-left: 6px; color: var(--dim); }
  button.on { border-bottom-color: var(--brass); color: var(--text); }
</style>
