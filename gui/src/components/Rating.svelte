<script lang="ts">
  import { ratingLabel, type Rating } from "../lib/api";

  let { rating, bare = false, size = 14 }: { rating: Rating; bare?: boolean; size?: number } = $props();

  const icons: Record<Rating, string> = {
    verified: "M5 12l5 5 9-10",
    playable: "M12 4a8 8 0 100 16 8 8 0 000-16zM12 8v5",
    unsupported: "M12 4a8 8 0 100 16 8 8 0 000-16zM8 8l8 8",
    unknown: "M8.5 8.5a3.5 3.5 0 117 0c0 2.5-3.5 2.7-3.5 5.5M12 17.4v1.6",
  };
</script>

<span class="rating {rating}" title={bare ? ratingLabel(rating) : undefined}>
  <svg viewBox="0 0 24 24" aria-hidden="true" style="width: {size}px; height: {size}px"><path d={icons[rating]} /></svg>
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
