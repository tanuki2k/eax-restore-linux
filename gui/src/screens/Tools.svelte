<script lang="ts">
  import { onMount } from "svelte";
  import { listGames, type GameCard } from "../lib/api";
  import { installedGames, TOOLS, type InstalledGame, type Tool } from "../lib/tools";
  import { tools as t } from "../lib/strings";

  let { onpick, onlibrary }: { onpick: (card: GameCard, row: string) => void; onlibrary: () => void } =
    $props();

  let games: InstalledGame[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);
  let tool: Tool | null = $state(null);

  onMount(async () => {
    try {
      games = installedGames((await listGames()).games);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  });
</script>

<section>
  <h1>{t.title}</h1>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if tool}
    {@const picked = tool}
    <button class="back" onclick={() => (tool = null)}>← {t.back}</button>
    <h2>{picked.title}</h2>
    <p class="mute">{picked.blurb}</p>
    {#if loading}
      <p class="mute">…</p>
    {:else if games.length === 0}
      <p>{t.none}</p>
      <button onclick={onlibrary}>{t.toLibrary}</button>
    {:else}
      <p class="mute">{t.pickGame}</p>
      <ul class="games">
        {#each games as g (g.card.key)}
          <li><button onclick={() => onpick(g.card, picked.row)}>{g.label}</button></li>
        {/each}
      </ul>
    {/if}
  {:else}
    <p class="mute">{t.intro}</p>
    <div class="tiles">
      {#each TOOLS as item (item.id)}
        <button class="tile" onclick={() => (tool = item)}>
          <strong>{item.title}</strong>
          <span class="mute">{item.blurb}</span>
        </button>
      {/each}
    </div>
  {/if}
</section>

<style>
  section { padding: 22px 28px 40px; max-width: 900px; }
  h1 { font-size: 22px; margin-bottom: 6px; }
  h2 { margin: 18px 0 6px; font-size: 16px; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .tiles { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px; margin-top: 16px; }
  .tile { display: grid; gap: 6px; align-content: start; padding: 14px; border: 1px solid var(--line); border-radius: 10px; background: var(--panel); color: var(--text); text-align: left; cursor: pointer; }
  .tile:hover { border-color: var(--brass); }
  .games { display: grid; gap: 6px; padding: 0; list-style: none; margin-top: 8px; }
  .games button, .back, section > button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); color: var(--text); cursor: pointer; }
  .back { position: sticky; top: 10px; z-index: 5; margin-bottom: 8px; }
</style>
