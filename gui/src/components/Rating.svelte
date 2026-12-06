<script lang="ts">
  import { ratingLabel, type Rating } from "../lib/api";

  let { rating, bare = false }: { rating: Rating; bare?: boolean } = $props();

  const icons: Record<Rating, string> = {
    verified: "M5 12l5 5 9-10",
    playable: "M12 4a8 8 0 100 16 8 8 0 000-16zM12 8v5",
    unsupported: "M12 4a8 8 0 100 16 8 8 0 000-16zM8 8l8 8",
    unknown: "M12 4a8 8 0 100 16 8 8 0 000-16zM10 10a2 2 0 114 0c0 1.5-2 1.7-2 3M12 16.5v.1",
  };
</script>

<span class="rating {rating}" title={bare ? ratingLabel(rating) : undefined}>
  <svg viewBox="0 0 24 24" aria-hidden="true"><path d={icons[rating]} /></svg>
  {#if !bare}{ratingLabel(rating)}{/if}
</span>

<style>
  .rating {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    font-size: 12.5px;
    white-space: nowrap;
  }
  svg {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 2;
  }
  .verified { color: var(--blue); }
  .playable { color: var(--brass); }
  .unsupported { color: var(--red); }
  .unknown { color: var(--mute); }
</style>
