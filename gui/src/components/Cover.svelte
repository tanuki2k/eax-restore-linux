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
</script>

{#if art && !failed}
  <img src={convertFileSrc(art)} alt={name} loading="lazy" onerror={() => (failed = true)} />
{:else}
  <div class="fallback" style="--h:{hue(name)}">{name}</div>
{/if}

<style>
  img,
  .fallback {
    display: block;
    width: 100%;
    aspect-ratio: 2 / 3;
    border-radius: 8px 8px 0 0;
    object-fit: cover;
  }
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
