<script lang="ts">
  import Button from "./ui/Button.svelte";
  let {
    message,
    ok,
    cancel,
    danger = false,
    onok,
    oncancel,
  }: { message: string; ok: string; cancel: string; danger?: boolean; onok: () => void; oncancel: () => void } = $props();
</script>

<div class="backdrop" role="presentation">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="confirm-text">
    <p id="confirm-text">{message}</p>
    <div class="actions">
      <Button onclick={oncancel}>{cancel}</Button>
      <Button kind={danger ? "danger" : "primary"} onclick={onok}>{ok}</Button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); z-index: 20; }
  .dialog { width: min(440px, 90vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 18px; }
</style>
