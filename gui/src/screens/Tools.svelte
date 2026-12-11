<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { listGames, type GameCard } from "../lib/api";
  import { gamesOnThisPc, installedGames, TOOLS, type InstalledGame, type Tool } from "../lib/tools";
  import { manageText as m, tools as t } from "../lib/strings";
  import ManageInstalls from "../components/ManageInstalls.svelte";
  import DirectMusic from "../components/DirectMusic.svelte";
  import ToolTable from "../components/ToolTable.svelte";
  import { guard } from "../lib/guard.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Button from "../components/ui/Button.svelte";
  import Card from "../components/ui/Card.svelte";

  let {
    onpick,
    onremove,
    onlibrary,
  }: { onpick: (card: GameCard, row: string) => void; onremove: (card: GameCard) => void; onlibrary: () => void } = $props();

  let games: InstalledGame[] = $state([]);
  let present: InstalledGame[] = $state([]);
  let managing = $state(false);
  let loading = $state(true);
  let error: string | null = $state(null);
  let tool: Tool | null = $state(null);
  /** The open tool's bottom toolbar, drawn below the scrolling part. */
  let tray: Snippet | null = $state(null);

  async function load() {
    try {
      const all = (await listGames()).games;
      games = installedGames(all);
      present = gamesOnThisPc(all);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }
  onMount(load);

  // A small line icon for each tool's tile.
  const icons: Record<string, string> = {
    "game-settings": "M4 6h16M4 12h16M4 18h16",
    speakers: "M11 5L6 9H3v6h3l5 4zM15 9a4 4 0 010 6",
    "sound-log": "M4 6h16M4 12h10M4 18h14",
    vcrun: "M12 4v10M8 10l4 4 4-4M5 19h14",
    "eax-unified": "M3 12h3l3-7 4 14 3-7h5",
    "direct-music": "M9 18V6l10-2v12M9 18a3 3 0 11-6 0 3 3 0 016 0zM19 16a3 3 0 11-6 0 3 3 0 016 0z",
    "update-builds": "M12 20V8M7 13l5-5 5 5M5 4h14",
  };
</script>

<ScrollPage>
  {#snippet header()}
  <PageHeader title={managing ? m.title : tool ? tool.title : t.title}>
      {#snippet crumb()}{#if tool || managing}<Button disabled={guard.sending} onclick={() => { tool = null; managing = false; }}>← {t.back}</Button>{/if}{/snippet}
    </PageHeader>
  {/snippet}

  {#snippet footer()}{#if tray}{@render tray()}{/if}{/snippet}

  <div class="page">
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if managing}
      {#if loading}<p class="mute">…</p>{:else}<ManageInstalls games={present} {onremove} onreload={load} ontray={(s) => (tray = s)} />{/if}
    {:else if tool?.table === "direct_music"}
      {#if loading}<p class="mute">…</p>{:else}<DirectMusic cards={present.map((g) => g.card)} ontray={(s) => (tray = s)} />{/if}
    {:else if tool?.table}
      {#if loading}<p class="mute">…</p>{:else}<ToolTable tool={tool.table} cards={present.map((g) => g.card)} ontray={(s) => (tray = s)} />{/if}
    {:else if tool}
      {@const picked = tool}
      <Card title={picked.title}>
        <p class="mute">{picked.blurb}</p>
        {#if loading}
          <p class="mute">…</p>
        {:else if games.length === 0}
          <p class="gap">{t.none}</p>
          <Button onclick={onlibrary}>{t.toLibrary}</Button>
        {:else}
          <p class="mute gap">{t.pickGame}</p>
          <ul class="games">
            {#each games as g (g.card.key)}
              <li><Button onclick={() => onpick(g.card, picked.row)}>{g.label}</Button></li>
            {/each}
          </ul>
        {/if}
      </Card>
    {:else}
      <p class="mute intro">{t.intro}</p>
      <div class="tiles">
        {#each TOOLS as item (item.id)}
          <article class="tile">
            <span class="icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path d={icons[item.id] ?? icons["game-settings"]} /></svg></span>
            <h3>{item.title}</h3>
            <p class="mute">{item.blurb}</p>
            <div><Button onclick={() => (tool = item)}>{t.open}</Button></div>
          </article>
        {/each}
        <article class="tile">
          <span class="icon"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13" /></svg></span>
          <h3>{m.title}</h3>
          <p class="mute">{m.blurb}</p>
          <div><Button onclick={() => (managing = true)}>{m.open}</Button></div>
        </article>
      </div>
    {/if}
  </div>
</ScrollPage>

<style>
  .page { padding: 24px 28px 40px; }
  .intro { margin-bottom: 18px; }
  .gap { margin: 12px 0; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 18px; }
  .tile { display: grid; gap: 8px; grid-template-rows: auto auto 1fr auto; padding: 20px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .icon { display: grid; place-items: center; width: 34px; height: 34px; margin-bottom: 4px; border-radius: 8px; background: var(--panel2); color: var(--brass); }
  svg { width: 21px; height: 21px; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  h3 { font-size: 15px; font-weight: 600; }
  .tile p { font-size: 13.5px; }
  .tile div { margin-top: 6px; }
  .games { display: flex; flex-wrap: wrap; gap: 8px; padding: 0; list-style: none; }
</style>
