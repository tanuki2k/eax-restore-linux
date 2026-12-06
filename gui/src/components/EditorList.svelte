<script lang="ts">
  import { onMount } from "svelte";
  import { buildTag, filterRows, groupByRating, type EditorFolder } from "../lib/editor";
  import { ed, loadEditorList } from "../lib/editorList.svelte";
  import { editorText as t, strings } from "../lib/strings";
  import Rating from "./Rating.svelte";

  let { selected, onopen }: { selected: { folder: string; id: string } | null; onopen: (folder: EditorFolder, id: string) => void } = $props();

  const shut = $derived(new Set(ed.shut));
  const groups = $derived(groupByRating(filterRows(ed.rows, ed.query, "all")));
  const label = (g: string) => (g === "draft" ? t.groupDraft : g in strings.rating ? strings.rating[g as keyof typeof strings.rating] : g);

  function toggle(g: string) {
    const next = new Set(shut);
    if (next.has(g)) next.delete(g);
    else next.add(g);
    ed.shut = [...next];
  }

  onMount(() => {
    if (ed.phase !== "ready") void loadEditorList();
  });
</script>

<div class="list">
  <input type="search" placeholder={t.searchN(ed.rows.length)} bind:value={ed.query} aria-label={t.search} />
  {#if ed.phase === "preparing"}
    <p class="mute">{t.preparing}</p>
  {:else if ed.phase === "failed"}
    <p class="error" role="alert">{ed.error ?? t.prepareFailed}</p>
    <button class="retry" onclick={loadEditorList}>{t.retry}</button>
  {:else}
    <div class="groups">
      {#each groups as g (g.group)}
        <button class="head" aria-expanded={!shut.has(g.group) || ed.query !== ""} onclick={() => toggle(g.group)}>
          <span class="chev">{shut.has(g.group) && ed.query === "" ? "›" : "⌄"}</span>
          <span class="gname">{label(g.group)}</span>
          <span class="n">{g.rows.length}</span>
        </button>
        {#if !shut.has(g.group) || ed.query !== ""}
          {#each g.rows as r (r.folder + "/" + r.id)}
            <button class="item" class:on={selected?.folder === r.folder && selected?.id === r.id} onclick={() => onopen(r.folder, r.id)} title={r.name}>
              <span class="ico"><Rating rating={r.compatibility as never} bare /></span>
              <span class="name">{r.name}</span>
              {#if buildTag(r)}{@const tag = buildTag(r)}<span class="tag" title={t.tagTitle(tag?.fields ?? [])}>{tag ? t.tag[tag.kind] : ""}</span>{/if}
              {#if r.unverified > 0}<span class="badge" title={t.settings(r.settings, r.unverified)}>{r.unverified}</span>{/if}
            </button>
          {/each}
        {/if}
      {/each}
      {#if groups.length === 0}<p class="mute">{t.none}</p>{/if}
    </div>
  {/if}
</div>

<style>
  .list { display: flex; flex: 1; flex-direction: column; gap: 10px; min-height: 0; }
  input { width: 100%; background-color: var(--panel); }
  .groups { display: grid; flex: 1; align-content: start; gap: 2px; min-height: 0; overflow: auto; }
  button { border: 0; background: none; color: inherit; cursor: pointer; text-align: left; }
  .head { display: flex; gap: 8px; align-items: center; margin-top: 8px; padding: 6px 10px; color: var(--mute); font-weight: 500; }
  .chev { width: 12px; }
  .gname { flex: 1; }
  .n { font-size: var(--fs-small); }
  .item { display: flex; gap: 10px; align-items: center; padding: 7px 10px 7px 12px; border-radius: var(--r-btn); color: var(--mute); font-size: 13.5px; }
  .item:hover { color: var(--text); }
  .item.on { background: var(--panel2); color: var(--text); }
  .ico { display: inline-flex; flex: none; }
  .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .tag { padding: 0 7px; border: 1px solid var(--brass); border-radius: 99px; color: var(--brass); font-size: 11.5px; }
  .badge { min-width: 18px; padding: 0 6px; border-radius: 99px; background: #24130f; color: var(--red); font-size: 12px; text-align: center; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
  .retry { padding: 6px 12px; border: 1px solid var(--line); border-radius: var(--r-btn); }
</style>
