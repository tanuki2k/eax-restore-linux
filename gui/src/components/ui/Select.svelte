<script lang="ts">
  import type { Rating as R } from "../../lib/api";
  import Rating from "../Rating.svelte";

  export interface Choice {
    id: string;
    text: string;
    /** Draws this rating's icon beside the text. */
    rating?: R;
    title?: string;
  }

  /** A dropdown drawn in the theme's colours, since the system's own list ignores them. It can carry an icon on each choice. */
  let {
    value = "",
    choices,
    label,
    onchange,
    disabled = false,
    title,
  }: { value?: string; choices: Choice[]; label: string; onchange?: (v: string) => void; disabled?: boolean; title?: string } = $props();
  let open = $state(false);
  let active = $state(0);
  let root: HTMLDivElement | undefined = $state();
  const current = $derived(choices.find((c) => c.id === value) ?? choices[0] ?? { id: "", text: "" });

  function show() {
    active = Math.max(0, choices.findIndex((c) => c.id === value));
    open = true;
  }
  function pick(id: string) {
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
  <button type="button" class="face dropdown-face" {disabled} {title} aria-haspopup="listbox" aria-expanded={open} aria-label={label} onclick={() => (open ? (open = false) : show())} onkeydown={key}>
    {#if current.rating}<Rating rating={current.rating} bare size={16} />{/if}
    <span>{current.text}</span>
  </button>
  {#if open}
    <ul role="listbox" aria-label={label}>
      {#each choices as c, i (c.id)}
        <li role="option" aria-selected={c.id === value} class:on={i === active} title={c.title} onmouseenter={() => (active = i)} onmousedown={(e) => { e.preventDefault(); pick(c.id); }}>
          <span class="ic">{#if c.rating}<Rating rating={c.rating} bare size={16} />{/if}</span>
          {c.text}
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .rs { position: relative; display: inline-block; }
  /* The same look as the page's other dropdowns (tokens.css), since a button doesn't get it. */
  .face { display: inline-flex; gap: 8px; align-items: center; box-sizing: border-box; width: 100%; height: var(--h-ctl); padding: 0 30px 0 10px; border: 1px solid var(--line); border-radius: var(--r-input); background-color: var(--panel); color: var(--text); font: inherit; line-height: 1.2; text-align: left; cursor: pointer;
    background-image: url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 10 6'%3E%3Cpath d='M1 1l4 4 4-4' fill='none' stroke='%238a96a3' stroke-width='1.5' stroke-linecap='round' stroke-linejoin='round'/%3E%3C/svg%3E"); background-repeat: no-repeat; background-position: right 11px center; background-size: 10px 6px; }
  ul { max-height: 280px; overflow-y: auto; position: absolute; z-index: 20; top: calc(100% + 4px); left: 0; min-width: 100%; margin: 0; padding: 4px; list-style: none; border: 1px solid var(--line-strong); border-radius: var(--r-btn); background: var(--panel); box-shadow: 0 10px 22px -10px #000c; }
  li { display: flex; gap: 8px; align-items: center; padding: 6px 10px; border-radius: 6px; white-space: nowrap; cursor: pointer; }
  li.on { background: var(--panel2); }
  li[aria-selected="true"] { color: var(--brass); }
  .ic { display: inline-flex; width: 16px; }
  .ic:empty { display: none; }
  .face:disabled { opacity: 0.5; cursor: default; }
  .face span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
