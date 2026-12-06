<script lang="ts">
  import type { GameCard } from "../lib/api";
  import { library } from "../lib/strings";
  import { storeLabel } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Rating from "./Rating.svelte";
  import StatusBadge from "./StatusBadge.svelte";
  import Button from "./ui/Button.svelte";

  let {
    game,
    layout,
    onstar,
    onopen,
  }: { game: GameCard; layout: "grid" | "list"; onstar: (g: GameCard) => void; onopen: (g: GameCard) => void } = $props();

  const meta = $derived([game.year, game.store ? storeLabel(game.store) : ""].filter(Boolean).join(" · "));
</script>

{#snippet star()}
  <button class="star" class:on={game.favourite} onclick={() => onstar(game)} disabled={!game.favourite_key}
    aria-label={game.favourite ? library.unstar : library.star} aria-pressed={game.favourite}>{game.favourite ? "★" : "☆"}</button>
{/snippet}

{#if layout === "grid"}
  <article class="card">
    <button class="open" onclick={() => onopen(game)} aria-label={game.name}>
      <Cover art={game.art} name={game.name} height="150px" />
    </button>
    <div class="body">
      <div class="title" title={game.name}>{game.name}</div>
      <div class="meta">{meta}</div>
      <Rating rating={game.rating} />
      <StatusBadge status={game.status} />
    </div>
    <div class="over">{@render star()}</div>
  </article>
{:else}
  <div class="row">
    {@render star()}
    <button class="name" onclick={() => onopen(game)} title={game.name}>
      <span class="thumb"><Cover art={game.art} name="" height="34px" /></span>
      <span class="text">{game.name}</span>
    </button>
    <span class="meta">{game.year}</span>
    <span class="meta">{game.store ? storeLabel(game.store) : ""}</span>
    <Rating rating={game.rating} />
    <StatusBadge status={game.status} />
    <span class="act"><Button onclick={() => onopen(game)}>{game.status === "enabled" ? library.open : game.status === "ready" ? library.install : library.view}</Button></span>
  </div>
{/if}

<style>
  .card { position: relative; overflow: hidden; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .open { display: block; width: 100%; padding: 0; border: 0; background: none; cursor: pointer; }
  .body { display: grid; gap: 9px; padding: 12px 13px 14px; }
  .title { overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
  .meta { color: var(--mute); font-size: var(--fs-small); }
  .over { position: absolute; top: 10px; right: 10px; }
  .over .star { background: #0b0f12cc; }
  .star { width: 28px; height: 28px; padding: 0; border: 0; border-radius: 7px; background: none; color: var(--mute); font-size: 15px; cursor: pointer; }
  .star.on { color: var(--brass); }
  .star:disabled { opacity: 0.3; cursor: default; }
  .row { display: grid; grid-template-columns: 32px minmax(0, 2.2fr) 60px 90px 120px 150px 90px; gap: 12px; align-items: center; padding: 10px 14px; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .name { display: flex; gap: 12px; align-items: center; min-width: 0; padding: 0; border: 0; background: none; font-weight: 500; text-align: left; cursor: pointer; }
  .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .thumb { flex: none; width: 34px; height: 34px; overflow: hidden; border-radius: 6px; }
  .act { justify-self: end; }
</style>
