<script lang="ts">
  import { strings } from "../lib/strings";

  export type Screen = "library" | "tools" | "editor" | "settings";
  let { active, onnavigate, editor = false, build = null, locked = false }: { active: Screen; onnavigate: (s: Screen) => void; editor?: boolean; build?: string | null; locked?: boolean } = $props();

  type Item = { id: Screen; label: string; icon: string };
  const library: Item = { id: "library", label: strings.nav.library, icon: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z" };
  const editorItem: Item = { id: "editor", label: strings.nav.editor, icon: "M12 21H6V3h8l4 4v3M14 3v4h4M12.5 20.5l.8-3 6.2-6.2 2.2 2.2-6.2 6.2z" };
  const tools: Item = { id: "tools", label: strings.nav.tools, icon: "M3 8h18v12H3zM9 8V5h6v3M3 13h18M11 12v3h2v-3" };
  const settings: Item = { id: "settings", label: strings.nav.settings, icon: "M10.3 2.5h3.4l.5 2.7 1.7.7 2.300-1.6 2.4 2.4-1.6 2.3.7 1.7 2.8.5v3.4l-2.800.5-.7 1.7 1.6 2.3-2.4 2.4-2.3-1.6-1.7.7-.5 2.800h-3.4l-.5-2.800-1.700-.7-2.300 1.6-2.4-2.4 1.6-2.3-.7-1.700-2.700-.5v-3.4l2.700-.5.7-1.700-1.6-2.3 2.4-2.4 2.3 1.6 1.700-.7zM12 8.800a3.200 3.200 0 100 6.4 3.200 3.200 0 000-6.4z" };
  // The Editor is listed only while Editor mode is on.
  const items = $derived(editor ? [library, editorItem, tools] : [library, tools]);
</script>

{#snippet entry(item: Item)}
  <button class:on={active === item.id} disabled={locked} aria-label={item.label} title={item.label} aria-current={active === item.id ? "page" : undefined} onclick={() => onnavigate(item.id)}>
    <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.icon} /></svg>
    <span class="lbl">{item.label}</span>
  </button>
{/snippet}

<aside>
  <div class="brand"><i></i><span class="lbl">{strings.app}</span></div>
  <nav>
    {#each items as item (item.id)}{@render entry(item)}{/each}
  </nav>
  <div class="bottom">
    {@render entry(settings)}
    {#if build}<div class="foot lbl">{strings.nav.build} <b>{build}</b></div>{/if}
  </div>
</aside>

<style>
  aside {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 22px 14px;
    background: var(--sidebar);
    border-right: 1px solid var(--line);
  }
  .brand {
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 0 10px 22px;
    font-size: 15px;
    font-weight: 600;
  }
  .brand i {
    position: relative;
    width: 26px;
    height: 26px;
    border-radius: var(--r-btn);
    background: conic-gradient(from 200deg, var(--brass), color-mix(in srgb, var(--brass) 60%, var(--bg)), var(--brass));
  }
  .brand i::after {
    content: "";
    position: absolute;
    inset: 8px;
    border-radius: 50%;
    background: var(--sidebar);
  }
  .bottom { display: grid; gap: 8px; margin-top: auto; }
  .foot { padding: 12px 10px 0; border-top: 1px solid var(--line); color: var(--mute); font-size: var(--fs-small); }
  .foot b { color: var(--text); font-weight: 500; }
  nav {
    display: grid;
    gap: 4px;
  }
  button:disabled { opacity: 0.5; cursor: default; }
  button {
    display: flex;
    gap: 12px;
    align-items: center;
    padding: 10px 10px;
    border: 0;
    border-radius: var(--r-btn);
    background: none;
    color: var(--mute);
    font-weight: 500;
    text-align: left;
    cursor: pointer;
  }
  button.on {
    background: var(--panel2);
    color: var(--text);
  }
  svg {
    flex: none;
    width: 26px;
    height: 26px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
  }
  .on svg {
    stroke: var(--brass);
  }
  /* A narrow window gets an icon rail: the page keeps its width, and each item still has its name as a tooltip. */
  @media (max-width: 1100px) {
    aside { padding: 22px 10px; }
    .lbl { display: none; }
    .brand, button { justify-content: center; padding-left: 0; padding-right: 0; }
    .brand { padding-bottom: 22px; }
  }
</style>
