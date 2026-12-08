<script lang="ts">
  import type { Snippet } from "svelte";

  /** A field nobody has filled in is a link until it's wanted. */
  let { shown, link, children }: { shown: boolean; link: string; children: Snippet } = $props();
  let wanted = $state(false);
</script>

{#if shown || wanted}
  {@render children()}
{:else}
  <button type="button" class="addlink" onclick={() => (wanted = true)}>+ {link}</button>
{/if}
