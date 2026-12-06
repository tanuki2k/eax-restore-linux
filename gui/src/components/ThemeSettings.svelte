<script lang="ts">
  import { SYSTEM } from "../lib/theme";
  import { setTheme, theme } from "../lib/theme.svelte";
  import { DEFAULT_THEME, THEMES, type Theme } from "../lib/themes";
  import { appearance as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";

  const sorted = (scheme: Theme["scheme"]) => THEMES.filter((x) => x.scheme === scheme).sort((a, b) => a.name.localeCompare(b.name));
  const light = THEMES.find((x) => x.id === "profiler-light")!;
</script>

{#snippet swatch(name: string, id: string, bg: string, panel: string, accent: string, text: string, onAccent: string)}
  <button class="theme" class:on={theme.choice === id} aria-pressed={theme.choice === id} onclick={() => setTheme(id)}>
    <span class="preview" style:background={bg}>
      <span class="card" style:background={panel}>
        <i style:background={text}></i>
        <i class="short" style:background={text}></i>
      </span>
      <b style:background={accent} style:color={onAccent}>Aa</b>
    </span>
    <span class="name">{name}</span>
  </button>
{/snippet}

<div class="sect">
  <h2>{t.heading}</h2>
  <Card>
    <p class="mute">{t.help}</p>
    {#each [["dark", t.groups.dark], ["light", t.groups.light]] as [scheme, label]}
      <h3>{label}</h3>
      <div class="grid">
        {#each sorted(scheme as Theme["scheme"]) as x (x.id)}
          {@render swatch(x.name, x.id, x.bg, x.panel, x.brass, x.text, x.onAccent)}
        {/each}
        {#if scheme === "dark"}
          <button class="theme" class:on={theme.choice === SYSTEM} aria-pressed={theme.choice === SYSTEM} onclick={() => setTheme(SYSTEM)}>
            <span class="preview split" style:--a={DEFAULT_THEME.bg} style:--b={light.bg}>
              <b style:background={DEFAULT_THEME.brass} style:color={DEFAULT_THEME.onAccent}>Aa</b>
              <b style:background={light.brass} style:color={light.onAccent}>Aa</b>
            </span>
            <span class="name">{t.system}</span>
          </button>
        {/if}
      </div>
    {/each}
  </Card>
</div>

<style>
  .sect { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
  h3 { margin: 16px 0 10px; color: var(--mute); font-size: var(--fs-small); font-weight: 500; }
  .mute { color: var(--mute); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(140px, 1fr)); gap: 12px; }
  .theme { display: grid; gap: 8px; padding: 8px; border: 1px solid var(--line); border-radius: var(--r-card); background: none; color: var(--text); text-align: left; cursor: pointer; }
  .theme:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .theme.on { border-color: var(--brass); box-shadow: inset 0 0 0 1px var(--brass); }
  .preview { position: relative; display: flex; align-items: flex-end; justify-content: space-between; height: 64px; padding: 8px; border-radius: 6px; }
  .split { background: linear-gradient(115deg, var(--a) 50%, var(--b) 50%); }
  .card { display: grid; align-content: center; gap: 4px; width: 60%; height: 100%; padding: 0 8px; border-radius: 4px; }
  .card i { display: block; height: 4px; border-radius: 2px; opacity: 0.7; }
  .card .short { width: 55%; }
  b { padding: 1px 7px; border-radius: 4px; font-size: 12px; font-weight: 600; }
  .name { font-size: 13px; font-weight: 500; }
</style>
