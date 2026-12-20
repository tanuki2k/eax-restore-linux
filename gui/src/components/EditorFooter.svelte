<script lang="ts">
  import { buildTag } from "../lib/editor";
  import { ed, rebuild } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  /** The bar under the profile editor's pages: the branch, what has changed since the last build, and the buttons that act on all of it. */
  let { onsubmit, unsaved = false }: { onsubmit: () => void; unsaved?: boolean } = $props();

  const changed = $derived(ed.rows.filter((r) => buildTag(r) !== null).length);
  const stale = $derived(ed.stale.length > 0);
  const ready = $derived(changed > 0 && !stale);
</script>

{#if ed.phase !== "preparing" && ed.phase !== "failed"}
  <footer>
    <span class="info">
      {#if ed.branch}{t.branch} <strong>{ed.branch}</strong>{/if}
      {#if ed.tools && changed > 0}<span class="sep">·</span><span class="changed">{t.changedSince(changed)}</span>{/if}
    </span>
    <span class="acts">
      {#if ed.tools}<Button kind={stale ? "primary" : "default"} disabled={ed.rebuilding} onclick={rebuild}>{ed.rebuilding ? t.rebuilding : t.rebuild}</Button>{/if}
      <Button kind={ready ? "primary" : "default"} disabled={unsaved} title={unsaved ? t.submitSaveFirst : ""} onclick={onsubmit}>{t.submit}</Button>
    </span>
  </footer>
{/if}

<style>
  /* Sits below the scrolling part, so the scrollbar ends above it. */
  footer { display: flex; gap: 12px; align-items: center; justify-content: space-between; box-sizing: border-box; height: var(--foot-h); padding: 0 28px; border-top: 1px solid var(--line); background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  footer :global(button) { height: 42px; padding: 0 20px; font-size: var(--fs-head); }
  .info strong { color: var(--text); font-weight: 500; }
  .sep { margin: 0 8px; }
  .changed { color: var(--brass); }
  .acts { display: flex; gap: 8px; }
</style>
