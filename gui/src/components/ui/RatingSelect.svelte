<script lang="ts">
  import type { Rating as R } from "../../lib/api";
  import { strings } from "../../lib/strings";
  import Rating from "../Rating.svelte";

  /** A dropdown for choosing a rating that shows each rating's icon, which a native list can't. `none` is the empty choice's text. */
  let {
    value = $bindable(""),
    none,
    label,
    onchange,
  }: { value?: string; none: string; label: string; onchange?: (v: string) => void } = $props();

  const choices = $derived([{ id: "", text: none }, ...(Object.keys(strings.rating) as R[]).map((id) => ({ id, text: strings.rating[id] }))]);
  let open = $state(false);
  let active = $state(0);
  let root: HTMLDivElement | undefined = $state();
  const current = $derived(choices.find((c) => c.id === value) ?? choices[0]);

  function show() {
    active = Math.max(0, choices.findIndex((c) => c.id === value));
    open = true;
  }
  function pick(id: string) {
    value = id;
    onchange?.(id);
    open = false;
  }
  function key(e: KeyboardEvent) {
    if (!open) {
      if (["ArrowDown", "ArrowUp", "Enter", " "].includes(e.key)) {
        e.preventDefault();
        show();
      }
      return;
    }
    if (e.key === "ArrowDown") active = Math.min(choices.length - 1, active + 1);
    else if (e.key === "ArrowUp") active = Math.max(0, active - 1);
    else if (e.key === "Enter" || e.key === " ") pick(choices[active].id);
    else if (e.key === "Escape" || e.key === "Tab") open = false;
    else return;
    e.preventDefault();
  }
  function away(e: MouseEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onmousedown={away} />

<div class="rs" bind:this={root}>
  <button type="button" class="face" aria-haspopup="listbox" aria-expanded={open} aria-label={label} onclick={() => (open ? (open = false) : show())} onkeydown={key}>
    {#if current.id}<Rating rating={current.id as R} bare size={16} />{/if}
    <span>{current.text}</span>
  </button>
  {#if open}
    <ul role="listbox" aria-label={label}>
      {#each choices as c, i (c.id)}
        <li role="option" aria-selected={c.id === value} class:on={i === active} onmouseenter={() => (active = i)} onmousedown={(e) => { e.preventDefault(); pick(c.id); }}>
          <span class="ic">{#if c.id}<Rating rating={c.id as R} bare size={16} />{/if}</span>
          {c.text}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .rs { position: relative; display: inline-block; }
  /* The same look as the page's other dropdowns (tokens.css), since a button doesn't get it. */
  .face { display: inline-flex; gap: 8px; align-items: center; box-sizing: border-box; width: 100%; height: 34px; padding: 0 30px 0 10px; border: 1px solid var(--line); border-radius: 8px; background-color: var(--panel); color: var(--text); font: inherit; line-height: 1.2; text-align: left; cursor: pointer;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 6'%3E%3Cpath d='M1 1l4 4 4-4' fill='none' stroke='%238a96a3' stroke-width='1.5' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E"); background-repeat: no-repeat; background-position: right 11px center; background-size: 10px 6px; }
  ul { position: absolute; z-index: 20; top: calc(100% + 4px); left: 0; min-width: 100%; margin: 0; padding: 4px; list-style: none; border: 1px solid var(--line-strong); border-radius: 8px; background: var(--panel); box-shadow: 0 10px 22px -10px #000c; }
  li { display: flex; gap: 8px; align-items: center; padding: 6px 10px; border-radius: 6px; white-space: nowrap; cursor: pointer; }
  li.on { background: var(--panel2); }
  li[aria-selected="true"] { color: var(--brass); }
  .ic { display: inline-flex; width: 16px; }
</style>
