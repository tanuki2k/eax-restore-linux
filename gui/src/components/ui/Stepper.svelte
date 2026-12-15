<script lang="ts">
  let { steps, current }: { steps: string[]; current: number } = $props();
</script>

<ol>
  {#each steps as s, i}
    {#if i > 0}<hr />{/if}
    <li class:on={i === current} class:done={i < current} aria-current={i === current ? "step" : undefined}>
      <span class="n">{i < current ? "✓" : i + 1}</span>{s}
    </li>
  {/each}
</ol>

<style>
  ol { display: flex; gap: 10px; align-items: center; margin-bottom: 20px; padding: 0; color: var(--mute); font-size: var(--fs-medium); list-style: none; }
  li { display: flex; gap: 8px; align-items: center; }
  .n { display: grid; place-items: center; width: 22px; height: 22px; border: 1px solid var(--line); border-radius: 50%; font-size: var(--fs-small); }
  .on { color: var(--text); }
  .on .n { border-color: var(--brass); background: var(--brass); color: var(--on-accent); font-weight: 600; }
  .done .n { border-color: var(--teal-line); background: var(--teal-bg); color: var(--teal); }
  hr { flex: 0 0 28px; border: 0; border-top: 1px solid var(--line); }
</style>
