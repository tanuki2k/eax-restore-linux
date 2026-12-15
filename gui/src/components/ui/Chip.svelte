<script lang="ts">
  import type { Snippet } from "svelte";

  let { on = false, onclick, children }: { on?: boolean; onclick?: () => void; children: Snippet } = $props();
</script>

<button type="button" class:on aria-pressed={on} {onclick}>{@render children()}</button>

<style>
  button { padding: 5px 13px; border: 1px solid var(--line); border-radius: 99px; background: none; white-space: nowrap; color: var(--mute); font-size: var(--fs-medium); cursor: pointer; }
  button:hover { color: var(--text); }
  button.on { border-color: var(--line-strong); background: var(--panel2); color: var(--text); }
</style>
