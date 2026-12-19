<script lang="ts">
  /** A search field. Fixed width in a page header; `fluid` lets it share a row with other controls. */
  let { value = $bindable(""), label, fluid = false }: { value?: string; label: string; fluid?: boolean } = $props();
</script>

<input type="search" class:fluid placeholder={label} aria-label={label} bind:value />

<style>
  input { width: min(300px, 100%); }
  .fluid { flex: 0 1 360px; width: auto; min-width: 0; }
</style>
