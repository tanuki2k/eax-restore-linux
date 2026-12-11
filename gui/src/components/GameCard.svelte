<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { Snippet } from "svelte";
  import type { GameCard } from "../lib/api";
  import { editorText, library } from "../lib/strings";
  import { apiLabel, storeLabel } from "../lib/format";
  import Cover from "./Cover.svelte";
  import Rating from "./Rating.svelte";
  import StatusBadge from "./StatusBadge.svelte";

  let {
    game,
    layout,
    onstar,
    onopen,
    tags,
    draft = false,
  }: {
    game: GameCard;
    layout: "grid" | "list";
    onstar?: (g: GameCard) => void;
    onopen: (g: GameCard) => void;
    /** Shown in place of the install status and the star on a grid card (the Editor's front page). */
    tags?: Snippet;
    /** A draft has no rating yet, so a grid card draws the draft mark where the rating would go. */
    draft?: boolean;
  } = $props();

  // The grid shows the store as a badge over the cover, so its meta line is the year alone.
  // Art of a game that isn't on this PC is drawn grey. The Editor shows every profile alike.
  const muted = $derived(!tags && game.status === "not_on_pc");
  const year = $derived(game.year ? String(game.year) : "");
</script>

{#snippet star()}
  <button class="star" class:on={game.favourite} onclick={() => onstar?.(game)} disabled={!game.favourite_key}
    aria-label={game.favourite ? library.unstar : library.star} title={game.favourite ? library.unstar : library.star} aria-pressed={game.favourite}>{game.favourite ? "★" : "☆"}</button>
{/snippet}

{#if layout === "grid"}
  <article class="card">
    <div class="art">
      <button class="open" class:muted onclick={() => onopen(game)} aria-label={game.name}>
        <Cover art={game.art} name={game.name} />
      </button>
      <!-- The badge takes the pointer so its tooltip shows; a click still opens the game, and the button beneath stays the keyboard route. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <span class="rate" onclick={() => onopen(game)}>
        {#if draft}<svg class="draftmark" viewBox="0 0 24 24" role="img" aria-label={editorText.draft}><circle cx="12" cy="12" r="8" /></svg>{:else}<Rating rating={game.rating} bare size={18} />{/if}
      </span>
    </div>
    <div class="body">
      <div class="title" title={game.name}>{game.name}</div>
      <div class="meta">{year}</div>
      {#if tags}<div class="tags">{@render tags()}</div>{:else}<StatusBadge status={game.status} />{/if}
    </div>
    {#if game.store}<span class="store">{storeLabel(game.store)}</span>{/if}
    {#if !tags}<div class="over" class:fav={game.favourite}>{@render star()}</div>{/if}
  </article>
{:else}
  <div class="row">
    {@render star()}
    <button class="name" onclick={() => onopen(game)} title={game.name}>
      <span class="thumb" class:muted>
        {#if game.icon}
          <img src={convertFileSrc(game.icon)} alt="" loading="lazy" />
        {:else}
          <Cover art={game.art} name="" height="22px" />
        {/if}
      </span>
      <span class="text">{game.name}</span>
    </button>
    <span class="meta wide">{game.year}</span>
    <span class="meta wide">{game.store ? storeLabel(game.store) : ""}</span>
    <span class="meta">{game.api ? apiLabel(game.api) : ""}</span>
    <Rating rating={game.rating} />
    <StatusBadge status={game.status} />
  </div>
{/if}

<style>
  .card { position: relative; overflow: hidden; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  /* Hovering a card lifts it and brings up a 2px brass edge: its own border plus a 1px ring outside it,
     so the art can't cover it. Not a separate overlay: while one fades, WebKit gives it a layer of its own
     and rounds that to a different width from the card's, thinning the right edge. */
  @media (prefers-reduced-motion: no-preference) {
    .card { transition: transform 0.16s ease, box-shadow 0.16s ease, border-color 0.16s ease; }
    .row { transition: background-color 0.12s ease; }
    .muted { transition: filter 0.3s ease; }
  }
  .card:hover { transform: translateY(-3px); border-color: var(--brass); box-shadow: 0 0 0 1px var(--brass), 0 10px 22px -10px #000c; }
  .row:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .open { display: block; width: 100%; height: auto; padding: 0; border: 0; background: none; cursor: pointer; }
  .body { display: grid; gap: 9px; padding: 12px 13px 14px; }
  .title { overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
  .meta { color: var(--mute); font-size: var(--fs-small); }
  .art { position: relative; }
  .muted { filter: saturate(0); }
  .card:hover .muted, .row:hover .muted, .card:focus-within .muted { filter: saturate(1); }
  .rate { position: absolute; right: 10px; bottom: 10px; display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: 8px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); cursor: pointer; }
  .draftmark { width: 18px; height: 18px; fill: none; stroke: var(--mute); stroke-width: 2; stroke-dasharray: 3 3; }
  .store { position: absolute; top: 10px; left: 10px; z-index: 1; display: inline-flex; align-items: center; height: 28px; padding: 0 10px; border-radius: 7px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); color: var(--text); font-size: var(--fs-small); pointer-events: none; }
  /* The star only shows while the pointer or keyboard focus is on the card, or once the game is a favourite. */
  .over { position: absolute; top: 10px; right: 10px; opacity: 0; }
  .over.fav, .card:hover .over, .card:focus-within .over { opacity: 1; }
  @media (prefers-reduced-motion: no-preference) { .over { transition: opacity 0.16s ease; } }
  .over .star { background: color-mix(in srgb, var(--sidebar) 80%, transparent); }
  .star { width: 28px; height: 28px; padding: 0; border: 0; border-radius: 7px; background: none; color: var(--mute); font-size: 15px; cursor: pointer; }
  .star.on { color: var(--brass); }
  .star:disabled { opacity: 0.3; cursor: default; }
  .row { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; padding: 10px 14px; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .name { display: flex; gap: 12px; align-items: center; min-width: 0; padding: 0; border: 0; background: none; font-weight: 500; text-align: left; cursor: pointer; }
  .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .thumb { flex: none; width: 22px; height: 22px; overflow: hidden; border-radius: 4px; }
  .thumb img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; min-height: 22px; }
  @media (max-width: 1100px) { .wide { display: none; } }
</style>
