<script lang="ts" generics="T">
  import type { Snippet } from "svelte";
  import { moveItem } from "../../lib/form/settings";
  import { editorText } from "../../lib/strings";

  let {
    items,
    blank,
    addLabel,
    reorder = false,
    numbered = false,
    row,
    onchange,
  }: {
    items: T[];
    blank: T;
    addLabel: string;
    reorder?: boolean;
    /** A number before each row, for a list that is a sequence. */
    numbered?: boolean;
    row: Snippet<[T, (next: T) => void, number]>;
    onchange: (items: T[]) => void;
  } = $props();
  const t = editorText.form;

  const update = (i: number, next: T) => onchange(items.map((x, j) => (j === i ? next : x)));
</script>

<div class="list">
  {#each items as item, i}
    <div class="item">
      {#if numbered}<span class="n" aria-hidden="true">{i + 1}.</span>{/if}
      <div class="body">{@render row(item, (next) => update(i, next), i)}</div>
      {#if reorder && items.length > 1}
        <button class="plain" type="button" title={t.moveUp} aria-label={t.moveUp} disabled={i === 0} onclick={() => onchange(moveItem(items, i, -1))}>↑</button>
        <button class="plain" type="button" title={t.moveDown} aria-label={t.moveDown} disabled={i === items.length - 1} onclick={() => onchange(moveItem(items, i, 1))}>↓</button>
      {/if}
      <button class="plain" type="button" title={t.removeItem} aria-label={t.removeItem} onclick={() => onchange(items.filter((_, j) => j !== i))}>✕</button>
    </div>
  {/each}
  <button class="addlink" type="button" onclick={() => onchange([...items, structuredClone(blank)])}>+ {addLabel}</button>
</div>

<style>
  .list { display: grid; gap: 6px; flex: 1; min-width: 0; }
  .item { display: flex; gap: 6px; align-items: flex-start; }
  .n { flex: none; width: 2ch; padding-top: 7px; text-align: right; color: var(--mute); font-variant-numeric: tabular-nums; }
  .body { flex: 1; min-width: 0; display: flex; gap: 6px; }
  .body :global(input), .body :global(textarea) { flex: 1; min-width: 0; }
  .body :global(.rs) { flex: none; width: 230px; }
  .body :global(input.bad) { border-color: var(--red); }
  @container page (max-width: 640px) {
    .body { flex-wrap: wrap; }
    .body :global(.rs) { width: 100%; }
  }
</style>
