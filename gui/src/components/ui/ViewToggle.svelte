<script lang="ts">
  /** The grid or list switch beside a page's filters. */
  let {
    value,
    gridLabel,
    listLabel,
    onchange,
  }: { value: "grid" | "list"; gridLabel: string; listLabel: string; onchange: (v: "grid" | "list") => void } = $props();
</script>

<div class="toggle">
  <button type="button" class:on={value === "grid"} onclick={() => onchange("grid")} aria-label={gridLabel} aria-pressed={value === "grid"}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z" /></svg>
  </button>
  <button type="button" class:on={value === "list"} onclick={() => onchange("list")} aria-label={listLabel} aria-pressed={value === "list"}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16" /></svg>
  </button>
</div>

<style>
  .toggle { display: flex; }
  button { display: grid; place-items: center; width: 40px; height: var(--h-ctl); border: 1px solid var(--line); border-left-width: 0; background: var(--panel); color: var(--mute); cursor: pointer; }
  button:first-child { border-left-width: 1px; border-radius: var(--r-btn) 0 0 var(--r-btn); }
  button:last-child { border-radius: 0 var(--r-btn) var(--r-btn) 0; }
  .on { background: var(--panel2); color: var(--text); }
  svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.7; }
</style>
