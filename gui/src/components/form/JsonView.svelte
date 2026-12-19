<script lang="ts">
  import { tokens } from "../../lib/form/highlight";

  /** A game file with its parts coloured. Editable, it's a see-through text box lying over the coloured copy. */
  let { value, editable = false, label = "", oninput }: { value: string; editable?: boolean; label?: string; oninput?: (v: string) => void } = $props();
</script>

<div class="json" class:editable>
  <pre aria-hidden={editable}>{#each tokens(value) as token}<span class="j-{token.kind}">{token.text}</span>{/each}{"\n"}</pre>
  {#if editable}
    <textarea spellcheck="false" aria-label={label} {value} oninput={(e) => oninput?.(e.currentTarget.value)}></textarea>
  {/if}
</div>

<style>
  .json { display: grid; min-width: 0; }
  /* Both layers share one cell and one set of text metrics, or the colours drift from the caret. The box grows with
     its text and the page does the scrolling, so there's no second scroll position to keep in step. */
  pre, textarea { grid-area: 1 / 1; min-width: 0; margin: 0; padding: 0; border: 0; font: var(--fs-code)/1.6 var(--mono); letter-spacing: 0; white-space: pre-wrap; overflow-wrap: anywhere; tab-size: 2; }
  .editable { border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .editable:focus-within { border-color: var(--brass); }
  .editable pre, .editable textarea { padding: 12px 14px; }
  textarea, textarea:focus-visible { width: 100%; height: 100%; overflow: hidden; resize: none; border: 0; box-shadow: none; background: transparent; color: transparent; caret-color: var(--text); }
  textarea::selection { background: color-mix(in srgb, var(--blue) 30%, transparent); }
  /* Prefixed: the form's own button classes are global and would box these up. */
  .json :global(.j-plain) { color: var(--text); }
  .json :global(.j-key) { color: var(--blue); }
  .json :global(.j-string) { color: var(--teal); }
  .json :global(.j-number) { color: var(--brass); }
  .json :global(.j-word) { color: var(--warn); }
</style>
