<script lang="ts">
  import Rating from "../Rating.svelte";
  import type { Rating as R } from "../../lib/api";

  /** A radio or tick box drawn as a card, with a line saying what picking it means. */
  let {
    on,
    title,
    help,
    box = false,
    disabled = false,
    rating,
    onclick,
  }: { on: boolean; title: string; help: string; box?: boolean; disabled?: boolean; rating?: R; onclick: () => void } = $props();
</script>

<button type="button" role={box ? "checkbox" : "radio"} aria-checked={on} class:on class:box {disabled} {onclick}>
  <i aria-hidden="true">{box && on ? "✓" : ""}</i>
  <span>
    <b>{#if rating}<Rating {rating} bare size={15} />{/if}{title}</b>
    <small>{help}</small>
  </span>
</button>

<style>
  button { display: grid; grid-template-columns: 18px 1fr; gap: 10px; align-items: start; width: 100%; padding: 10px 12px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); text-align: left; cursor: pointer; }
  i { width: 16px; height: 16px; margin-top: 2px; border: 1px solid var(--line-strong); border-radius: 99px; font-size: 11px; font-style: normal; }
  .box i { display: grid; place-items: center; border-radius: 4px; }
  b { display: flex; gap: 6px; align-items: center; font-weight: 500; }
  small { display: block; color: var(--mute); font-size: var(--fs-small); line-height: 1.45; }
  .on { border-color: var(--brass); background: var(--brass-bg); }
  .on i { border: 5px solid var(--brass); }
  .box.on i { border: 0; background: var(--brass); color: var(--on-accent); }
  button:disabled { opacity: 0.45; cursor: default; }
</style>
