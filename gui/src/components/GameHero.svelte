<script lang="ts">
  import Cover from "./Cover.svelte";
  import Rating from "./Rating.svelte";
  import type { Rating as RatingKind } from "../lib/api";
  import type { Fact } from "../lib/gamePage";
  import { editorText, library } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  /**
   * The first card of a game's page, in the Library and in the Profile Editor: the cover with its badges, the name, and the
   * facts. `message` stands in for the facts while they aren't known; `star` is left out where there are no favourites.
   */
  let {
    art,
    name,
    via = null,
    rating,
    chips = [],
    facts = [],
    message = "",
    star,
    compact = false,
    onchangecover,
  }: {
    art: string | null;
    name: string;
    via?: string | null;
    rating: RatingKind;
    chips?: string[];
    facts?: Fact[];
    message?: string;
    star?: { on: boolean; disabled: boolean; onclick: () => void };
    /** A smaller poster, for a narrow column beside a form. */
    compact?: boolean;
    /** Adds a "Change cover" button under the cover (the profile editor's preview). */
    onchangecover?: () => void;
  } = $props();
</script>

<div class="hero" class:compact>
  <div class="cover">
    <Cover {art} {name} />
    {#if via}<span class="store">{via}</span>{/if}
    <span class="rate"><Rating {rating} bare size={18} /></span>
    {#if star}
      <button class="star" class:on={star.on} onclick={star.onclick} disabled={star.disabled}
        aria-label={star.on ? library.unstar : library.star} aria-pressed={star.on}>{star.on ? "★" : "☆"}</button>
    {/if}
  </div>
  <div class="info">
    <div class="titlerow">
      <h1 title={name}>{name}</h1>
      {#each chips as c}<span class="chip">{c}</span>{/each}
    </div>
    {#if message}
      <p class="mute">{message}</p>
    {:else}
      <dl class="facts">
        {#each facts as f (f.id)}
          <div>
            <dt>{f.label}</dt>
            <dd class={f.tone ? `tone-${f.tone}` : ""}>{f.value}{#if f.note}<span class="note">({f.note})</span>{/if}</dd>
          </div>
        {/each}
      </dl>
    {/if}
    {#if onchangecover}<Button onclick={onchangecover}>{editorText.form.cover.change}</Button>{/if}
  </div>
</div>

<style>
  .hero { min-width: 0; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); display: flex; gap: 22px; align-items: flex-start; padding: 16px; }
  .cover { position: relative; flex: none; width: 160px; overflow: hidden; border-radius: var(--r-card); }
  .cover :global(.frame), .cover :global(.fallback) { border-radius: var(--r-card); }
  .store { position: absolute; top: 10px; left: 10px; z-index: 1; display: inline-flex; align-items: center; height: var(--h-compact); padding: 0 10px; border-radius: var(--r-btn); background: var(--overlay); color: var(--text); font-size: var(--fs-small); }
  .rate { position: absolute; right: 10px; bottom: 10px; display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: var(--r-btn); background: var(--overlay); }
  .star { position: absolute; top: 10px; right: 10px; width: var(--h-compact); height: var(--h-compact); padding: 0; border: 0; border-radius: var(--r-btn); background: var(--overlay); color: var(--mute); font-size: 15px; cursor: pointer; opacity: 0; }
  .star.on { color: var(--brass); }
  .star.on, .cover:hover .star, .star:focus-visible { opacity: 1; }
  .star:disabled { cursor: default; }
  .cover:hover .star:disabled { opacity: 0.3; }
  @media (prefers-reduced-motion: no-preference) { .star { transition: opacity 0.16s ease; } }
  .info { display: flex; flex: 1; flex-direction: column; gap: 12px; min-width: 0; }
  .titlerow { display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: center; }
  h1 { font-size: var(--fs-name); font-weight: 600; letter-spacing: -0.015em; overflow-wrap: anywhere; }
  .chip { padding: 2px 10px; border: 1px solid var(--warn-line); border-radius: 6px; color: var(--warn); font-size: var(--fs-small); }
  .facts { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px 24px; margin: 0; }
  dt { color: var(--mute); font-size: var(--fs-small); }
  dd { margin: 0; overflow-wrap: anywhere; font-weight: 500; }
  .note { margin-left: 0.3em; color: var(--mute); font-weight: 400; }
  .tone-verified { color: var(--teal); }
  .tone-playable { color: var(--brass); }
  .tone-unsupported { color: var(--warn); }
  .tone-unknown { color: var(--mute); }
  .compact { gap: 18px; }
  .compact .cover { width: 120px; }
  p { margin: 0; }
  @container (max-width: 520px) { .hero { flex-direction: column; } .facts { grid-template-columns: minmax(0, 1fr); } }
</style>
