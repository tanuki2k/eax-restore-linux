<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { listGames, type GameCard } from "../lib/api";
  import { gamesOnThisPc, TOOLS, type InstalledGame, type Tool } from "../lib/tools";
  import { manageText as m, tools as t } from "../lib/strings";
  import ManageInstalls from "../components/ManageInstalls.svelte";
  import DirectMusic from "../components/DirectMusic.svelte";
  import ToolTable from "../components/ToolTable.svelte";
  import { guard } from "../lib/guard.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import Tile from "../components/ui/Tile.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Button from "../components/ui/Button.svelte";
  
  let { onremove }: { onremove: (card: GameCard) => void } = $props();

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
    {:else}
      <p class="mute intro">{t.intro}</p>
      <div class="tiles">
        {#each TOOLS as item (item.id)}
          <Tile icon={icons[item.id]} title={item.title} blurb={item.blurb}>
            <Button onclick={() => (tool = item)}>{t.open}</Button>
          </Tile>
        {/each}
        <Tile icon="M4 7h16M9 7V5h6v2M6 7l1 13h10l1-13" title={m.title} blurb={m.blurb}>
          <Button onclick={() => (managing = true)}>{m.open}</Button>
        </Tile>
      </div>
    {/if}
  </div>
</ScrollPage>

<style>
  .page { padding: 24px 28px 40px; }
  .intro { margin-bottom: 18px; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 18px; }
</style>
