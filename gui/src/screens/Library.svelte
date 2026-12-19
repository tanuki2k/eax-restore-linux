<script lang="ts">
  import Select from "../components/ui/Select.svelte";
  import RatingSelect from "../components/ui/RatingSelect.svelte";
  import { onMount } from "svelte";
  import { checkCovers, forgetCoverCheck } from "../lib/coverCheck";
  import { fetchCovers, listGames, onLibraryStale, setFavourite, type GameCard as Card } from "../lib/api";
  import type { IconName } from "../lib/icons";
  import { applyFilters, clickSort, sortGames, type SortKey, type View } from "../lib/filter";
  import { addToLibrary, library, strings } from "../lib/strings";
  import { storeLabel } from "../lib/format";
  import GameCard from "../components/GameCard.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import { wholeGrid } from "../lib/grid";
  import Button from "../components/ui/Button.svelte";
  import Chip from "../components/ui/Chip.svelte";
  import IconButton from "../components/ui/IconButton.svelte";
  import ListHead from "../components/ui/ListHead.svelte";
  import FilterBar from "../components/ui/FilterBar.svelte";
  import FilterField from "../components/ui/FilterField.svelte";
  import PinnedBar from "../components/ui/PinnedBar.svelte";
  import RowList from "../components/ui/RowList.svelte";
  import SearchBox from "../components/ui/SearchBox.svelte";
  import SortButton from "../components/ui/SortButton.svelte";
  import ViewToggle from "../components/ui/ViewToggle.svelte";
  import { libraryView, listed } from "../lib/libraryView.svelte";

  // `preset` is the view the page opens on, as chosen in Settings.
  let { onopen, onadd, preset = "all" }: { onopen: (g: Card) => void; onadd: () => void; preset?: View } = $props();

  // A list from an earlier visit shows straight away and is refreshed behind it.
  let games: Card[] = $state(listed.games ?? []);
  let loading = $state(listed.games === null);
  let error: string | null = $state(null);
  let refreshing = $state(false);
  // Kept outside the page, so the search and filters are still there after opening a game.
  // svelte-ignore state_referenced_locally
  const kept = libraryView(preset);

  const filters = (v: View) => ({ view: v, query: kept.query, ratings: kept.rating ? [kept.rating as Card["rating"]] : [], stores: kept.store ? [kept.store] : [], launchers: kept.launcher ? [kept.launcher] : [] });
  const stores = $derived([...new Set(games.map((g) => g.store).filter((s): s is string => !!s))].sort());
  const origins = $derived([
    ...(games.some((g) => !g.store && !g.manual) ? [{ id: "retail", text: library.retail }] : []),
    ...(games.some((g) => g.manual) ? [{ id: "manual", text: library.manual }] : []),
  ]);
  const launchers = $derived([...new Set(games.map((g) => g.via).filter((l): l is string => !!l))].sort());
  const chipViews = Object.keys(library.views) as View[];
  const VIEW_ICON: Record<View, IconName> = { all: "layers", mine: "desktop", patched: "speaker", favourites: "star" };

  const columns: [SortKey, string, string][] = [
    ["name", library.columns.game, ""],
    ["year", library.columns.year, "wide"],
    ["store", library.columns.store, "wide"],
    ["api", library.columns.api, ""],
    ["rating", library.columns.rating, ""],
    ["status", library.columns.status, ""],
  ];
  const sortOn = (key: SortKey) => ({ key: kept.sort, descending: kept.descending } = clickSort({ key: kept.sort, descending: kept.descending }, key));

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

{#snippet listHead()}
  <div class="headrow">
    <ListHead flush>
      <span></span>
      {#each columns as [key, label, cls] (key)}
        <SortButton {cls} active={kept.sort === key} descending={kept.descending} label={`Sort by ${label}`} onclick={() => sortOn(key)}>{label}</SortButton>
      {/each}
    </ListHead>
  </div>
{/snippet}

<ScrollPage>
  {#snippet header()}
  <PageHeader title={strings.nav.library}>
    {#snippet actions()}
      <SearchBox bind:value={kept.query} label={library.search} />
      <IconButton icon="refresh" spin={refreshing} label={library.scan} onclick={() => void load().then(() => { forgetCoverCheck("library"); return checkCovers("library", fetchCovers, load); })} />
      <IconButton icon="add" label={addToLibrary.button} onclick={onadd} />
    {/snippet}
  </PageHeader>
  {/snippet}

  <div class="scope">
    <PinnedBar>
      <FilterBar active={[kept.rating, kept.store, kept.launcher].filter(Boolean).length} onreset={() => { kept.rating = ""; kept.store = ""; kept.launcher = ""; }}>
        {#snippet pills()}
          {#each chipViews as v}
            <Chip on={kept.view === v} icon={VIEW_ICON[v]} onclick={() => (kept.view = v)}>{library.views[v]} {applyFilters(games, filters(v)).length}</Chip>
          {/each}
        {/snippet}
        {#snippet panel()}
        <FilterField label="Rating"><RatingSelect value={kept.rating} none={library.anyRating} label="Rating" onchange={(v) => (kept.rating = v)} /></FilterField>
        <FilterField label="Store"><Select value={kept.store} label="Store" onchange={(v) => (kept.store = v)} choices={[{ id: "", text: library.anyStore }, ...stores.map((s) => ({ id: s, text: storeLabel(s) })), ...origins]} /></FilterField>
        <FilterField label="Launcher"><Select value={kept.launcher} label="Launcher" onchange={(v) => (kept.launcher = v)} choices={[{ id: "", text: library.anyLauncher }, ...launchers.map((l) => ({ id: l, text: l }))]} /></FilterField>
        {#if kept.layout === "grid"}<FilterField label="Sort by"><Select value={kept.sort} label="Sort by" onchange={(v) => { kept.sort = v as typeof kept.sort; kept.descending = false; }} choices={Object.entries(library.sort).map(([id, text]) => ({ id, text }))} /></FilterField>{/if}
        {/snippet}
        {#snippet controls()}
        <ViewToggle value={kept.layout} gridLabel={library.grid} listLabel={library.list} onchange={(v) => (kept.layout = v)} />
        {/snippet}
      </FilterBar>
      {#if !loading && !error && shown.length > 0 && kept.layout === "list"}{@render listHead()}{/if}
    </PinnedBar>

    <div class="page" class:flush={kept.layout === "list"}>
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
        <RowList as="div">
          {#each shown as game (game.key)}
            <GameCard {game} layout={kept.layout} coverScope="library" onstar={star} {onopen} />
          {/each}
        </RowList>
      {:else}
        <div class="grid" use:wholeGrid={{ min: 190, gap: 18 }}>
          {#each shown as game (game.key)}
            <GameCard {game} layout={kept.layout} coverScope="library" onstar={star} {onopen} />
          {/each}
        </div>
      {/if}
    </div>
  </div>
</ScrollPage>

<style>
  .headrow { padding: 0 28px; }
  .page { padding: 4px 28px 28px; }
  .page.flush { padding-top: 0; }
  /* The columns are then set to whole pixels by `wholeGrid`; this is how they look until it runs. */
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 18px; }
  /* The list's columns, for its header and its rows. The year and store columns drop out in a narrow window so the name keeps room. */
  .scope { --cols: 32px minmax(160px, 2.2fr) 60px 90px 120px 120px 150px; }
  .note { color: var(--mute); }
  @media (max-width: 1100px) { .scope { --cols: 32px minmax(160px, 1fr) 120px 120px 150px; } .scope :global(.wide) { display: none; } }
</style>
