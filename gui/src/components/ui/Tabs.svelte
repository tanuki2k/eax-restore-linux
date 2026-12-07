<script lang="ts">
  let { tabs, active = $bindable(), onchange }: { tabs: { id: string; label: string; count?: number }[]; active: string; onchange?: (id: string) => void } = $props();
</script>

<div class="tabs" role="tablist">
  {#each tabs as t}
    <button role="tab" aria-selected={active === t.id} class:on={active === t.id} onclick={() => { active = t.id; onchange?.(t.id); }}>{t.label}{#if t.count}<span class="count">{t.count}</span>{/if}</button>
  {/each}
</div>

<style>
  .tabs { display: flex; gap: 22px; border-bottom: 1px solid var(--line); }
  button { margin-bottom: -1px; padding: 10px 0; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--mute); font-weight: 500; cursor: pointer; }
  .count { margin-left: 6px; color: var(--dim); }
  button.on { border-bottom-color: var(--brass); color: var(--text); }
</style>
