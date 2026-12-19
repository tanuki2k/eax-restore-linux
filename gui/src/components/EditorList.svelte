<script lang="ts">
  import Cover from "./Cover.svelte";
  import Rating from "./Rating.svelte";
  import Badge from "./ui/Badge.svelte";
  import type { Rating as Value } from "../lib/api";
  import { buildTag, editorTags, tagTone, type EditorRow } from "../lib/editor";
  import { apiLabel, formatDay } from "../lib/format";
  import { editorText as t } from "../lib/strings";
  import RowList from "./ui/RowList.svelte";

  /** The Editor's list view: a row per profile. The column headers are drawn by the page, pinned with its filters, and share its `--cols`. */
  let { rows, onopen }: { rows: EditorRow[]; onopen: (r: EditorRow) => void } = $props();

  const known = ["verified", "playable", "unsupported", "unknown"];
  const rating = (r: EditorRow) => (known.includes(r.compatibility) ? r.compatibility : "unknown") as Value;
  const date = (at: number | null) => (at === null ? t.noValue : formatDay(at));
  // Unverified has its own column here, so it isn't repeated as a tag.
  const tags = (r: EditorRow) => editorTags(r).filter((x) => x.kind !== "unverified");
</script>

<RowList as="div">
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
            <Badge tone={tagTone(tag.kind)} title={tag.kind === "changed" || tag.kind === "notbuilt" ? t.tagTitle(buildTag(r)?.fields ?? []) : undefined}>{tag.text}</Badge>
          {/each}
        </span>
      </div>
    {/each}
</RowList>

<style>
  .row { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; padding: 10px 14px; border-top: 1px solid var(--line); }
  .row:first-child { border-top: 0; }
  .row:hover { background: color-mix(in srgb, var(--text) 4%, transparent); }
  .name { display: flex; gap: 12px; align-items: center; min-width: 0; padding: 0; border: 0; background: none; font-weight: 500; text-align: left; cursor: pointer; }
  .thumb { flex: none; width: 22px; height: 22px; overflow: hidden; border-radius: 4px; }
  .text { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .meta { color: var(--mute); font-size: var(--fs-small); white-space: nowrap; }
  .tags { display: flex; flex-wrap: wrap; gap: 6px; }
</style>
