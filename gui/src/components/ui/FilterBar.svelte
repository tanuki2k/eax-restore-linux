<script lang="ts">
  import type { Snippet } from "svelte";

  /** The filter row at the top of a list page: pills on the left, dropdowns and the view switch on the right. In a narrow window the controls drop to a row of their own, so nothing squeezes or overlaps. */
  let { pills, controls }: { pills: Snippet; controls: Snippet } = $props();
</script>

<div class="bar">
  <div class="pills">{@render pills()}</div>
  <div class="controls">{@render controls()}</div>
</div>

<style>
  .bar { display: flex; flex-wrap: wrap; gap: 12px 10px; align-items: center; padding: 16px 28px; }
  .pills { display: flex; flex: 1 1 auto; flex-wrap: wrap; gap: 8px; }
  .controls { display: flex; flex: 0 1 auto; gap: 10px; align-items: center; margin-left: auto; }
  /* The dropdowns share the row and give way a little in a narrow window, but never below what their longest choice needs. */
  .controls :global(.rs) { flex: 1 1 130px; min-width: 120px; max-width: 170px; }
</style>
