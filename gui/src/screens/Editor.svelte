<script lang="ts">
  import { onMount } from "svelte";
  import { editorGames, editorNew, editorStale, getEditor, prepareEditor, rebuildDatabase } from "../lib/api";
  import { buildTag, filterRows, slugify, type EditorFolder, type EditorRow } from "../lib/editor";
  import { editorText as t, strings } from "../lib/strings";

  let { onopen }: { onopen: (folder: EditorFolder, id: string) => void } = $props();

  let rows: EditorRow[] = $state([]);
  let phase: "preparing" | "failed" | "ready" = $state("preparing");
  let error: string | null = $state(null);
  let text = $state("");
  let folder: EditorFolder | "all" = $state("all");

  let adding = $state(false);
  let newName = $state("");
  let newId = $state("");
  let idTouched = $state(false);
  let addError: string | null = $state(null);

  let tools = $state(false);
  let stale: string[] = $state([]);
  let rebuilding = $state(false);
  let rebuilt = $state(false);

  const shown = $derived(filterRows(rows, text, folder));
  const rating = (c: string) => (c in strings.rating ? strings.rating[c as keyof typeof strings.rating] : c);

  async function load() {
    phase = "preparing";
    error = null;
    try {
      await prepareEditor();
      rows = await editorGames();
      tools = (await getEditor()).tools;
      stale = tools ? await editorStale() : [];
      phase = "ready";
    } catch (e) {
      error = String(e);
      phase = "failed";
    }
  }

  async function rebuild() {
    rebuilding = true;
    rebuilt = false;
    try {
      await rebuildDatabase();
      rows = await editorGames();
      stale = await editorStale();
      rebuilt = true;
      error = null;
    } catch (e) {
      error = String(e);
    } finally {
      rebuilding = false;
    }
  }

  function nameChanged() {
    if (!idTouched) newId = slugify(newName);
  }

  async function create() {
    addError = null;
    try {
      await editorNew(newId, newName.trim());
      onopen("games", newId);
    } catch (e) {
      addError = String(e);
    }
  }

  onMount(load);
</script>

<section>
  <h1>{t.title}</h1>
  <p class="mute">{t.intro}</p>

  {#if phase === "preparing"}
    <p class="mute">{t.preparing}</p>
  {:else if phase === "failed"}
    <p class="error" role="alert">{error ?? t.prepareFailed}</p>
    <button onclick={load}>{t.retry}</button>
  {:else}
    <div class="bar">
      <input type="search" placeholder={t.search} bind:value={text} />
      <select bind:value={folder} aria-label={t.folders.all}>
        <option value="all">{t.folders.all}</option>
        <option value="games">{t.folders.games}</option>
        <option value="drafts">{t.folders.drafts}</option>
      </select>
      <span class="mute count">{t.count(shown.length)}</span>
      {#if tools}<button disabled={rebuilding} onclick={rebuild}>{rebuilding ? t.rebuilding : t.rebuild}</button>{/if}
      <button class="primary" onclick={() => (adding = !adding)}>{t.add}</button>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if rebuilt}<p class="mute">{t.rebuilt}</p>{/if}
    {#if stale.length > 0}<p class="mute">{t.stale(stale)}</p>{/if}

    {#if adding}
      <form class="add" onsubmit={(e) => { e.preventDefault(); void create(); }}>
        <label>{t.addName}<input type="text" bind:value={newName} oninput={nameChanged} /></label>
        <label>
          {t.addId}
          <input type="text" bind:value={newId} oninput={() => (idTouched = true)} />
        </label>
        <p class="mute hint">{t.addHint}</p>
        {#if addError}<p class="error" role="alert">{addError}</p>{/if}
        <div class="actions">
          <button type="button" onclick={() => (adding = false)}>{t.cancel}</button>
          <button class="primary" type="submit" disabled={!newName.trim() || !newId}>{t.create}</button>
        </div>
      </form>
    {/if}

    {#if shown.length === 0}
      <p class="mute">{t.none}</p>
    {:else}
      <ul>
        {#each shown as r (r.folder + "/" + r.id)}
          <li>
            <button class="row" onclick={() => onopen(r.folder, r.id)}>
              <span class="name">
                {r.name}
                {#if r.folder === "drafts"}<em>{t.draft}</em>{/if}
                {#if buildTag(r)}{@const tag = buildTag(r)}<em class="tag" title={t.tagTitle(tag?.fields ?? [])}>{tag ? t.tag[tag.kind] : ""}</em>{/if}
              </span>
              <span class="mute id">{r.id}</span>
              <span class="mute">{rating(r.compatibility)}</span>
              <span class="mute">{t.settings(r.settings, r.unverified)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</section>

<style>
  section { padding: 22px 28px; max-width: 980px; }
  h1 { font-size: 22px; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  /* Stays at the top of the window while the profiles scroll under it. */
  .bar { position: sticky; top: 0; z-index: 10; display: flex; gap: 10px; align-items: center; margin: 0 0 12px; padding: 12px 0; background: var(--bg); }
  .bar input[type="search"] { flex: 1; }
  .count { white-space: nowrap; }
  ul { list-style: none; padding: 0; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  li + li { border-top: 1px solid var(--line); }
  .row { display: grid; grid-template-columns: 2fr 1.4fr 1fr 1.4fr; gap: 12px; width: 100%; padding: 10px 14px; border: 0; background: none; text-align: left; cursor: pointer; }
  .row:hover { background: var(--panel2); }
  .name em { font-style: normal; font-size: 12px; color: var(--brass); }
  .name em.tag { margin-left: 4px; padding: 1px 6px; border: 1px solid var(--brass); border-radius: 999px; }
  .id { font-family: var(--mono); font-size: 12.5px; }
  button { padding: 7px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); cursor: pointer; }
  button.row { border: 0; border-radius: 0; background: none; }
  button.row:hover { background: var(--panel2); }
  button:disabled { opacity: 0.6; cursor: default; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .add { display: grid; gap: 10px; margin-bottom: 16px; padding: 14px; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  .add label { display: grid; gap: 4px; font-size: 13px; color: var(--mute); }
  .hint { font-size: 12.5px; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; }
</style>
