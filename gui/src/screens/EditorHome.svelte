<script lang="ts">
  import Select from "../components/ui/Select.svelte";
  import { onMount } from "svelte";
  import type { GameCard as Card } from "../lib/api";
  import {
    buildTag,
    cardState,
    cardStores,
    clickEditorSort,
    editorChips,
    filterEditorRows,
    sortEditorRows,
    startsDescending,
    type EditorFolder,
    type EditorGroup,
    type EditorRow,
    type EditorSort,
  } from "../lib/editor";
  import { checkCovers } from "../lib/coverCheck";
  import { fetchEditorCovers } from "../lib/api";
  import { ed, loadEditorList, rebuild, refreshRows, rescanList } from "../lib/editorList.svelte";
  import { editorText as t, library, strings } from "../lib/strings";
  import { apiLabel } from "../lib/format";
  import Pill from "../components/ui/Pill.svelte";
  import EditorBanner from "../components/EditorBanner.svelte";
  import GameCard from "../components/GameCard.svelte";
  import EditorList from "../components/EditorList.svelte";
  import Rating from "../components/Rating.svelte";
  import ErrorDialog from "../components/form/ErrorDialog.svelte";
  import Banner from "../components/ui/Banner.svelte";
  import Button from "../components/ui/Button.svelte";
  import TextLink from "../components/ui/TextLink.svelte";
  import Chip from "../components/ui/Chip.svelte";
  import IconButton from "../components/ui/IconButton.svelte";
  import ListHead from "../components/ui/ListHead.svelte";
  import FilterBar from "../components/ui/FilterBar.svelte";
  import FilterField from "../components/ui/FilterField.svelte";
  import PinnedBar from "../components/ui/PinnedBar.svelte";
  import SearchBox from "../components/ui/SearchBox.svelte";
  import SortButton from "../components/ui/SortButton.svelte";
  import ViewToggle from "../components/ui/ViewToggle.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import { wholeGrid } from "../lib/grid";

  let { onopen, onsubmit }: { onopen: (folder: EditorFolder, id: string) => void; onsubmit: () => void } = $props();

  const shown = $derived(sortEditorRows(filterEditorRows(ed.rows, { group: ed.group, query: ed.query, store: ed.store }), ed.sort, ed.descending));
  const chips = $derived(editorChips(ed.rows));
  // The class names which widths a column drops out at.
  const columns: [EditorSort, string][] = [
    ["name", ""], ["year", "c-year"], ["api", "c-api"], ["settings", "c-settings"], ["unverified", "c-unverified"], ["rating", ""], ["edited", ""], ["created", "c-created"],
  ];
  const changed = $derived(ed.rows.filter((r) => buildTag(r) !== null).length);

  const chipLabel = (id: EditorGroup) => (id === "all" ? t.chips.all : id === "draft" ? t.chips.draft : strings.rating[id]);

  /** A profile as the Library's card, so the Editor shows the same cards. */
  function card(r: EditorRow): Card {
    const known = ["verified", "playable", "unsupported", "unknown"];
    return {
      key: `${r.folder}/${r.id}`,
      favourite_key: null,
      api: null,
      name: r.name,
      year: [r.year, r.api ? apiLabel(r.api) : ""].filter(Boolean).join(" · "),
      store: null,
      via: cardStores(r).map((k) => t.stores[k]).join(" · "),
      rating: (known.includes(r.compatibility) ? r.compatibility : "unknown") as Card["rating"],
      status: "not_on_pc",
      favourite: false,
      art: r.art ?? null,
      icon: null,
    };
  }

  const rowOf = new Map<string, EditorRow>();
  $effect(() => {
    rowOf.clear();
    for (const r of ed.rows) rowOf.set(`${r.folder}/${r.id}`, r);
  });
  const open = (c: Card) => {
    const r = rowOf.get(c.key);
    if (r) onopen(r.folder, r.id);
  };

  onMount(() => {
    const ready = ed.phase === "ready" ? Promise.resolve() : loadEditorList();
    void ready.then(() => checkCovers("editor", fetchEditorCovers, refreshRows));
  });
</script>

{#snippet tagsFor(r: EditorRow)}
  {@const state = cardState(r)}
  <div class="line">
    {#if state}
      <span title={state === "changed" || state === "notbuilt" ? t.tagTitle(buildTag(r)?.fields ?? []) : undefined}>
        <Pill tone={{ draft: "warn", changed: "blue", notbuilt: "alert", current: "good" }[state] as "warn"}>{t.state[state]}</Pill>
      </span>
    {/if}
    {#if r.unverified > 0}
      <span class="flag" title={t.unverifiedTitle(r.unverified)}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3 2 21h20L12 3Zm0 7v5m0 3v.01" /></svg>{r.unverified}</span>
    {/if}
  </div>
{/snippet}

<ScrollPage>
  {#snippet header()}
    <EditorBanner />
    <PageHeader title={t.pageTitle}>
      {#snippet actions()}
        <SearchBox bind:value={ed.query} label={t.search} />
        <IconButton icon="refresh" spin={ed.refreshing} label={t.refresh} onclick={() => void rescanList()} />
        <IconButton icon="add" label={t.add} onclick={() => (ed.adding = true)} />
      {/snippet}
    </PageHeader>
  {/snippet}

  {#if ed.phase === "preparing"}
    <p class="note pad">{t.preparing}</p>
  {:else if ed.phase === "failed"}
    <div class="note pad">
      <p class="error" role="alert">{ed.error ?? t.prepareFailed}</p>
      <Button onclick={loadEditorList}>{t.retry}</Button>
    </div>
  {:else}
    <div class="contain"><div class="scope">
    <PinnedBar>
      <FilterBar active={ed.store ? 1 : 0} onreset={() => (ed.store = "")}>
        {#snippet pills()}
          {#each chips as c (c.id)}
            <Chip on={ed.group === c.id} icon={c.id === "all" ? "layers" : undefined} onclick={() => (ed.group = c.id)}>
              {#if c.id === "draft"}<svg class="draftmark" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" /></svg>{:else if c.id !== "all"}<span class="chipicon"><Rating rating={c.id} bare /></span>{/if}{chipLabel(c.id)} {c.count}
            </Chip>
          {/each}
        {/snippet}
        {#snippet panel()}
        <FilterField label="Store"><Select value={ed.store} label="Store" onchange={(v) => (ed.store = v)} choices={[{ id: "", text: t.anyStore }, { id: "digital", text: t.digitalStores }, ...Object.entries(t.stores).map(([id, text]) => ({ id, text }))]} /></FilterField>
        {#if ed.layout === "grid"}<FilterField label="Sort by"><Select value={ed.sort} label="Sort by" onchange={(v) => { ed.sort = v as typeof ed.sort; ed.descending = startsDescending(ed.sort); }} choices={Object.entries(t.sorts).map(([id, text]) => ({ id, text }))} /></FilterField>{/if}
        {/snippet}
        {#snippet controls()}
        <ViewToggle value={ed.layout} gridLabel={library.grid} listLabel={library.list} onchange={(v) => (ed.layout = v)} />
        {/snippet}
      </FilterBar>
      {#if shown.length > 0 && ed.layout === "list"}
        <div class="headrow">
          <ListHead flush>
            {#each columns as [key, cls] (key)}
              {@const label = key === "name" ? library.columns.game : t.sorts[key]}
              <SortButton {cls} active={ed.sort === key} descending={ed.descending} label={t.sortBy(label)} onclick={() => ({ key: ed.sort, descending: ed.descending } = clickEditorSort({ key: ed.sort, descending: ed.descending }, key))}>{label}</SortButton>
            {/each}
            <SortButton active={ed.sort === "state"} descending={ed.descending} label={t.sortBy(t.columnTags)} onclick={() => ({ key: ed.sort, descending: ed.descending } = clickEditorSort({ key: ed.sort, descending: ed.descending }, "state"))}>{t.columnTags}</SortButton>
          </ListHead>
        </div>
      {/if}
    </PinnedBar>

    <div class="page" class:flush={ed.layout === "list"}>
      {#if ed.rebuilt || ed.stale.length > 0 || shown.length === 0}
        <div class="cards">
          {#if ed.rebuilt}
            <Banner inline tone="good"><span>{t.rebuilt}</span><TextLink onclick={() => (ed.rebuilt = false)}>{t.bannerDismiss}</TextLink></Banner>
          {/if}
          {#if ed.stale.length > 0}
            <Banner inline><span>{t.stale(ed.stale)}</span>{#if ed.tools}<Button disabled={ed.rebuilding} onclick={rebuild}>{ed.rebuilding ? t.rebuilding : t.rebuild}</Button>{/if}</Banner>
          {/if}
          {#if shown.length === 0}<Banner inline tone="blue">{t.none}</Banner>{/if}
        </div>
      {/if}
      {#if shown.length === 0}
        <!-- The card above says so. -->
      {:else if ed.layout === "list"}
        <EditorList rows={shown} onopen={(r) => onopen(r.folder, r.id)} />
      {:else}
        <div class="grid" use:wholeGrid={{ min: 190, gap: 18 }}>
          {#each shown as r (r.folder + "/" + r.id)}
            <GameCard game={card(r)} layout="grid" draft={r.folder === "drafts"} coverScope="editor" onopen={open}>
              {#snippet tags()}{@render tagsFor(r)}{/snippet}
            </GameCard>
          {/each}
        </div>
      {/if}
    </div>
    </div></div>
  {/if}

  {#snippet footer()}
    {#if ed.phase !== "preparing" && ed.phase !== "failed"}
      <footer>
        <span class="info">
          {#if ed.branch}{t.branch} <strong>{ed.branch}</strong>{/if}
          {#if ed.tools && changed > 0}<span class="sep">·</span><span class="changed">{t.changedSince(changed)}</span>{/if}
        </span>
        <span class="acts">
          {#if ed.tools}<Button disabled={ed.rebuilding} onclick={rebuild}>{ed.rebuilding ? t.rebuilding : t.rebuild}</Button>{/if}
          <Button kind="primary" onclick={onsubmit}>{t.submit}</Button>
        </span>
      </footer>
    {/if}
  {/snippet}
</ScrollPage>

{#if ed.alert}
  <ErrorDialog
    title={ed.alert.title}
    intro={ed.alert.intro}
    problems={ed.alert.problems}
    onclose={() => (ed.alert = null)}
    onopen={(folder, id) => {
      ed.alert = null;
      onopen(folder as EditorFolder, id);
    }}
  />
{/if}

<style>
  .pad { padding: 24px 28px; }
  .note { color: var(--mute); }
  .headrow { padding: 0 28px; }
  .page { flex: 1; padding: 4px 28px 28px; }
  .page.flush { padding-top: 0; }
  .cards { display: grid; gap: 10px; margin-bottom: 14px; }
  .contain { flex: 1; container: list / inline-size; }
  /* The list's columns, for its header and its rows. A narrower window gives up columns, least needed first, so the name keeps room.
     The sort menu still reaches them. */
  .scope { --cols: minmax(150px, 1fr) 56px 108px 76px 96px 104px 96px 96px 140px; }
  @container list (max-width: 1000px) {
    .scope { --cols: minmax(150px, 1fr) 56px 76px 96px 104px 96px 90px; }
    .scope :global(.c-api), .scope :global(.c-created) { display: none; }
  }
  @container list (max-width: 760px) {
    .scope { --cols: minmax(140px, 1fr) 104px 96px 80px; }
    .scope :global(.c-year), .scope :global(.c-settings), .scope :global(.c-unverified) { display: none; }
  }
  /* The columns are then set to whole pixels by `wholeGrid`; this is how they look until it runs. */
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 18px; }
  /* Sits below the scrolling part, so the scrollbar ends above it. */
  footer { display: flex; gap: 12px; align-items: center; justify-content: space-between; box-sizing: border-box; height: var(--foot-h); padding: 0 28px; border-top: 1px solid var(--line); background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  footer :global(button) { height: 42px; padding: 0 20px; font-size: var(--fs-head); }
  .info strong { color: var(--text); font-weight: 500; }
  .sep { margin: 0 8px; }
  .changed { color: var(--brass); }
  .acts { display: flex; gap: 8px; }
  .acts :global(button) { height: var(--h-compact); padding: 0 12px; font-size: var(--fs-small); }
  /* The line keeps its height with or without a pill, so every card is as tall as the next. */
  .line { display: flex; gap: 8px; align-items: center; justify-content: space-between; min-height: 24px; }
  .flag { display: inline-flex; gap: 5px; align-items: center; margin-left: auto; color: var(--warn); font-size: var(--fs-small); white-space: nowrap; }
  .flag svg { width: 13px; height: 13px; fill: none; stroke: currentColor; stroke-width: 2; }
  .chipicon { display: inline-flex; margin-right: 5px; }
  .draftmark { width: 13px; height: 13px; margin: 0 5px 0 0; fill: none; stroke: currentColor; stroke-width: 2; stroke-dasharray: 3 3; }
</style>
