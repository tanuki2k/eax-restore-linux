<script lang="ts">
  import type { GameCard } from "../lib/api";
  import { library } from "../lib/strings";
  import { storeLabel } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Rating from "./Rating.svelte";
  import StatusBadge from "./StatusBadge.svelte";

  let {
    game,
    layout,
    onstar,
    onopen,
  }: { game: GameCard; layout: "grid" | "list"; onstar: (g: GameCard) => void; onopen: (g: GameCard) => void } = $props();

  const meta = $derived([game.year, game.store ? storeLabel(game.store) : ""].filter(Boolean).join(" · "));
</script>

{#if layout === "grid"}
  <article class="card">
    <button class="open" onclick={() => onopen(game)} aria-label={game.name}>
      <Cover art={game.art} name={game.name} />
    </button>
    <div class="body">
      <div class="title">{game.name}</div>
      <div class="meta">{meta}</div>
      <Rating rating={game.rating} />
      <StatusBadge status={game.status} />
    </div>
    <button class="star" class:on={game.favourite} onclick={() => onstar(game)} disabled={!game.favourite_key}
      aria-label={game.favourite ? library.unstar : library.star} aria-pressed={game.favourite}>★</button>
  </article>
{:else}
  <div class="row">
    <button class="name" onclick={() => onopen(game)}>{game.name}</button>
    <span class="meta">{meta}</span>
    <Rating rating={game.rating} />
    <StatusBadge status={game.status} />
    <button class="star" class:on={game.favourite} onclick={() => onstar(game)} disabled={!game.favourite_key}
      aria-label={game.favourite ? library.unstar : library.star} aria-pressed={game.favourite}>★</button>
  </div>
{/if}

<style>
  .card {
    position: relative;
    overflow: hidden;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);
  }
  .open {
    display: block;
    width: 100%;
    padding: 0;
    border: 0;
    background: none;
    cursor: pointer;
  }
  .body {
    display: grid;
    gap: 6px;
    padding: 10px 12px 12px;
  }
  .title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .meta {
    color: var(--mute);
    font-size: 12.5px;
  }
  .star {
    position: absolute;
    top: 8px;
    right: 8px;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 50%;
    background: #0b0f12cc;
    color: var(--mute);
    cursor: pointer;
  }
  .star.on { color: var(--brass); }
  .star:disabled { opacity: 0.3; cursor: default; }
  .row {
    display: grid;
    grid-template-columns: 1fr 140px 120px 150px 32px;
    gap: 12px;
    align-items: center;
    padding: 8px 12px;
    border-bottom: 1px solid var(--line);
  }
  .row .star {
    position: static;
    background: none;
  }
  .name {
    border: 0;
    background: none;
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }
</style>
