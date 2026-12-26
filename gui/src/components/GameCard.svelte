<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { Snippet } from "svelte";
  import type { GameCard } from "../lib/api";
  import { editorText, library } from "../lib/strings";
  import { apiLabel, eaxVersionsLabel } from "../lib/format";
  import { statusLabel } from "../lib/api";
  import Icon from "./ui/Icon.svelte";
  import Cover from "./Cover.svelte";
  import { coverStatus } from "../lib/coverStatus.svelte";
  import Rating from "./Rating.svelte";
  import StatusBadge from "./StatusBadge.svelte";
  import { titleScroll } from "../lib/titleScroll";

  let {
    game,
    layout,
    onstar,
    onopen,
    tags,
    draft = false,
    attention = false,
    hint,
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
    /** The Editor's profile that needs a rebuild: drawn with a thicker frame in the warning colour. */
    attention?: boolean;
    /** A tooltip for the whole card. */
    hint?: string;
    /** Which screen's artwork lookup to report on a card with no art. */
    coverScope?: "library" | "editor";
  } = $props();
  const artStatus = $derived.by(() => {
    const s = coverScope && !game.art ? coverStatus[coverScope] : "idle";
    return s === "loading" ? "loading" : s === "done" ? "none" : undefined;
  });

  // The grid shows the store as a badge over the cover, so its meta line is the year alone.
  // Art of a game that isn't on this PC is drawn grey. The Editor shows every profile alike.
  const muted = $derived(draft || (!tags && game.status === "not_on_pc"));
  // The Editor's cards already carry the API in their year text; the Library's grid says it itself.
  const year = $derived(tags ? (game.year ? String(game.year) : "") : [game.year, game.api ? apiLabel(game.api) : ""].filter(Boolean).join(" · "));
  const versions = $derived(eaxVersionsLabel(game.eax_versions));

</script>

{#snippet star()}
  <button class="star" class:on={game.favourite} onclick={() => onstar?.(game)} disabled={!game.favourite_key}
    aria-label={game.favourite ? library.unstar : library.star} title={game.favourite ? library.unstar : library.star} aria-pressed={game.favourite}>{game.favourite ? "★" : "☆"}</button>
{/snippet}

{#if layout === "grid"}
  <article class="card" class:attention title={hint}>
   <div class="face">
    <div class="art">
      <button class="open" class:muted onclick={() => onopen(game)} aria-label={tags ? game.name : `${game.name}, ${statusLabel(game.status)}`}>
        <Cover art={game.art} name={game.name} status={artStatus} nameless />
      </button>
      {#if !tags}
        <!-- The state, centred in the lower third of the cover while the pointer or focus is on the card. -->
        <span class="status {game.status}" aria-hidden="true">
          <b>
            {#if game.status === "enabled"}<svg viewBox="0 0 24 24"><path d="M5 12l5 5 9-10" /></svg>
            {:else if game.status === "ready"}<Icon name="install" size={14} stroke={1.8} />
            {:else if game.status === "cant_install"}<svg viewBox="0 0 24 24"><path d="M12 4a8 8 0 100 16 8 8 0 000-16zM8 8l8 8" /></svg>
            {:else}<svg viewBox="0 0 24 24" class="dashed"><circle cx="12" cy="12" r="8" /></svg>{/if}
            {statusLabel(game.status)}
          </b>
        </span>
      {/if}
      <!-- The badge takes the pointer so its tooltip shows; a click still opens the game, and the button beneath stays the keyboard route. -->
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <span class="rate" onclick={() => onopen(game)}>
        {#if draft}<svg class="draftmark" viewBox="0 0 24 24" role="img" aria-label={editorText.draft}><circle cx="12" cy="12" r="8" /></svg>{:else}<Rating rating={game.rating} bare size={18} />{/if}
      </span>
    </div>
    <div class="body">
      <div class="title" use:titleScroll title={game.name}><span>{game.name}</span><i class="more" aria-hidden="true">…</i></div>
      <div class="meta">{year}</div>
      {#if tags}<div class="tags">{@render tags()}</div>{:else}<div class="eax" class:quiet={!versions}><Icon name="speaker" size={14} stroke={1.8} /><span>{versions || library.noVersions}</span></div>{/if}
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
  .card { --edge: 1px; position: relative; padding: var(--edge); border-radius: var(--r-card); background: var(--line); }
  /* height: 100% so a card stretched by a taller neighbour in its row grows its face, not a strip of frame colour under it. */
  .face { position: relative; height: 100%; box-sizing: border-box; overflow: hidden; border-radius: calc(var(--r-card) - var(--edge)); background: var(--panel);
    /* The cover's colour filter puts it on a layer of its own, which WebKit can draw past a rounded overflow; the clip path doesn't care. */
    clip-path: inset(0 round calc(var(--r-card) - var(--edge))); }
  .face :global(.frame), .face :global(.fallback) { border-radius: 0; }
  @media (prefers-reduced-motion: no-preference) {
    /* The card doesn't animate: with a few hundred cards on the Editor's grid, fading the frame and shadow in made every hover drop frames
       (measured in the running app: 49ms average per frame with it, 19ms without). */
    .row { transition: background-color 0.12s ease; }
    .muted { transition: filter 0.3s ease; }
  }
  /* Resting the frame is 1px; hovered it reads as 2px. The extra pixel is a ring of the same colour drawn outside the card, which is paint only: the
     card's padding, margin and clip never change, so a hover can't re-lay-out the grid or nudge a neighbour. The small rise is `top` on a relatively
     positioned card, not a transform: a transform makes the browser promote the card to a layer of its own on every hover, and a layer that arrives
     before its picture is a blank cover for a frame. A relative offset moves nothing else in the grid. */
  /* The card rises 2px, which would leave the strip under its bottom edge unhovered and make the hover flicker there, so an invisible strip holds it. */
  .card::after { content: ""; position: absolute; right: 0; bottom: -3px; left: 0; height: 3px; }
  /* The extra pixel is an outline drawn half over the card's own edge (offset -1px), not a ring that starts where the card ends: two antialiased edges that merely touch leave a dark seam on the rounded corners. */
  .card:hover { top: -2px; background: var(--brass); outline: 2px solid var(--brass); outline-offset: -1px; box-shadow: 0 10px 22px -10px #000c; }
  .row:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .open { display: block; width: 100%; height: auto; padding: 0; border: 0; background: none; cursor: pointer; }
  /* A column that fills the card, so the Editor's badges sit on the bottom edge whether or not there's a year line above them. */
  .face { display: flex; flex-direction: column; }
  .body { display: flex; flex: 1; flex-direction: column; gap: 9px; padding: 12px 13px 14px; }
  .title { position: relative; overflow: hidden; font-weight: 500; text-overflow: ellipsis; white-space: nowrap; }
  /* The name is plain text at rest, so the ellipsis works as it always did. While a long one scrolls (lib/titleScroll.ts times it),
     the title is marked data-scroll: the name becomes a box that can move, and an ellipsis of its own stays over the right edge. */
  .more { display: none; position: absolute; top: 0; right: 0; bottom: 0; padding-left: 8px; font-style: normal; background: linear-gradient(90deg, transparent, var(--panel) 8px); }
  .title:global([data-scroll]) { text-overflow: clip; }
  .title:global([data-scroll]) span { display: inline-block; }
  .title:global([data-scroll]) .more { display: block; }
  .meta { min-height: calc(var(--fs-small) * 1.5); color: var(--mute); font-size: var(--fs-small); }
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
  .tags { display: block; margin-top: auto; }
  /* The third row of a Library card: the EAX versions, on the bottom edge like the Editor's badges. */
  .eax { display: flex; gap: 7px; align-items: center; min-height: 22px; margin-top: auto; font-size: var(--fs-small); }
  .eax :global(svg) { flex: none; color: var(--mute); }
  .eax span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .eax.quiet { color: var(--dim); }
  /* The state pill: nothing at rest, so a cover stays clean; it shows with the card's hover frame. */
  .status { position: absolute; right: 0; bottom: 20%; left: 0; display: none; justify-content: center; pointer-events: none; }
  .card:hover .status, .card:focus-within .status { display: flex; }
  .status b { --c: var(--mute); --cl: var(--line); display: inline-flex; gap: 7px; align-items: center; height: 32px; padding: 0 14px 0 11px; border: 1px solid var(--cl); border-radius: 99px; background: var(--overlay); font-size: var(--fs-small); font-weight: 500; white-space: nowrap; box-shadow: 0 6px 16px -6px #000a; }
  .status svg { width: 14px; height: 14px; flex: none; fill: none; stroke: var(--c); stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
  .status :global(svg) { color: var(--c); }
  .status svg.dashed { stroke-dasharray: 3 3; }
  .status.enabled b { --c: var(--teal); --cl: var(--teal-line); }
  .status.ready b { --c: var(--brass); --cl: var(--brass-line); }
  .status.cant_install b { --c: var(--red); --cl: var(--red-line); }
  /* Needs a rebuild: the loudest frame, thicker than the rest, and it keeps its colour under the pointer. */
  .card.attention { background: var(--warn); box-shadow: 0 0 0 1px var(--warn); }
  .card.attention:hover { background: var(--warn); outline-color: var(--warn); box-shadow: 0 0 0 1px var(--warn), 0 10px 22px -10px #000c; }
  @media (max-width: 1100px) { .wide { display: none; } }
</style>
