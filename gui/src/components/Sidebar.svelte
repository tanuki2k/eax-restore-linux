<script lang="ts">
  import { strings } from "../lib/strings";
  import type { StatusRow } from "../lib/sidebarStatus";
  import Segmented from "./ui/Segmented.svelte";

  export type Screen = "library" | "installed" | "tools" | "editor" | "settings";
  let { active, onnavigate, editor = false, status = [], locked = false }: { active: Screen; onnavigate: (s: Screen) => void; editor?: boolean; status?: StatusRow[]; locked?: boolean } = $props();

  const all: { id: Screen; label: string; icon: string }[] = [
    { id: "library", label: strings.nav.library, icon: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z" },
    { id: "installed", label: strings.nav.installed, icon: "M5 12l4 4 10-10" },
    { id: "tools", label: strings.nav.tools, icon: "M14 6a4 4 0 00-5 5l-6 6 2 2 6-6a4 4 0 005-5l-3 3-2-2z" },
    { id: "editor", label: strings.nav.editor, icon: "M4 20h4L19 9l-4-4L4 16zM14 6l4 4" },
    { id: "settings", label: strings.nav.settings, icon: "M10.3 2.5h3.4l.5 2.7 1.7.7 2.300-1.6 2.4 2.4-1.6 2.3.7 1.7 2.8.5v3.4l-2.800.5-.7 1.7 1.6 2.3-2.4 2.4-2.3-1.6-1.7.7-.5 2.800h-3.4l-.5-2.800-1.700-.7-2.300 1.6-2.4-2.4 1.6-2.3-.7-1.700-2.700-.5v-3.4l2.700-.5.7-1.700-1.6-2.3 2.4-2.4 2.3 1.6 1.700-.7zM12 8.800a3.200 3.200 0 100 6.4 3.200 3.200 0 000-6.4z" },
  ];
  // With Editor mode on, the Library/Editor switch replaces the Editor nav item.
  const items = $derived(all.filter((i) => i.id !== "editor"));
  const mode = $derived(active === "editor" ? "editor" : "library");
</script>

<aside>
  <div class="brand"><i></i>{strings.app}</div>
  {#if editor}
    <div class="switch">
      <Segmented
        label={strings.nav.mode}
        options={[{ id: "library", label: strings.nav.library }, { id: "editor", label: strings.nav.editor }]}
        value={mode}
        onchange={(id) => onnavigate(id === "editor" ? "editor" : "library")}
      />
    </div>
  {/if}
  <nav>
    {#each items as item}
      <button class:on={active === item.id} disabled={locked} onclick={() => onnavigate(item.id)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d={item.icon} /></svg>
        {item.label}
      </button>
    {/each}
  </nav>
  {#if status.length}
    <div class="foot">
      {#each status as r}<span>{r.label} <b>{r.value}</b></span>{/each}
    </div>
  {/if}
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
    border-radius: 7px;
    background: conic-gradient(from 200deg, var(--brass), color-mix(in srgb, var(--brass) 60%, var(--bg)), var(--brass));
  }
  .brand i::after {
    content: "";
    position: absolute;
    inset: 8px;
    border-radius: 50%;
    background: var(--sidebar);
  }
  .foot { display: grid; gap: 5px; margin-top: auto; padding: 12px 10px 0; border-top: 1px solid var(--line); color: var(--mute); font-size: var(--fs-small); }
  .foot b { color: var(--text); font-weight: 500; }
  .switch { margin: 0 0 14px; }
  .switch :global(.seg) { display: grid; grid-template-columns: 1fr 1fr; width: 100%; }
  nav {
    display: grid;
    gap: 4px;
  }
  button:disabled { opacity: 0.5; cursor: default; }
  button {
    display: flex;
    gap: 11px;
    align-items: center;
    padding: 9px 10px;
    border: 0;
    border-radius: 8px;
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
    width: 17px;
    height: 17px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.7;
  }
  .on svg {
    stroke: var(--brass);
  }
</style>
