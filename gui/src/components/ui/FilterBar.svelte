<script lang="ts">
  import type { Snippet } from "svelte";
  import { library } from "../../lib/strings";

  /**
   * The filter row at the top of a list page, always one row: category pills on the left, then a Filters button and the page's
   * other controls (the view switch) on the right. The dropdowns live in the button's panel, so a narrow window never pushes them
   * onto a row of their own. `active` is how many filters are off their default; `onreset` puts them back.
   */
  let { pills, controls, panel, active = 0, onreset }: { pills: Snippet; controls?: Snippet; panel: Snippet; active?: number; onreset: () => void } = $props();
  let open = $state(false);
  let root: HTMLDivElement | undefined = $state();
</script>

<svelte:window
  onmousedown={(e) => { if (open && root && !root.contains(e.target as Node)) open = false; }}
  onkeydown={(e) => { if (open && e.key === "Escape" && !e.defaultPrevented) open = false; }}
/>

<div class="bar">
  <div class="pills">{@render pills()}</div>
  <div class="controls">
    <div class="menu" bind:this={root}>
      <button type="button" class="face" class:on={active > 0} aria-haspopup="dialog" aria-expanded={open} onclick={() => (open = !open)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 5h18l-7 8v6l-4-2v-4z" /></svg>
        {library.filters}{#if active > 0}<b>{active}</b>{/if}
      </button>
      {#if open}
        <div class="panel" role="dialog" aria-label={library.filters}>
          {@render panel()}
          {#if active > 0}<button type="button" class="reset" onclick={onreset}>{library.reset}</button>{/if}
        </div>
      {/if}
    </div>
    {#if controls}{@render controls()}{/if}
  </div>
</div>

<style>
  .bar { display: flex; gap: 10px; align-items: center; padding: 16px 28px; }
  .pills { display: flex; flex: 1 1 auto; flex-wrap: wrap; gap: 8px; min-width: 0; }
  .controls { display: flex; flex: none; gap: 10px; align-items: center; margin-left: auto; }
  .menu { position: relative; }
  .face { display: inline-flex; gap: 8px; align-items: center; height: var(--h-ctl); padding: 0 12px; border: 1px solid var(--line); border-radius: var(--r-btn); background: none; color: var(--text); font-size: var(--fs-medium); cursor: pointer; }
  .face:hover, .face[aria-expanded="true"] { border-color: var(--line-strong); background: var(--panel2); }
  .face.on { border-color: var(--brass-line); }
  svg { width: 15px; height: 15px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linejoin: round; }
  b { min-width: 18px; padding: 0 5px; border-radius: 99px; background: var(--brass); color: var(--bg); font-size: var(--fs-tiny); font-weight: 600; text-align: center; }
  .panel { position: absolute; z-index: 30; top: calc(100% + 6px); right: 0; display: grid; gap: 12px; width: min(260px, 80vw); padding: 14px; border: 1px solid var(--line-strong); border-radius: var(--r-card); background: var(--panel); box-shadow: 0 12px 32px rgb(0 0 0 / 0.35); }
  .reset { justify-self: start; padding: 0; border: 0; background: none; color: var(--blue); font-size: var(--fs-small); cursor: pointer; }
  .reset:hover { text-decoration: underline; }
</style>
