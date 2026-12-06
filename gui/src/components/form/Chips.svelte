<script lang="ts">
  let { options, selected, onchange }: { options: string[]; selected: string[]; onchange: (next: string[]) => void } = $props();

  function toggle(option: string, on: boolean) {
    // Keep the schema's order, whatever order they were ticked in.
    const next = options.filter((o) => (o === option ? on : selected.includes(o)));
    onchange(next);
  }
</script>

<div class="chips">
  {#each options as option}
    <label class="chip" class:on={selected.includes(option)}>
      <input type="checkbox" checked={selected.includes(option)} onchange={(e) => toggle(option, e.currentTarget.checked)} />
      <span>{option}</span>
    </label>
  {/each}
</div>

<style>
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { position: relative; display: inline-flex; align-items: center; padding: 4px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel); cursor: pointer; font-size: 13px; }
  .chip.on { border-color: var(--brass); color: var(--brass); }
  input { position: absolute; opacity: 0; pointer-events: none; }
  .chip:focus-within { outline: 2px solid var(--brass); outline-offset: 2px; }
</style>
