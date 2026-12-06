<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { moveItem } from "../../lib/form/settings";
  import { editorText } from "../../lib/strings";

  let {
    items,
    blank,
    addLabel,
    reorder = false,
    row,
    onchange,
  }: {
    items: T[];
    blank: T;
    addLabel: string;
    reorder?: boolean;
    row: Snippet<[T, (next: T) => void, number]>;
    onchange: (items: T[]) => void;
  } = $props();
  const t = editorText.form;

  const update = (i: number, next: T) => onchange(items.map((x, j) => (j === i ? next : x)));
</script>

<div class="list">
  {#each items as item, i}
    <div class="item">
      <div class="body">{@render row(item, (next) => update(i, next), i)}</div>
      {#if reorder}
        <button class="icon" title={t.moveUp} aria-label={t.moveUp} disabled={i === 0} onclick={() => onchange(moveItem(items, i, -1))}>↑</button>
        <button class="icon" title={t.moveDown} aria-label={t.moveDown} disabled={i === items.length - 1} onclick={() => onchange(moveItem(items, i, 1))}>↓</button>
      {/if}
      <button class="icon" title={t.removeItem} aria-label={t.removeItem} onclick={() => onchange(items.filter((_, j) => j !== i))}>✕</button>
    </div>
  {/each}
  <button class="add" onclick={() => onchange([...items, structuredClone(blank)])}>+ {addLabel}</button>
</div>

<style>
  .list { display: grid; gap: 6px; flex: 1; min-width: 0; }
  .item { display: flex; gap: 6px; align-items: flex-start; }
  .body { flex: 1; min-width: 0; display: flex; gap: 6px; }
  .body :global(input), .body :global(select) { flex: 1; min-width: 0; padding: 6px 9px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); color: var(--text); font: inherit; }
  .body :global(input.bad) { border-color: var(--red); }
  .icon, .add { padding: 5px 9px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel2); color: var(--text); cursor: pointer; }
  .icon:disabled { opacity: 0.4; cursor: default; }
  .add { justify-self: start; }
</style>
