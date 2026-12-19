<script lang="ts">
  import type { Snippet } from "svelte";
  import { cubicOut } from "svelte/easing";
  import { fade, fly } from "svelte/transition";

  /**
   * A modal: the backdrop, the box, a title, the body and a row of buttons. Escape calls `onclose` when it's given;
   * a dialog that must be answered leaves it out. `bare` drops the padding and gap for a body that lays itself out, heading
   * (with `id`) included. `animate` fades the backdrop and lifts the box in, then drops it away on close; the pages that
   * show a dialog from an `{#if}` of their own keep what it shows until it has gone (hence `|global`).
   */
  let {
    title,
    id = "dialog-title",
    width = 500,
    role = "alertdialog",
    bare = false,
    animate = false,
    onclose,
    children,
    actions,
  }: {
    title?: string;
    id?: string;
    width?: number;
    role?: "dialog" | "alertdialog";
    bare?: boolean;
    animate?: boolean;
    onclose?: () => void;
    children: Snippet;
    actions?: Snippet;
  } = $props();

  const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  const ms = $derived(animate && !still ? 180 : 0);
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose?.()} />

<div class="backdrop" role="presentation" transition:fade|global={{ duration: ms }}>
  <div
    class="dialog"
    in:fly|global={{ y: 40, duration: ms && 280, easing: cubicOut }}
    out:fly|global={{ y: 16, duration: ms, easing: cubicOut }}
    class:bare
    {role}
    aria-modal="true"
    aria-labelledby={title || bare ? id : undefined}
    tabindex="-1"
    style:width="min({width}px, 92vw)"
    {@attach (el) => {
      // A dialog that focuses its own field has already done it by now.
      if (!el.contains(document.activeElement)) el.focus();
    }}
  >
    <div class="face">
      {#if title}<h2 {id}>{title}</h2>{/if}
      {@render children()}
      {#if actions}<div class="actions">{@render actions()}</div>{/if}
    </div>
  </div>
</div>

<style>
  /* Above the sticky toolbars and tab bars (z-index 10 to 15). */
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  /* The edge is a frame, as on the Library's grid card: a rounded block of edge colour with 1px of padding around a face clipped to
     the inner curve (12px less the edge). A border on the curve thins at the corners and shows a dark gap over a busy page. */
  .dialog { display: flex; flex-direction: column; max-height: 90vh; padding: 1px; border-radius: 12px; background: var(--line); outline: none; }
  .face { display: grid; gap: 10px; min-height: 0; padding: 20px; overflow: auto; border-radius: 11px; background: var(--panel); clip-path: inset(0 round 11px); }
  .bare > .face { display: flex; flex-direction: column; gap: 0; padding: 0; }
  h2 { font-size: var(--fs-dialog); }
  .actions { display: flex; align-items: center; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
