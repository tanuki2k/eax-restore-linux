<script lang="ts">
  import { onMount } from "svelte";
  import {
    editorGame,
    editorMove,
    editorPreview,
    editorSave,
    editorSchema,
    editorValidate,
    getEditor,
    type EditorPreview,
    type Schema,
  } from "../lib/api";
  import { diffLines, isGameObject, unsavedEdits } from "../lib/editor";
  import { prune } from "../lib/form/paths";
  import { guard } from "../lib/guard.svelte";
  import Confirm from "../components/Confirm.svelte";
  import Form from "../components/form/Form.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import Button from "../components/ui/Button.svelte";
  import Segmented from "../components/ui/Segmented.svelte";
  import EditorBanner from "../components/EditorBanner.svelte";
  import { refreshRows } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";

  let { folder, id, onmoved, onback, onsubmit }: { folder: string; id: string; onmoved: (to: string) => void; onback: () => void; onsubmit: () => void } = $props();

  let text = $state("");
  // What the file held when it was opened or last written, to tell if Move would lose edits.
  let savedText = $state("");
  let loaded = $state(false);
  let error: string | null = $state(null);
  let preview: EditorPreview | null = $state(null);
  let problems: string[] | null = $state(null);
  let saved = $state(false);
  let tools = $state(false);

  // The form edits this object in place; the JSON view edits `text`. Switching converts one into the other.
  let view: "form" | "json" = $state("form");
  let game: Record<string, unknown> = $state({});
  // The game as last saved, for marking and undoing what differs.
  let savedGame: Record<string, unknown> = $state({});
  let asking = $state(false);
  let schema: Schema | null = $state(null);
  let liveProblems: string[] = $state([]);
  let checking = $state(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** What would be written now, as text, from whichever view is showing. */
  const currentText = () => (view === "form" ? JSON.stringify(prune(game), null, 2) : text);
  const dirty = $derived(unsavedEdits(currentText(), savedText));
  $effect(() => {
    guard.dirty = dirty;
    return () => (guard.dirty = false);
  });
  $effect(() => {
    guard.problems = liveProblems.length;
    return () => (guard.problems = 0);
  });

  function revertAll() {
    asking = false;
    game = JSON.parse(savedText);
    text = savedText;
    error = null;
    edited();
  }

  let askedFor = 0;
  function edited() {
    saved = false;
    clearTimeout(timer);
    checking = true;
    timer = setTimeout(async () => {
      const mine = ++askedFor;
      try {
        const found = await editorValidate(prune(game));
        // A slower, older answer mustn't replace a newer one.
        if (mine === askedFor) liveProblems = found;
      } catch {
        // Keep what was shown; an empty list would claim the profile is fine when it wasn't checked.
      }
      if (mine === askedFor) checking = false;
    }, 350);
  }

  function show(next: "form" | "json") {
    if (next === view) return;
    if (next === "form") {
      try {
        const parsed = JSON.parse(text);
        if (!isGameObject(parsed)) throw new Error(t.notAnObject);
        game = parsed;
      } catch (e) {
        error = t.form.jsonBlocked(e instanceof Error ? e.message : String(e));
        return;
      }
      edited();
    } else {
      text = JSON.stringify(prune(game), null, 2);
    }
    error = null;
    view = next;
  }

  const review = $derived(preview as EditorPreview | null);

  async function ask() {
    saved = false;
    error = null;
    let candidate: unknown;
    try {
      candidate = view === "form" ? prune(game) : JSON.parse(text);
    } catch (e) {
      error = t.invalidJson(e instanceof Error ? e.message : String(e));
      return;
    }
    if (!isGameObject(candidate)) {
      error = t.notAnObject;
      return;
    }
    try {
      preview = await editorPreview(folder, id, candidate);
    } catch (e) {
      error = String(e);
    }
  }

  async function move() {
    const to = folder === "games" ? "drafts" : "games";
    try {
      await editorMove(id, folder, to);
      await refreshRows();
      onmoved(to);
    } catch (e) {
      error = String(e);
    }
  }

  async function write() {
    try {
      const r = await editorSave(folder, id, view === "form" ? prune(game) : JSON.parse(text));
      problems = r.errors;
      text = r.json;
      // The form keeps its own object, so cards stay open and blank rows stay put; it compares equal to what was written.
      savedGame = JSON.parse(r.json);
      savedText = r.json;
      saved = true;
      preview = null;
      error = null;
      void refreshRows();
    } catch (e) {
      error = String(e);
      preview = null;
    }
  }

  onMount(async () => {
    try {
      const loadedGame = await editorGame(folder, id);
      text = JSON.stringify(loadedGame, null, 2);
      game = loadedGame as Record<string, unknown>;
      savedGame = JSON.parse(text);
      savedText = text;
      try {
        schema = await editorSchema();
        edited();
      } catch {
        // Without the schema there's no form, but the JSON view still works.
        view = "json";
      }
      tools = (await getEditor()).tools;
      loaded = true;
    } catch (e) {
      error = String(e);
    }
  });
</script>

<section>
  <EditorBanner />
  <PageHeader title={t.pageTitle}>
    {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
    {#snippet actions()}
      {#if dirty || liveProblems.length > 0}
        <span class="counts">
          {#if dirty}<span class="blue">{t.unsavedWord}</span>{/if}
          {#if dirty && liveProblems.length > 0} · {/if}
          {#if liveProblems.length > 0}<span class="blue">{liveProblems.length} {t.problemsWord(liveProblems.length)}</span>{/if}
        </span>
      {/if}
      {#if folder === "games"}<Button disabled={!loaded || dirty} title={dirty ? t.submitSaveFirst : ""} onclick={onsubmit}>{t.submitProfile}</Button>{/if}
      <Button kind="primary" disabled={!loaded} onclick={ask}>{t.save}</Button>
    {/snippet}
  </PageHeader>

  <div class="sub">
    <h2>{id}{#if folder === "drafts"} <em>{t.draft}</em>{/if}</h2>
    {#if saved}<span class="mute">{t.saved}</span>{/if}
    {#if loaded}
      <div class="tools">
        {#if dirty}<Button onclick={() => (asking = true)}>{t.form.revertAll}</Button>{/if}
        {#if tools}<Button disabled={dirty} title={dirty ? t.moveUnsaved : ""} onclick={move}>{folder === "games" ? t.moveToDrafts : t.moveToDatabase}</Button>{/if}
        <Segmented
          label={t.form.viewLabel}
          options={[{ id: "form", label: t.form.viewForm }, { id: "json", label: t.form.viewJson }]}
          value={view}
          onchange={(id) => show(id as "form" | "json")}
        />
      </div>
    {/if}
  </div>

  {#if !loaded && !error}<p class="mute pad">{t.loading}</p>{/if}
  {#if error}<p class="error pad" role="alert">{error}</p>{/if}

  {#if loaded}
    {#if view === "form" && schema}
      <Form {game} saved={savedGame} {schema} problems={liveProblems} {checking} file={`${id}.json`} onchange={edited} />
    {:else}
      <textarea spellcheck="false" bind:value={text} oninput={() => (saved = false)} aria-label={id}></textarea>
    {/if}
    {#if problems}
      <div class="written">
        <h3>{t.problems}</h3>
        {#if problems.length === 0}
          <p class="mute">{t.noProblems}</p>
        {:else}
          <ul class="problems">{#each problems as p}<li>{p}</li>{/each}</ul>
        {/if}
      </div>
    {/if}
  {/if}
</section>

{#if asking}
  <Confirm message={t.form.revertAsk} ok={t.form.revertYes} cancel={t.cancel} danger onok={revertAll} oncancel={() => (asking = false)} />
{/if}

{#if review}
  <div class="backdrop" role="presentation">
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="w-title">
      <h2 id="w-title">{t.writeTitle}</h2>
      {#if review.same}
        <p class="mute">{t.noChanges}</p>
      {:else}
        {#if review.new_file}<p class="mute">{t.newFile}</p>{/if}
        <pre class="diff">{#each diffLines(review.diff) as l}<span class={l.kind}>{l.kind === "add" ? "+" : l.kind === "del" ? "-" : l.kind === "ctx" ? " " : ""}{l.text}
</span>{/each}</pre>
      {/if}
      <div class="actions">
        <Button onclick={() => (preview = null)}>{t.cancel}</Button>
        <Button kind="primary" onclick={write}>{t.write}</Button>
      </div>
    </div>
  </div>
{/if}

<style>
  .counts { color: var(--mute); font-size: var(--fs-small); }
  .blue { color: var(--blue); }
  .sub { display: flex; gap: 14px; align-items: center; padding: 14px 28px 0; }
  .sub h2 { flex: 1; min-width: 0; overflow: hidden; font: 600 15px var(--mono); text-overflow: ellipsis; white-space: nowrap; }
  .sub em { font: 12px var(--font); font-style: normal; color: var(--brass); }
  .tools { display: flex; gap: 10px; align-items: center; }
  .pad { padding: 14px 28px; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
  textarea { display: block; width: calc(100% - 56px); min-height: 55vh; margin: 14px 28px; padding: 12px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); color: var(--text); font: 12.5px/1.5 var(--mono); resize: vertical; tab-size: 2; }
  .written { margin: 0 28px 24px; }
  .written h3 { margin-bottom: 6px; font-size: var(--fs-head); }
  .problems { padding-left: 18px; color: var(--red); }
  .actions { display: flex; justify-content: flex-end; align-items: center; gap: 10px; margin-top: 12px; }
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { width: min(760px, 92vw); max-height: 85vh; display: flex; flex-direction: column; padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  .dialog h2 { margin: 0 0 10px; font-size: 16px; }
  .diff { overflow: auto; margin: 10px 0; padding: 10px; border-radius: 8px; background: var(--bg); font: 12px/1.5 var(--mono); }
  .diff span { display: block; white-space: pre; }
  .add { background: color-mix(in srgb, var(--teal) 14%, transparent); color: var(--teal); }
  .del { background: color-mix(in srgb, var(--red) 14%, transparent); color: var(--red); }
</style>
