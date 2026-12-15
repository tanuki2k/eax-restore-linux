<script lang="ts">
  let { options, selected, names = {}, onchange }: { options: readonly string[]; selected: string[]; names?: Record<string, string>; onchange: (next: string[]) => void } = $props();

  function toggle(option: string, on: boolean) {
    // Keep the schema's order, whatever order they were ticked in. A value the schema doesn't list is kept too.
    const next = options.filter((o) => (o === option ? on : selected.includes(o)));
    onchange([...next, ...selected.filter((s) => !options.includes(s))]);
  }
</script>

<div class="chips">
  {#each options as option (option)}
    <label class="chip" class:on={selected.includes(option)}>
      <input type="checkbox" checked={selected.includes(option)} onchange={(e) => toggle(option, e.currentTarget.checked)} />
      <span>{names[option] ?? option}</span>
    </label>
  {/each}
</div>

<style>
  .chips { display: flex; flex-wrap: wrap; gap: 6px; }
  .chip { position: relative; display: inline-flex; align-items: center; padding: 4px 12px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel); color: var(--mute); cursor: pointer; font-size: var(--fs-medium); }
  .chip.on { border-color: var(--brass); color: var(--brass); }
  input { position: absolute; opacity: 0; pointer-events: none; }
  .chip:focus-within { outline: 2px solid var(--brass); outline-offset: 2px; }
</style>
