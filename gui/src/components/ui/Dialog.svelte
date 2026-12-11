<script lang="ts">
  import type { Snippet } from "svelte";

  /**
   * A modal: the backdrop, the box, a title, the body and a row of buttons. Escape calls `onclose` when it's given;
   * a dialog that must be answered leaves it out. `bare` drops the padding and gap for a body that lays itself out.
   */
  let {
    title,
    id = "dialog-title",
    width = 500,
    role = "alertdialog",
    bare = false,
    onclose,
    children,
    actions,
  }: {
    title?: string;
    id?: string;
    width?: number;
    role?: "dialog" | "alertdialog";
    bare?: boolean;
    onclose?: () => void;
    children: Snippet;
    actions?: Snippet;
  } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose?.()} />

<div class="backdrop" role="presentation">
  <div
    class="dialog"
    class:bare
    {role}
    aria-modal="true"
    aria-labelledby={title ? id : undefined}
    tabindex="-1"
    style:width="min({width}px, 92vw)"
    {@attach (el) => {
      // A dialog that focuses its own field has already done it by now.
      if (!el.contains(document.activeElement)) el.focus();
    }}
  >
    {#if title}<h2 {id}>{title}</h2>{/if}
    {@render children()}
    {#if actions}<div class="actions">{@render actions()}</div>{/if}
  </div>
</div>

<style>
  /* Above the sticky toolbars and tab bars (z-index 10 to 15). */
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { display: grid; gap: 10px; max-height: 90vh; padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); outline: none; }
  .dialog.bare { display: flex; flex-direction: column; gap: 0; padding: 0; }
  h2 { font-size: 16px; }
  .actions { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
