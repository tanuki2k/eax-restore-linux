<script lang="ts">
  import Cover from "./Cover.svelte";
  import Rating from "./Rating.svelte";
  import type { Rating as Value } from "../lib/api";
  import { buildTag, clickEditorSort, editorTags, type EditorRow, type EditorSort } from "../lib/editor";
  import { apiLabel, formatDay } from "../lib/format";
  import { editorText as t, library } from "../lib/strings";

  /** The Editor's list view: a row per profile, with columns that sort. */
  let {
    rows,
    sort,
    descending,
    onsort,
    onopen,
  }: {
    rows: EditorRow[];
    sort: EditorSort;
    descending: boolean;
    onsort: (next: { key: EditorSort; descending: boolean }) => void;
    onopen: (r: EditorRow) => void;
  } = $props();

  // The class names which widths a column drops out at.
  const columns: [EditorSort, string][] = [
    ["name", ""], ["year", "c-year"], ["api", "c-api"], ["settings", "c-settings"], ["unverified", "c-unverified"], ["rating", ""], ["edited", ""], ["created", "c-created"],
  ];
  const known = ["verified", "playable", "unsupported", "unknown"];
  const rating = (r: EditorRow) => (known.includes(r.compatibility) ? r.compatibility : "unknown") as Value;
  const date = (at: number | null) => (at === null ? t.noValue : formatDay(at));
  // Unverified has its own column here, so it isn't repeated as a tag.
  const tags = (r: EditorRow) => editorTags(r).filter((x) => x.kind !== "unverified");
</script>

<div class="list">
  <div class="head">
    <div class="cols">
      {#each columns as [key, cls] (key)}
        {@const label = key === "name" ? library.columns.game : t.sorts[key]}
        <button class="colbtn {cls}" class:on={sort === key} aria-label={t.sortBy(label)} onclick={() => onsort(clickEditorSort({ key: sort, descending }, key))}>
          {label}{#if sort === key}<span class="dir" aria-hidden="true">{descending ? "▼" : "▲"}</span>{/if}
        </button>
      {/each}
      <span>{t.columnTags}</span>
    </div>
  </div>
  <div class="rows">
    {#each rows as r (r.folder + "/" + r.id)}
      <div class="row">
        <button class="name" onclick={() => onopen(r)} title={r.name}>
          <span class="thumb"><Cover art={r.art ?? null} name="" height="22px" /></span>
          <span class="text">{r.name}</span>
        </button>
        <span class="meta c-year">{r.year || t.noValue}</span>
        <span class="meta c-api">{r.api ? apiLabel(r.api) : t.noValue}</span>
        <span class="meta c-settings">{r.settings || t.noValue}</span>
        <span class="meta c-unverified">{r.unverified || t.noValue}</span>
        <Rating rating={rating(r)} />
        <span class="meta">{date(r.edited)}</span>
        <span class="meta c-created">{date(r.created)}</span>
        <span class="tags">
          {#each tags(r) as tag}
            <span class="tag {tag.kind}" title={tag.kind === "changed" || tag.kind === "notbuilt" ? t.tagTitle(buildTag(r)?.fields ?? []) : undefined}>{tag.text}</span>
          {/each}
        </span>
      </div>
    {/each}
  </div>
</div>

<style>
  .list { --cols: minmax(150px, 1fr) 56px 108px 76px 96px 104px 96px 96px 140px; container: list / inline-size; }
  .cols, .row { display: grid; grid-template-columns: var(--cols); gap: 10px; align-items: center; padding-inline: 14px; }
  /* The header row stays just under the pinned title and filter bars. It is rounded, so the page colour
     behind it hides the rows passing its corners, and the list's border is drawn in two parts to match. */
  /* The margin and padding take in the page's 4px top gap, so the row pins where it rests and doesn't shift. */
  .head { position: sticky; top: calc(var(--head-h, 62px) + var(--bar-h)); z-index: 3; margin-top: -4px; padding-top: 4px; background: var(--bg); }
  .cols, .rows { border: 1px solid var(--line); background: var(--panel); }
  .cols { border-radius: var(--r-card) var(--r-card) 0 0; }
  .rows { overflow: clip; border-top: 0; border-radius: 0 0 var(--r-card) var(--r-card); }
  .cols { padding-block: 12px; color: var(--mute); font-size: 12.5px; font-weight: 500; }
  .row { padding-block: 10px; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .row:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .colbtn { display: inline-flex; gap: 5px; align-items: center; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; white-space: nowrap; cursor: pointer; }
  .colbtn:hover, .colbtn.on { color: var(--text); }
  .dir { font-size: 9px; }
  .name { display: flex; gap: 12px; align-items: center; min-width: 0; padding: 0; border: 0; background: none; font-weight: 500; text-align: left; cursor: pointer; }
  .thumb { flex: none; width: 22px; height: 22px; overflow: hidden; border-radius: 4px; }
  .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { color: var(--mute); font-size: var(--fs-small); white-space: nowrap; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; }
  /* The name takes the spare width, as in the Library, so the details sit together at the right. */
  /* A narrower window gives up columns, least needed first, so the name keeps room. The sort menu still reaches them. */
  @container list (max-width: 1000px) {
    .cols, .row { --cols: minmax(150px, 1fr) 56px 76px 96px 104px 96px 90px; }
    .c-api, .c-created { display: none; }
  }
  @container list (max-width: 760px) {
    .cols, .row { --cols: minmax(140px, 1fr) 104px 96px 80px; }
    .c-year, .c-settings, .c-unverified { display: none; }
  }
</style>
