<script lang="ts">
  import { onMount } from "svelte";
  import { fetchCovers, listGames, onLibraryStale, setFavourite, type GameCard as Card } from "../lib/api";
  import { applyFilters, sortGames, type SortKey, type View } from "../lib/filter";
  import { library } from "../lib/strings";
  import GameCard from "../components/GameCard.svelte";

  // `preset` is the view the page opens on; Installed opens it on games that have the fix.
  let { onopen, preset = "all" }: { onopen: (g: Card) => void; preset?: View } = $props();

  let games: Card[] = $state([]);
  let loading = $state(true);
  let error: string | null = $state(null);
  // svelte-ignore state_referenced_locally
  let view: View = $state(preset);
  let query = $state("");
  let sort: SortKey = $state("name");
  let layout: "grid" | "list" = $state("grid");

  const shown = $derived(
    sortGames(applyFilters(games, { view, query, ratings: [], stores: [] }), sort, false),
  );

  async function load() {
    loading = true;
    error = null;
    try {
      games = (await listGames()).games;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  async function star(g: Card) {
    if (!g.favourite_key) return;
    const on = !g.favourite;
    // Both copies of a game in two stores share one star.
    games = games.map((x) => (x.favourite_key === g.favourite_key ? { ...x, favourite: on } : x));
    try {
      await setFavourite(g.favourite_key, on);
    } catch (e) {
      error = String(e);
      await load();
    }
  }

  onMount(() => {
    void load().then(() => fetchCovers()
        .then((n) => {
          if (n > 0) void load();
        })
        .catch(() => {}));
    // A run just finished, so statuses on the cards may have changed.
    let off: (() => void) | undefined;
    onLibraryStale(() => void load()).then((f) => (off = f));
    return () => off?.();
  });
</script>

<section>
  <header>
    <input type="search" placeholder={library.search} bind:value={query} aria-label={library.search} />
    <select bind:value={view} aria-label="View">
      {#each Object.entries(library.views) as [id, label]}<option value={id}>{label}</option>{/each}
    </select>
    <select bind:value={sort} aria-label="Sort by">
      {#each Object.entries(library.sort) as [id, label]}<option value={id}>{label}</option>{/each}
    </select>
    <div class="toggle">
      <button class:on={layout === "grid"} onclick={() => (layout = "grid")} aria-label={library.grid}>▦</button>
      <button class:on={layout === "list"} onclick={() => (layout = "list")} aria-label={library.list}>☰</button>
    </div>
    <span class="count">{library.count(shown.length)}</span>
  </header>

  {#if loading}
    <p class="note">{library.loading}</p>
  {:else if error}
    <div class="note">
      <p>{error}</p>
      <button onclick={load}>{library.retry}</button>
    </div>
  {:else if shown.length === 0}
    <p class="note">{library.nothing}</p>
  {:else}
    <div class={layout}>
      {#each shown as game (game.key)}
        <GameCard {game} {layout} onstar={star} {onopen} />
      {/each}
    </div>
  {/if}
</section>

<style>
  section { padding: 0 28px 22px; }
  /* Stays at the top of the window while the games scroll under it. */
  header {
    position: sticky;
    top: 0;
    z-index: 10;
    display: flex;
    gap: 10px;
    align-items: center;
    padding: 22px 0 14px;
    background: var(--bg);
  }
  .toggle button, .note button {
    height: 34px;
    padding: 7px 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--panel);
    color: var(--text);
  }
  input { flex: 1; max-width: 360px; }
  .toggle { display: flex; }
  .toggle button { border-radius: 0; cursor: pointer; }
  .toggle button:first-child { border-radius: 8px 0 0 8px; }
  .toggle button:last-child { border-radius: 0 8px 8px 0; }
  .toggle .on { background: var(--panel2); color: var(--brass); }
  .count { margin-left: auto; color: var(--mute); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(176px, 1fr)); gap: 16px; }
  .note { color: var(--mute); }
</style>
