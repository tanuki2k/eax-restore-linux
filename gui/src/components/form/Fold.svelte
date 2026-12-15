<script lang="ts">
  import type { Snippet } from "svelte";

  /** Rarely used fields, closed until wanted. `force` opens it, for anything inside that must be seen. */
  let { summary, force, children }: { summary: string; force: boolean; children: Snippet } = $props();
  let open = $state(false);
  $effect.pre(() => {
    if (force) open = true;
  });
</script>

<details bind:open>
  <summary>{summary}</summary>
  <div>{@render children()}</div>
</details>

<style>
  summary { color: var(--mute); font-size: var(--fs-medium); cursor: pointer; }
  details[open] summary { margin-bottom: 14px; }
  div { display: grid; gap: 18px; }
</style>
