<script lang="ts">
  import type { IconName } from "../../lib/icons";
  import Icon from "./Icon.svelte";
  let { tabs, active = $bindable(), onchange }: { tabs: { id: string; label: string; icon?: IconName; count?: number; edited?: boolean; problem?: boolean }[]; active: string; onchange?: (id: string) => void } = $props();

  // When the tabs don't fit, the ones you're not on shrink to their icons (the name stays as a tooltip), so none is cut off or hidden by scrolling.
  let list: HTMLDivElement | undefined = $state();
  let compact = $state(false);
  let fullWidth = 0;
  $effect(() => {
    void tabs;
    const el = list;
    if (!el) return;
    compact = false;
    fullWidth = 0;
    const fit = () => {
      if (!compact && el.scrollWidth > el.clientWidth + 1 && tabs.some((t) => t.icon)) {
        fullWidth = el.scrollWidth;
        compact = true;
      } else if (compact && el.clientWidth >= fullWidth) {
        compact = false;
      }
    };
    const watch = new ResizeObserver(fit);
    watch.observe(el);
    queueMicrotask(fit);
    return () => watch.disconnect();
  });
</script>

<div class="tabs" role="tablist" bind:this={list}>
  {#each tabs as t}
    <button role="tab" aria-selected={active === t.id} class:on={active === t.id} class:iconly={compact && !!t.icon && active !== t.id} title={compact && t.icon && active !== t.id ? t.label : undefined} aria-label={compact && t.icon && active !== t.id ? t.label : undefined} onclick={() => { active = t.id; onchange?.(t.id); }}>{#if t.icon}<Icon name={t.icon} />{/if}<span class="lbl">{t.label}</span>{#if t.count}<span class="count">{t.count}</span>{/if}{#if t.edited}<i class="dot edited" aria-hidden="true"></i>{/if}{#if t.problem}<i class="dot problem" aria-hidden="true"></i>{/if}</button>
  {/each}
</div>

<style>
  .tabs { display: flex; gap: 22px; overflow-x: auto; scrollbar-width: none; border-bottom: 1px solid var(--line); }
  button { flex: none; padding: 10px 0; white-space: nowrap; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--mute); font-weight: 500; cursor: pointer; }
  button :global(svg) { margin-right: 7px; vertical-align: -3px; }
  button.on :global(svg) { color: var(--brass); }
  button.iconly .lbl, button.iconly .count { display: none; }
  button.iconly :global(svg) { margin-right: 0; }
  .dot { margin-left: 7px; }
  .count { margin-left: 6px; color: var(--dim); }
  button.on { border-bottom-color: var(--brass); color: var(--text); }
</style>
