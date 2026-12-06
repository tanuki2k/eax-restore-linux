<script lang="ts">
  import { onMount } from "svelte";
  import { editorGame, editorMove, editorPreview, editorSave, getEditor, type EditorPreview } from "../lib/api";
  import { diffLines, isGameObject, unsavedEdits } from "../lib/editor";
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

  const review = $derived(preview as EditorPreview | null);

  async function ask() {
    saved = false;
    error = null;
    let game: unknown;
    try {
      game = JSON.parse(text);
    } catch (e) {
      error = t.invalidJson(e instanceof Error ? e.message : String(e));
      return;
    }
    if (!isGameObject(game)) {
      error = t.notAnObject;
      return;
    }
    try {
      preview = await editorPreview(folder, id, game);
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
      const r = await editorSave(folder, id, JSON.parse(text));
      problems = r.errors;
      text = r.json;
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
      text = JSON.stringify(await editorGame(folder, id), null, 2);
      savedText = text;
      tools = (await getEditor()).tools;
      loaded = true;
    } catch (e) {
      error = String(e);
    }
  });
</script>

<section>
  <button class="back" onclick={onback}>← {t.back}</button>
  <h1>{id}</h1>
  {#if !loaded && !error}<p class="mute">{t.loading}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if loaded}
    <textarea spellcheck="false" bind:value={text} oninput={() => (saved = false)} aria-label={id}></textarea>
    <div class="actions">
      {#if saved}<span class="mute">{t.saved}</span>{/if}
      {#if tools}<button disabled={unsavedEdits(text, savedText)} title={unsavedEdits(text, savedText) ? t.moveUnsaved : ""} onclick={move}>{folder === "games" ? t.moveToDrafts : t.moveToDatabase}</button>{/if}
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
  section { padding: 22px 28px; max-width: 980px; }
  h1 { margin: 10px 0 14px; font-size: 22px; font-family: var(--mono); }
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
