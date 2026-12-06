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
  import { editorText as t } from "../lib/strings";

  let { folder, id, onback, onmoved }: { folder: string; id: string; onback: () => void; onmoved: (to: string) => void } = $props();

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
  <div class="head">
    <button class="back" onclick={onback}>← {t.back}</button>
    <h1>{id}</h1>
    {#if loaded}
      <div class="views" role="tablist">
        <button role="tab" aria-selected={view === "form"} class:on={view === "form"} onclick={() => show("form")}>{t.form.viewForm}</button>
        <button role="tab" aria-selected={view === "json"} class:on={view === "json"} onclick={() => show("json")}>{t.form.viewJson}</button>
      </div>
    {/if}
  </div>
  {#if !loaded && !error}<p class="mute">{t.loading}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if loaded}
    {#if view === "form" && schema}
      <Form {game} saved={savedGame} {schema} problems={liveProblems} {checking} onchange={edited} />
    {:else}
      <textarea spellcheck="false" bind:value={text} oninput={() => (saved = false)} aria-label={id}></textarea>
    {/if}
    <div class="actions">
      {#if saved}<span class="mute">{t.saved}</span>{/if}
      {#if dirty}<button onclick={() => (asking = true)}>{t.form.revertAll}</button>{/if}
      {#if tools}<button disabled={dirty} title={dirty ? t.moveUnsaved : ""} onclick={move}>{folder === "games" ? t.moveToDrafts : t.moveToDatabase}</button>{/if}
      <button class="primary" onclick={ask}>{t.review}</button>
    </div>
    {#if problems}
      <h2>{t.problems}</h2>
      {#if problems.length === 0}
        <p class="mute">{t.noProblems}</p>
      {:else}
        <ul class="problems">{#each problems as p}<li>{p}</li>{/each}</ul>
      {/if}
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
        <button onclick={() => (preview = null)}>{t.cancel}</button>
        <button class="primary" onclick={write}>{t.write}</button>
      </div>
    </div>
  </div>
{/if}

<style>
  /* The row of back, name and view switch stays at the top; the form's section tabs pin just under it. */
  section { --head-h: 56px; padding: 0 28px 22px; max-width: 1280px; }
  .head { position: sticky; top: 0; z-index: 20; display: flex; align-items: center; gap: 14px; height: var(--head-h); background: var(--bg); }
  .head h1 { flex: 1; margin: 0; font-size: 20px; }
  .views { display: inline-flex; border: 1px solid var(--line); border-radius: 8px; overflow: hidden; }
  .views button { border: 0; border-radius: 0; background: var(--panel); color: var(--mute); }
  .views button.on { background: var(--panel2); color: var(--text); }
  h1 { font-family: var(--mono); }
  h2 { margin: 18px 0 8px; font-size: 14px; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .back { border: 0; background: none; color: var(--mute); cursor: pointer; padding: 0; }
  textarea { width: 100%; min-height: 55vh; padding: 12px; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); color: var(--text); font: 12.5px/1.5 var(--mono); resize: vertical; tab-size: 2; }
  .actions { display: flex; justify-content: flex-end; align-items: center; gap: 10px; margin-top: 12px; }
  button { padding: 7px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); cursor: pointer; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .problems { padding-left: 18px; color: var(--red); }
  .backdrop { position: fixed; inset: 0; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { width: min(760px, 92vw); max-height: 85vh; display: flex; flex-direction: column; padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  .dialog h2 { margin: 0 0 10px; }
  .diff { overflow: auto; margin: 10px 0; padding: 10px; border-radius: 8px; background: var(--bg); font: 12px/1.5 var(--mono); }
  .diff span { display: block; white-space: pre; }
  .add { background: rgb(63 184 166 / 0.14); color: var(--teal); }
  .del { background: rgb(224 112 90 / 0.14); color: var(--red); }
  .head { color: var(--mute); }
</style>
