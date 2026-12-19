<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { Snippet } from "svelte";
  import type { GameCard } from "../lib/api";
  import { editorText, library } from "../lib/strings";
  import { apiLabel } from "../lib/format";
  import Cover from "./Cover.svelte";
  import { coverStatus } from "../lib/coverStatus.svelte";
  import Rating from "./Rating.svelte";
  import StatusBadge from "./StatusBadge.svelte";

  let {
    game,
    layout,
    onstar,
    onopen,
    tags,
    draft = false,
    coverScope,
  }: {
    game: GameCard;
    layout: "grid" | "list";
    onstar?: (g: GameCard) => void;
    onopen: (g: GameCard) => void;
    /** Shown in place of the install status and the star on a grid card (the Editor's front page). */
    tags?: Snippet;
    /** A draft has no rating yet, so a grid card draws the draft mark where the rating would go. */
    draft?: boolean;
    /** Which screen's artwork lookup to report on a card with no art. */
    coverScope?: "library" | "editor";
  } = $props();
  const artStatus = $derived.by(() => {
    const s = coverScope && !game.art ? coverStatus[coverScope] : "idle";
    return s === "loading" ? "loading" : s === "done" ? "none" : undefined;
  });

  // The grid shows the store as a badge over the cover, so its meta line is the year alone.
  // Art of a game that isn't on this PC is drawn grey. The Editor shows every profile alike.
  const muted = $derived(!tags && game.status === "not_on_pc");
  const year = $derived(game.year ? String(game.year) : "");

  // A title too long for the card scrolls into view while the pointer or focus is on the card.
  let titleBox: HTMLElement | undefined = $state();
  let shift = $state(0);
  function measure() {
    shift = titleBox ? Math.max(0, titleBox.scrollWidth - titleBox.clientWidth) : 0;
  }
</script>

{#snippet star()}
  <button class="star" class:on={game.favourite} onclick={() => onstar?.(game)} disabled={!game.favourite_key}
    aria-label={game.favourite ? library.unstar : library.star} title={game.favourite ? library.unstar : library.star} aria-pressed={game.favourite}>{game.favourite ? "★" : "☆"}</button>
{/snippet}

{#if layout === "grid"}
  <article class="card" onmouseenter={measure} onfocusin={measure}>
   <div class="face">
    <div class="art">
      <button class="open" class:muted onclick={() => onopen(game)} aria-label={game.name}>
        <Cover art={game.art} name={game.name} status={artStatus} nameless />
      </button>
      <!-- The badge takes the pointer so its tooltip shows; a click still opens the game, and the button beneath stays the keyboard route. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <span class="rate" onclick={() => onopen(game)}>
        {#if draft}<svg class="draftmark" viewBox="0 0 24 24" role="img" aria-label={editorText.draft}><circle cx="12" cy="12" r="8" /></svg>{:else}<Rating rating={game.rating} bare size={18} />{/if}
      </span>
    </div>
    <div class="body">
      <div class="title" class:scrolls={shift > 0} bind:this={titleBox} style:--shift="{shift}px" style:--dur="{Math.max(shift / 27, 4)}s" title={game.name}><span>{game.name}</span></div>
      <div class="meta">{year}</div>
      {#if tags}<div class="tags">{@render tags()}</div>{:else}<StatusBadge status={game.status} />{/if}
    </div>
    {#if game.via}<span class="store">{game.via}</span>{/if}
    {#if !tags}<div class="over" class:fav={game.favourite}>{@render star()}</div>{/if}
   </div>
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
    <span class="meta wide">{game.via ?? ""}</span>
    <span class="meta">{game.api ? apiLabel(game.api) : ""}</span>
    <Rating rating={game.rating} />
    <StatusBadge status={game.status} />
  </div>
{/if}

<style>
  /* The edge is a frame, not a border: the card is a rounded block of edge colour with 1px of padding, and the face inside is
     clipped to the matching inner curve (outer radius minus the edge). Nothing sits on the outer curve but the frame's own
     colour, so the corners are as thick and as bright as the straight sides over any cover, dark or pale, and a hover only has to
     change the frame's colour: no second line, no layout change. */
  .card { --edge: 1px; padding: var(--edge); border-radius: var(--r-card); background: var(--line); }
  /* height: 100% so a card stretched by a taller neighbour in its row grows its face, not a strip of frame colour under it. */
  .face { position: relative; height: 100%; box-sizing: border-box; overflow: hidden; border-radius: calc(var(--r-card) - var(--edge)); background: var(--panel);
    /* The cover's colour filter puts it on a layer of its own, which WebKit can draw past a rounded overflow; the clip path doesn't care. */
    clip-path: inset(0 round calc(var(--r-card) - var(--edge))); }
  .face :global(.frame), .face :global(.fallback) { border-radius: 0; }
  @media (prefers-reduced-motion: no-preference) {
    .card { transition: transform 0.16s ease, box-shadow 0.16s ease, background-color 0.16s ease; }
    .row { transition: background-color 0.12s ease; }
    .muted { transition: filter 0.3s ease; }
  }
  /* Resting the edge is 1px; hovered it is 2px. The extra pixel comes out of the margin, so the face inside keeps its size and place. */
  .card:hover { --edge: 2px; margin: -1px; transform: translateY(-3px); background: var(--brass); box-shadow: 0 10px 22px -10px #000c; }
  .row:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .open { display: block; width: 100%; height: auto; padding: 0; border: 0; background: none; cursor: pointer; }
  .body { display: grid; gap: 9px; padding: 12px 13px 14px; }
  .title { position: relative; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
  /* The name is plain text at rest, so the ellipsis works as it always did. While a long one scrolls, an ellipsis of its own stays
     over the right edge and goes while the end of the name is showing. The scroll runs to the end, holds, fades out, and starts again
     from the beginning for as long as the pointer stays. A pass takes at least 4s, a fifth of it holding on the end of the name, and
     moves at about 45px a second on a long name. The fade is on the whole title, so the name and its ellipsis fade as one; the
     ellipsis only has to be switched off for the hold, which happens while the title is faded out or the end is in view. */
  @media (prefers-reduced-motion: no-preference) {
    .card:hover .scrolls, .card:focus-within .scrolls { text-overflow: clip; animation: title-fade var(--dur) linear 0.4s infinite; }
    .card:hover .scrolls span, .card:focus-within .scrolls span { display: inline-block; animation: title-scroll var(--dur) linear 0.4s infinite; }
    .card:hover .scrolls::after, .card:focus-within .scrolls::after {
      content: "…"; position: absolute; top: 0; right: 0; bottom: 0; padding-left: 8px; background: linear-gradient(90deg, transparent, var(--panel) 8px);
      animation: ellipsis-hold var(--dur) linear 0.4s infinite;
    }
    @keyframes title-fade { 0%, 88% { opacity: 1; } 94%, 94.01% { opacity: 0; } 100% { opacity: 1; } }
    @keyframes title-scroll {
      0%, 8% { transform: translateX(0); }
      68%, 94% { transform: translateX(calc(-1 * var(--shift))); }
      94.01%, 100% { transform: translateX(0); }
    }
    @keyframes ellipsis-hold { 0%, 60% { opacity: 1; } 68%, 93.9% { opacity: 0; } 94%, 100% { opacity: 1; } }
  }
  .meta { color: var(--mute); font-size: var(--fs-small); }
  .art { position: relative; }
  .muted { filter: saturate(0); }
  .card:hover .muted, .row:hover .muted, .card:focus-within .muted { filter: saturate(1); }
  .rate { position: absolute; right: 10px; bottom: 10px; display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: var(--r-btn); background: var(--overlay); cursor: pointer; }
  .draftmark { width: 18px; height: 18px; fill: none; stroke: var(--mute); stroke-width: 2; stroke-dasharray: 3 3; }
  .store { position: absolute; top: 10px; left: 10px; z-index: 1; display: inline-flex; align-items: center; height: var(--h-compact); padding: 0 10px; border-radius: var(--r-btn); background: var(--overlay); color: var(--text); font-size: var(--fs-small); pointer-events: none; }
  /* The star only shows while the pointer or keyboard focus is on the card, or once the game is a favourite. */
  .over { position: absolute; top: 10px; right: 10px; opacity: 0; }
  .over.fav, .card:hover .over, .card:focus-within .over { opacity: 1; }
  @media (prefers-reduced-motion: no-preference) { .over { transition: opacity 0.16s ease; } }
  .over .star { background: var(--overlay); }
  .star { width: var(--h-compact); height: var(--h-compact); padding: 0; border: 0; border-radius: var(--r-btn); background: none; color: var(--mute); font-size: 15px; cursor: pointer; }
  .star.on { color: var(--brass); }
  .star:disabled { opacity: 0.3; cursor: default; }
  .row { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; padding: 10px 14px; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .name { display: flex; gap: 12px; align-items: center; min-width: 0; padding: 0; border: 0; background: none; font-weight: 500; text-align: left; cursor: pointer; }
  .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .thumb { flex: none; width: 22px; height: 22px; overflow: hidden; border-radius: 4px; }
  .thumb img { display: block; width: 100%; height: 100%; object-fit: cover; }
  .tags { display: block; }
  @media (max-width: 1100px) { .wide { display: none; } }
</style>
