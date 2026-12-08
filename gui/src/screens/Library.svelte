<script lang="ts">
  import Select from "../components/ui/Select.svelte";
  import RatingSelect from "../components/ui/RatingSelect.svelte";
  import { onMount } from "svelte";
  import { checkCovers } from "../lib/coverCheck";
  import { fetchCovers, listGames, onLibraryStale, setFavourite, type GameCard as Card } from "../lib/api";
  import { applyFilters, clickSort, sortGames, type SortKey, type View } from "../lib/filter";
  import { library, strings } from "../lib/strings";
  import { storeLabel } from "../lib/format";
  import GameCard from "../components/GameCard.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import Button from "../components/ui/Button.svelte";
  import Chip from "../components/ui/Chip.svelte";
  import { libraryView, listed } from "../lib/libraryView.svelte";

  // `preset` is the view the page opens on (the Settings choice, or Patched for Installed); `slot` keeps each entry point's search and filters apart.
  let { onopen, onaddfolder, preset = "all", slot = "library" }: { onopen: (g: Card) => void; onaddfolder: () => void; preset?: View; slot?: string } = $props();

  // A list from an earlier visit shows straight away and is refreshed behind it.
  let games: Card[] = $state(listed.games ?? []);
  let loading = $state(listed.games === null);
  let error: string | null = $state(null);
  let refreshing = $state(false);
  // Kept outside the page, so the search and filters are still there after opening a game.
  // svelte-ignore state_referenced_locally
  const kept = libraryView(slot, preset);

  const filters = (v: View) => ({ view: v, query: kept.query, ratings: kept.rating ? [kept.rating as Card["rating"]] : [], stores: kept.store ? [kept.store] : [] });
  const stores = $derived([...new Set(games.map((g) => g.store).filter((s): s is string => !!s))].sort());
  const chipViews = Object.keys(library.views) as View[];

  const shown = $derived(
    sortGames(applyFilters(games, filters(kept.view)), kept.sort, kept.descending),
  );

  async function load() {
    loading = listed.games === null;
    refreshing = true;
    error = null;
    try {
      games = (await listGames()).games;
      listed.games = games;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
      refreshing = false;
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
    void load().then(() => checkCovers("library", fetchCovers, load));
    // A run just finished, so statuses on the cards may have changed.
    let off: (() => void) | undefined;
    onLibraryStale(() => void load()).then((f) => (off = f));
    return () => off?.();
  });
</script>

<section>
  <PageHeader title={preset === "patched" ? strings.nav.installed : strings.nav.library}>
    {#snippet actions()}
      <input class="search" type="search" placeholder={library.search} bind:value={kept.query} aria-label={library.search} />
      <button class="refresh" class:spin={refreshing} onclick={() => void load()} title={library.scan} aria-label={library.scan}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12a9 9 0 1 1-2.64-6.36"/><path d="M21 3v6h-6"/></svg>
      </button>
    {/snippet}
  </PageHeader>

  <div class="bar">
    <div class="chips">
      {#each chipViews as v}
        <Chip on={kept.view === v} onclick={() => (kept.view = v)}>{library.views[v]} {applyFilters(games, filters(v)).length}</Chip>
      {/each}
    </div>
    <RatingSelect value={kept.rating} none={library.anyRating} label="Rating" onchange={(v) => (kept.rating = v)} />
    <Select value={kept.store} label="Store" onchange={(v) => (kept.store = v)} choices={[{ id: "", text: library.anyStore }, ...stores.map((s) => ({ id: s, text: storeLabel(s) }))]} />
    <Select value={kept.sort} label="Sort by" onchange={(v) => { kept.sort = v as typeof kept.sort; kept.descending = false; }} choices={Object.entries(library.sort).map(([id, text]) => ({ id, text }))} />
    <div class="toggle">
      <button class:on={kept.layout === "grid"} onclick={() => (kept.layout = "grid")} aria-label={library.grid} aria-pressed={kept.layout === "grid"}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z" /></svg>
      </button>
      <button class:on={kept.layout === "list"} onclick={() => (kept.layout = "list")} aria-label={library.list} aria-pressed={kept.layout === "list"}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16" /></svg>
      </button>
    </div>
  </div>

  <div class="page">
    {#if loading}
      <p class="note">{library.loading}</p>
    {:else if error}
      <div class="note">
        <p>{error}</p>
        <Button onclick={load}>{library.retry}</Button>
      </div>
    {:else if shown.length === 0}
      <p class="note">{library.nothing}</p>
    {:else if kept.layout === "list"}
      <div class="list">
        <div class="cols">
          <span></span>
          {#each [["name", library.columns.game, ""], ["year", library.columns.year, "wide"], ["store", library.columns.store, "wide"], ["api", library.columns.api, ""], ["rating", library.columns.rating, ""], ["status", library.columns.status, ""]] as [key, label, cls] (key)}
            <button class="colbtn {cls}" class:on={kept.sort === key} onclick={() => ({ key: kept.sort, descending: kept.descending } = clickSort({ key: kept.sort, descending: kept.descending }, key as SortKey))} aria-label={`Sort by ${label}`}>
              {label}{#if kept.sort === key}<span class="dir" aria-hidden="true">{kept.descending ? "▼" : "▲"}</span>{/if}
            </button>
          {/each}
        </div>
        {#each shown as game (game.key)}
          <GameCard {game} layout={kept.layout} onstar={star} {onopen} />
        {/each}
      </div>
    {:else}
      <div class="grid">
        {#each shown as game (game.key)}
          <GameCard {game} layout={kept.layout} onstar={star} {onopen} />
        {/each}
      </div>
    {/if}
    {#if preset === "all" && !loading}
      <p class="notlisted">{library.notListed} <button class="link" onclick={onaddfolder}>{library.byFolder}</button>.</p>
    {/if}
  </div>
</section>

<style>
  .notlisted { margin-top: 22px; color: var(--mute); font-size: var(--fs-small); }
  .link { height: auto; padding: 0; border: 0; background: none; color: var(--brass); font: inherit; text-decoration: underline; cursor: pointer; }
  .search { width: 300px; }
  .refresh { display: grid; place-items: center; width: 34px; height: 34px; padding: 0; border: 1px solid var(--line); border-radius: var(--r-btn); background: var(--panel); color: var(--text); cursor: pointer; }
  .refresh:hover { background: var(--panel2); }
  @media (prefers-reduced-motion: no-preference) { .spin svg { animation: turn 0.9s linear infinite; } }
  @keyframes turn { to { transform: rotate(360deg); } }
  /* Pinned under the page header, so the filters stay in reach while the games scroll. */
  .bar { position: sticky; top: 62px; z-index: 10; display: flex; gap: 10px; align-items: center; padding: 16px 28px; background: var(--bg); }
  .chips { display: flex; flex: 1; gap: 8px; min-width: 0; flex-wrap: wrap; }
  .page { padding: 4px 28px 28px; }
  .toggle { display: flex; }
  .toggle button { display: grid; place-items: center; width: 40px; height: 34px; border: 1px solid var(--line); border-left-width: 0; background: var(--panel); color: var(--mute); cursor: pointer; }
  .toggle button:first-child { border-left-width: 1px; border-radius: var(--r-btn) 0 0 var(--r-btn); }
  .toggle button:last-child { border-radius: 0 var(--r-btn) var(--r-btn) 0; }
  .toggle .on { background: var(--panel2); color: var(--text); }
  svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.7; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 18px; }
  /* The year and store columns drop out in a narrow window so the name keeps room. */
  .list { --cols: 32px minmax(160px, 2.2fr) 60px 90px 120px 120px 150px; overflow: clip; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  /* The header row stays just under the page's own pinned title bar while the list scrolls under it. */
  .cols { position: sticky; top: var(--head-h, 62px); z-index: 3; display: grid; grid-template-columns: var(--cols); gap: 12px; padding: 12px 14px; border-bottom: 1px solid var(--line); background: var(--panel); color: var(--mute); font-size: 12.5px; font-weight: 500; }
  .colbtn { display: inline-flex; gap: 5px; align-items: center; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .colbtn:hover, .colbtn.on { color: var(--text); }
  .dir { font-size: 9px; }
  .note { color: var(--mute); }
  @media (max-width: 1100px) { .list { --cols: 32px minmax(160px, 1fr) 120px 120px 150px; } .wide { display: none; } }
</style>
