<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    kind = "default",
    disabled = false,
    type = "button",
    title,
    onclick,
    children,
  }: {
    kind?: "default" | "primary" | "danger";
    disabled?: boolean;
    type?: "button" | "submit";
    title?: string;
    onclick?: (e: MouseEvent) => void;
    children: Snippet;
  } = $props();
</script>

<button class={kind} {type} {disabled} {title} {onclick}>{@render children()}</button>

<style>
  button {
    height: var(--h-ctl);
    padding: 0 14px;
    border: 1px solid var(--line);
    border-radius: var(--r-btn);
    background: var(--panel);
    color: var(--text);
    font-size: var(--fs-medium);
    font-weight: 500;
    cursor: pointer;
    white-space: nowrap;
  }
  button:hover:not(:disabled) { background: var(--panel2); }
  .primary { background: var(--brass); border-color: var(--brass); color: var(--on-accent); font-weight: 600; }
  .primary:hover:not(:disabled) { background: var(--brass); filter: brightness(1.08); }
  .danger { color: var(--warn); }
  button:disabled { opacity: 0.5; cursor: default; }
</style>
