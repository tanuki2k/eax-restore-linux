<script lang="ts">
  import type { Snippet } from "svelte";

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
  <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    {#if icon === "refresh"}<path d="M21 12a9 9 0 1 1-2.64-6.36" /><path d="M21 3v6h-6" />{:else if icon === "add"}<path d="M12 5v14M5 12h14" />{:else if icon === "close"}<path d="M6 6l12 12M18 6L6 18" />{:else if icon === "collapse"}<path d="M9 5l7 7-7 7" />{/if}
  </svg>
  {#if children}{@render children()}{/if}
</button>

<style>
  button { display: grid; flex: none; place-items: center; width: var(--h-ctl); height: var(--h-ctl); padding: 0; border: 1px solid var(--line); border-radius: var(--r-btn); background: var(--panel); color: var(--text); cursor: pointer; }
  button:hover:not(:disabled), button:focus-visible { background: var(--panel2); }
  button:disabled { opacity: 0.5; cursor: default; }
  @media (prefers-reduced-motion: no-preference) { .spin svg { animation: turn 0.9s linear infinite; } }
  @keyframes turn { to { transform: rotate(360deg); } }
</style>
