<script lang="ts">
  import Button from "./ui/Button.svelte";
  import Dialog from "./ui/Dialog.svelte";
  let {
    message,
    ok,
    cancel,
    danger = false,
    onok,
    oncancel,
  }: { message: string; ok: string; cancel: string; danger?: boolean; onok: () => void; oncancel: () => void } = $props();
</script>

<Dialog width={440} onclose={oncancel}>
  <p>{message}</p>
  {#snippet actions()}
    <Button onclick={oncancel}>{cancel}</Button>
    <Button kind={danger ? "danger" : "primary"} onclick={onok}>{ok}</Button>
  {/snippet}
</Dialog>
