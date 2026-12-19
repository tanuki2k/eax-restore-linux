<script lang="ts">
  import type { Snippet } from "svelte";
  import IconButton from "./IconButton.svelte";
  import SearchBox from "./SearchBox.svelte";
  import Select from "./Select.svelte";

  /** What every tool's list starts with: search, a filter, a refresh button, then the column headers. Pinned at the top of the scrolling part. */
  let {
    query = $bindable(""),
    filter = $bindable("all"),
    choices,
    search,
    filterLabel,
    refreshLabel,
    onrefresh,
    refreshDisabled = false,
    banner,
    more,
    children,
  }: {
    query?: string;
    filter?: string;
    choices: { id: string; text: string }[];
    search: string;
    filterLabel: string;
    refreshLabel: string;
    onrefresh: () => void;
    refreshDisabled?: boolean;
    /** A message between the filter and the headers. */
    banner?: Snippet;
    /** Another dropdown, drawn before the filter. */
    more?: Snippet;
    /** The column headers. */
    children: Snippet;
  } = $props();
</script>

<div class="top">
  <div class="inner">
    <SearchBox bind:value={query} label={search} fluid />
    <div class="filters">
      {#if more}{@render more()}{/if}
      <Select label={filterLabel} value={filter} onchange={(id) => (filter = id)} {choices} />
      <IconButton icon="refresh" label={refreshLabel} disabled={refreshDisabled} onclick={onrefresh} />
    </div>
  </div>
  {#if banner}{@render banner()}{/if}
  {@render children()}
</div>

<style>
  /* The margins reach the page's padding (24px above, 28px beside) so the bar starts where it pins and doesn't slide up when scrolling
     begins, and the rows don't show past its edges. */
  .top { position: sticky; top: 0; z-index: 10; margin: -24px 0 0 -28px; padding: 24px 0 0 28px; background: var(--bg); }
  .inner { display: flex; flex-wrap: wrap; gap: 10px 16px; align-items: center; justify-content: space-between; }
  .filters { display: flex; gap: 8px; align-items: center; }
  /* The same width in every list, whatever it shows. */
  .filters :global(.rs) { width: min(150px, 100%); }
</style>
