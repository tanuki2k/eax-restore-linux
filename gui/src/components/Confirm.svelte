<script lang="ts">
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
      <button onclick={oncancel}>{cancel}</button>
      <button class="primary" class:danger onclick={onok}>{ok}</button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); z-index: 20; }
  .dialog { width: min(440px, 90vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 18px; }
  button { padding: 7px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); cursor: pointer; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .primary.danger { background: var(--red); border-color: var(--red); }
</style>
