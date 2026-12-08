<script lang="ts">
  import Toggle from "../ui/Toggle.svelte";

  let { checked, title, help, disabled = false, onchange }: { checked: boolean; title: string; help: string; disabled?: boolean; onchange: () => void } = $props();
</script>

<div class="sw" class:off={disabled}>
  <Toggle {checked} label={title} {disabled} {onchange} />
  <span>{title}<small>{help}</small></span>
</div>

<style>
  .sw { display: flex; gap: 10px; align-items: flex-start; }
  small { display: block; color: var(--mute); font-size: var(--fs-small); }
  .off { opacity: 0.45; }
</style>
