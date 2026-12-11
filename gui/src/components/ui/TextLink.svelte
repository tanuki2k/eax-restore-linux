<script lang="ts">
  import type { Snippet } from "svelte";

  /** A button that reads as a link inside a sentence. */
  let { onclick, disabled = false, children }: { onclick: () => void; disabled?: boolean; children: Snippet } = $props();
</script>

<button type="button" {disabled} {onclick}>{@render children()}</button>

<style>
  button { height: auto; padding: 0; border: 0; background: none; color: var(--brass); font: inherit; text-decoration: underline; cursor: pointer; }
  button:disabled { opacity: 0.5; cursor: default; }
  button:hover:not(:disabled) { text-decoration-thickness: 2px; }
</style>
