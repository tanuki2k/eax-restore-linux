<script lang="ts">
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  /** A square button holding an icon: refresh, add, close. `spin` turns a refresh icon while it works. */
  let {
    label,
    icon,
    spin = false,
    disabled = false,
    onclick,
    children,
  }: { label: string; icon?: "refresh" | "add" | "close" | "collapse"; spin?: boolean; disabled?: boolean; onclick: () => void; children?: Snippet } = $props();
</script>

<button type="button" class:spin aria-label={label} title={label} {disabled} {onclick}>
  {#if icon}<Icon name={icon} stroke={2} />{/if}
  {#if children}{@render children()}{/if}
</button>

<style>
  button { display: grid; flex: none; place-items: center; width: var(--h-ctl); height: var(--h-ctl); padding: 0; border: 1px solid var(--line); border-radius: var(--r-btn); background: var(--panel); color: var(--text); cursor: pointer; }
  button:hover:not(:disabled), button:focus-visible { background: var(--panel2); }
  button:disabled { opacity: 0.5; cursor: default; }
  @media (prefers-reduced-motion: no-preference) { .spin :global(svg) { animation: turn 0.9s linear infinite; } }
  @keyframes turn { to { transform: rotate(360deg); } }
</style>
