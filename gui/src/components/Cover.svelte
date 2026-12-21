<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import { library } from "../lib/strings";

  // `height` is for the grid card, which shows a strip of the art instead of the whole poster.
  let { art, name, height, status, nameless = false }: { art: string | null; name: string; height?: string; status?: "loading" | "none"; /** Leave the name off the gradient, for a card that prints it below. */ nameless?: boolean } = $props();

  // A game without art gets a gradient the same name always gets back, with
  // the name on it, since there's no logo in the picture.
  function hue(text: string): number {
    let h = 0;
    for (const c of text) h = (h * 31 + c.charCodeAt(0)) % 360;
    return h;
  }
  let failed = $state(false);
  // Wide or square art (a store header, Heroic's square image) would be cut to
  // a thin slice to fill a tall card, so it's shown whole over a blurred copy.
  let wide = $state(false);
  // Art that turns up for a card that was showing the gradient fades in over it. Art a card starts with doesn't:
  // a lazy image loads as it scrolls into view, and fading those would flash every card when scrolling stops.
  const fade = untrack(() => !art);
  let ready = $state(false);
  const src = $derived(art ? convertFileSrc(art) : "");

  function measure(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    wide = img.naturalWidth / img.naturalHeight > 0.8;
    ready = true;
  }
</script>

{#if art && !failed}
  <div class="frame" class:wide class:fade class:ready style:--src={`url("${src}")`} style:height style:aspect-ratio={height ? "auto" : undefined}>
    <img {src} alt={name} loading="lazy" decoding="async" onload={measure} onerror={() => (failed = true)} />
  </div>
{:else}
  <div class="fallback" class:loading={status === "loading"} style="--h:{hue(name)}" style:height style:aspect-ratio={height ? "auto" : undefined}>
    <span>{#if !nameless}{name}{/if}{#if status}<small role={status === "loading" ? "status" : undefined}>{status === "loading" ? library.coverLoading : library.coverNone}</small>{/if}</span>
  </div>
{/if}

<style>
  .frame,
  .fallback {
    display: block;
    width: 100%;
    aspect-ratio: 2 / 3;
    border-radius: 9px 9px 0 0;
  }
  .frame {
    position: relative;
    overflow: hidden;
    background: var(--sidebar);
  }
  .frame.fade:not(.ready) { opacity: 0; }
  /* A one-off animation, not a transition: once it ends the frame is a plain opaque box again, with no
     compositing layer of its own for a hover over the grid to redraw. */
  .frame.fade.ready { animation: cover-in 0.4s ease backwards; }
  @keyframes cover-in { from { opacity: 0; } }
  @media (prefers-reduced-motion: reduce) { .frame.fade.ready { animation: none; } }
  img {
    position: relative;
    display: block;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .wide::before {
    content: "";
    position: absolute;
    inset: -12%;
    background: var(--src) center / cover;
    filter: blur(16px) brightness(0.55);
  }
  .wide img { object-fit: contain; }
  .fallback {
    display: flex;
    align-items: flex-end;
    padding: 12px;
    background: linear-gradient(160deg, hsl(var(--h) 30% 22%), hsl(var(--h) 35% 9%));
    font-size: 17px;
    font-weight: 600;
    line-height: 1.15;
  }
  small { display: block; margin-top: 4px; font-size: 11px; font-weight: 400; opacity: 0.7; }
  /* A slow fade in place, not a sweep across the card. */
  .loading { animation: breathe 2.4s ease-in-out infinite; }
  @keyframes breathe { 50% { opacity: 0.6; } }
  @media (prefers-reduced-motion: reduce) { .loading { animation: none; } }
</style>
