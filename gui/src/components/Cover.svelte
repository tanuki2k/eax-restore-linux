<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";

  let { art, name }: { art: string | null; name: string } = $props();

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
  const src = $derived(art ? convertFileSrc(art) : "");

  function measure(e: Event) {
    const img = e.currentTarget as HTMLImageElement;
    wide = img.naturalWidth / img.naturalHeight > 0.8;
  }
</script>

{#if art && !failed}
  <div class="frame" class:wide style:--src={`url("${src}")`}>
    <img {src} alt={name} loading="lazy" onload={measure} onerror={() => (failed = true)} />
  </div>
{:else}
  <div class="fallback" style="--h:{hue(name)}">{name}</div>
{/if}

<style>
  .frame,
  .fallback {
    display: block;
    width: 100%;
    aspect-ratio: 2 / 3;
    border-radius: 8px 8px 0 0;
  }
  .frame {
    position: relative;
    overflow: hidden;
    background: var(--sidebar);
  }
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
</style>
