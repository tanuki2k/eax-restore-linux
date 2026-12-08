<script lang="ts">
  // Controlled: the parent owns `checked` and changes it when the change has really happened.
  let { checked, label, id, disabled = false, onchange }: { checked: boolean; label: string; id?: string; disabled?: boolean; onchange?: () => void } = $props();
</script>

<button type="button" role="switch" {id} class:on={checked} aria-checked={checked} aria-label={label} {disabled} onclick={() => onchange?.()}></button>

<style>
  button { position: relative; flex: none; width: 36px; height: 20px; padding: 0; border: 0; border-radius: 99px; background: var(--line-strong); cursor: pointer; }
  button::after { content: ""; position: absolute; top: 3px; left: 3px; width: 14px; height: 14px; border-radius: 50%; background: var(--mute); transition: left 0.12s; }
  button:disabled { opacity: 0.5; cursor: default; }
  button.on { background: var(--teal); }
  button.on::after { left: 19px; background: var(--on-accent); }
</style>
