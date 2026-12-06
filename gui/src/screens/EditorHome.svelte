<script lang="ts">
  import Select from "../components/ui/Select.svelte";
  import { onMount } from "svelte";
  import type { GameCard as Card } from "../lib/api";
  import {
    buildTag,
    editorChips,
    editorTags,
    filterEditorRows,
    sortEditorRows,
    type EditorFolder,
    type EditorGroup,
    type EditorRow,
  } from "../lib/editor";
  import { checkCovers } from "../lib/coverCheck";
  import { fetchEditorCovers } from "../lib/api";
  import { ed, loadEditorList, rebuild, refreshRows } from "../lib/editorList.svelte";
  import { editorText as t, library, strings } from "../lib/strings";
  import EditorBanner from "../components/EditorBanner.svelte";
  import GameCard from "../components/GameCard.svelte";
  import Rating from "../components/Rating.svelte";
  import Button from "../components/ui/Button.svelte";
  import Chip from "../components/ui/Chip.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";

  let { onopen, onsubmit }: { onopen: (folder: EditorFolder, id: string) => void; onsubmit: () => void } = $props();

  const shown = $derived(sortEditorRows(filterEditorRows(ed.rows, { group: ed.group, query: ed.query, store: ed.store }), ed.sort));
  const chips = $derived(editorChips(ed.rows));
  const changed = $derived(ed.rows.filter((r) => buildTag(r) !== null).length);

  const chipLabel = (id: EditorGroup) => (id === "all" ? t.chips.all : id === "draft" ? t.chips.draft : strings.rating[id]);

  /** A profile as the Library's card, so the Editor shows the same cards. */
  function card(r: EditorRow): Card {
    const store = r.steam != null ? "steam" : r.gog != null ? "gog" : null;
    const known = ["verified", "playable", "unsupported", "unknown"];
    return {
      key: `${r.folder}/${r.id}`,
      favourite_key: null,
      name: r.name,
      year: "",
      store,
      via: null,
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
  {#each editorTags(r) as tag}
    <span class="tag {tag.kind}" title={tag.kind === "changed" || tag.kind === "notbuilt" ? t.tagTitle(buildTag(r)?.fields ?? []) : undefined}>{tag.text}</span>
  {/each}
{/snippet}

<section>
  <EditorBanner />
  <PageHeader title={t.pageTitle}>
    {#snippet actions()}
      <input class="search" type="search" placeholder={t.search} bind:value={ed.query} aria-label={t.search} />
      <button class="add" onclick={() => (ed.adding = true)} title={t.add} aria-label={t.add}>
        <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
      </button>
    {/snippet}
  </PageHeader>

  {#if ed.phase === "preparing"}
    <p class="note pad">{t.preparing}</p>
  {:else if ed.phase === "failed"}
    <div class="note pad">
      <p class="error" role="alert">{ed.error ?? t.prepareFailed}</p>
      <Button onclick={loadEditorList}>{t.retry}</Button>
    </div>
  {:else}
    <div class="bar">
      <div class="chips">
        {#each chips as c (c.id)}
          <Chip on={ed.group === c.id} onclick={() => (ed.group = c.id)}>
            {#if c.id === "draft"}<svg class="draftmark" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" /></svg>{:else if c.id !== "all"}<span class="chipicon"><Rating rating={c.id} bare /></span>{/if}{chipLabel(c.id)} {c.count}
          </Chip>
        {/each}
      </div>
      <Select value={ed.store} label="Store" onchange={(v) => (ed.store = v)} choices={[{ id: "", text: t.anyStore }, ...Object.entries(t.stores).map(([id, text]) => ({ id, text }))]} />
      <Select value={ed.sort} label="Sort by" onchange={(v) => (ed.sort = v as typeof ed.sort)} choices={Object.entries(t.sorts).map(([id, text]) => ({ id, text }))} />
      <div class="toggle">
        <button class:on={ed.layout === "grid"} onclick={() => (ed.layout = "grid")} aria-label={library.grid} aria-pressed={ed.layout === "grid"}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z" /></svg>
        </button>
        <button class:on={ed.layout === "list"} onclick={() => (ed.layout = "list")} aria-label={library.list} aria-pressed={ed.layout === "list"}>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6h16M4 12h16M4 18h16" /></svg>
        </button>
      </div>
    </div>

    <div class="page">
      {#if ed.error}<p class="error" role="alert">{ed.error}</p>{/if}
      {#if ed.rebuilt}<p class="note">{t.rebuilt}</p>{/if}
      {#if ed.stale.length > 0}<p class="note">{t.stale(ed.stale)}</p>{/if}
      {#if shown.length === 0}
        <p class="note">{t.none}</p>
      {:else if ed.layout === "list"}
        <div class="list">
          <div class="cols">
            <span></span><span>{library.columns.game}</span><span class="wide"></span><span class="wide">{library.columns.store}</span><span>{library.columns.rating}</span><span>{t.columnTags}</span><span></span>
          </div>
          {#each shown as r (r.folder + "/" + r.id)}
            <GameCard game={card(r)} layout="list" onopen={open}>
              {#snippet tags()}{@render tagsFor(r)}{/snippet}
            </GameCard>
          {/each}
        </div>
      {:else}
        <div class="grid">
          {#each shown as r (r.folder + "/" + r.id)}
            <GameCard game={card(r)} layout="grid" draft={r.folder === "drafts"} onopen={open}>
              {#snippet tags()}{@render tagsFor(r)}{/snippet}
            </GameCard>
          {/each}
        </div>
      {/if}
    </div>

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
</section>

<style>
  .search { width: 300px; }
  .add { display: grid; place-items: center; width: 34px; height: 34px; padding: 0; border: 1px solid var(--line); border-radius: var(--r-btn); background: var(--panel); color: var(--text); cursor: pointer; }
  .add:hover { background: var(--panel2); }
  .pad { padding: 24px 28px; }
  .note { color: var(--mute); }
  .error { color: var(--red); }
  /* Pinned under the page header, so the filters stay in reach while the profiles scroll. */
  .bar { position: sticky; top: 62px; z-index: 10; display: flex; gap: 10px; align-items: center; padding: 16px 28px; background: var(--bg); }
  .chips { display: flex; flex: 1; gap: 8px; min-width: 0; flex-wrap: wrap; }
  .page { padding: 4px 28px 28px; }
  .toggle { display: flex; }
  .toggle button { display: grid; place-items: center; width: 40px; height: 34px; border: 1px solid var(--line); border-left-width: 0; background: var(--panel); color: var(--mute); cursor: pointer; }
  .toggle button:first-child { border-left-width: 1px; border-radius: var(--r-btn) 0 0 var(--r-btn); }
  .toggle button:last-child { border-radius: 0 var(--r-btn) var(--r-btn) 0; }
  .toggle .on { background: var(--panel2); color: var(--text); }
  .toggle svg { width: 16px; height: 16px; fill: none; stroke: currentColor; stroke-width: 1.7; }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 18px; }
  .list { --cols: 32px minmax(160px, 2.2fr) 60px 90px 120px 150px 90px; overflow: hidden; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .cols { display: grid; grid-template-columns: var(--cols); gap: 12px; padding: 12px 14px; color: var(--mute); font-size: 12.5px; font-weight: 500; }
  @media (max-width: 1100px) { .list { --cols: 32px minmax(160px, 1fr) 120px 150px 90px; } .wide { display: none; } }
  /* Pinned to the bottom of the scrolling page, with the page's own padding clearing it. */
  footer { position: sticky; bottom: 0; z-index: 10; display: flex; gap: 12px; align-items: center; justify-content: space-between; padding: 12px 28px; border-top: 1px solid var(--line); background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  .info strong { color: var(--text); font-weight: 500; }
  .sep { margin: 0 8px; }
  .changed { color: var(--brass); }
  .acts { display: flex; gap: 10px; }
  :global(.tag) { padding: 1px 8px; border: 1px solid var(--line); border-radius: 99px; color: var(--mute); font-size: 11.5px; white-space: nowrap; }
  :global(.tag.changed) { border-color: var(--blue-line); color: var(--blue); }
  :global(.tag.notbuilt) { border-color: var(--warn-line); color: var(--warn); }
  .chipicon { margin-right: 5px; vertical-align: middle; }
  .draftmark { width: 13px; height: 13px; margin: -2px 5px -2px 0; fill: none; stroke: currentColor; stroke-width: 2; stroke-dasharray: 3 3; vertical-align: middle; }
  :global(.tag.draft) { border-color: var(--brass); color: var(--brass); }
</style>
