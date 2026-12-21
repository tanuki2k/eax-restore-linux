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
  import { diffLines, isGameObject, problemsOf, unsavedEdits, type EditorProblem } from "../lib/editor";
  import { problemLine, prune } from "../lib/form/paths";
  import { guard } from "../lib/guard.svelte";
  import Confirm from "../components/Confirm.svelte";
  import Form from "../components/form/Form.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Banner from "../components/ui/Banner.svelte";
  import Button from "../components/ui/Button.svelte";
  import Dialog from "../components/ui/Dialog.svelte";
  import Segmented from "../components/ui/Segmented.svelte";
  import JsonView from "../components/form/JsonView.svelte";
  import SidePanel from "../components/form/SidePanel.svelte";
  import CoverPicker from "../components/form/CoverPicker.svelte";
  import DeleteProfile from "../components/form/DeleteProfile.svelte";
  import ErrorDialog from "../components/form/ErrorDialog.svelte";
  import type { Question } from "../lib/form/ctx";
  import { unsavedFields } from "../lib/form/marks";
  import EditorFooter from "../components/EditorFooter.svelte";
  import EditorBanner from "../components/EditorBanner.svelte";
  import { profileCard, profileStores, type StoreKey } from "../lib/editorCard";
  import { ed, refreshRows } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";

  let { folder, id, onmoved, onback, onsubmit }: { folder: string; id: string; onmoved: (to: string) => void; onback: () => void; onsubmit: () => void } = $props();

  let text = $state("");
  // What the file held when it was opened or last written, to tell if Move would lose edits.
  let savedText = $state("");
  let loaded = $state(false);
  let error: string | null = $state(null);
  /** A refusal from a command (open, save, move, check), shown as a pop-up. Typing mistakes in the JSON view stay in `error`. */
  let alert: { title: string; problems: EditorProblem[] } | null = $state(null);
  let preview: EditorPreview | null = $state(null);
  let saved = $state(false);
  let choosingCover = $state(false);
  let deleting = $state(false);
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
    guard.save = loaded ? write : null;
    return () => (guard.save = null);
  });
  $effect(() => {
    guard.problems = liveProblems.length;
    return () => (guard.problems = 0);
  });

  let showProblems = $state(false);
  // The column beside the form shows the preview or the file, or is hidden; the choice is kept like the theme is.
  const SIDE_VIEW = "editor-side-view";
  const SIDE_HIDDEN = "editor-side-hidden";
  let sideView: "preview" | "file" = $state(localStorage.getItem(SIDE_VIEW) === "file" ? "file" : "preview");
  let sideHidden = $state(localStorage.getItem(SIDE_HIDDEN) === "1");
  function setSideView(v: "preview" | "file") {
    sideView = v;
    localStorage.setItem(SIDE_VIEW, v);
  }
  function hideSide(on: boolean) {
    sideHidden = on;
    localStorage.setItem(SIDE_HIDDEN, on ? "1" : "0");
  }
  // Too narrow for two columns, one shows at a time, picked from a bar above them.
  // Measured as if the full 232px sidebar were always there: the page itself jumps 164px wider when the sidebar turns into a rail
  // (App.svelte, at 1100px), which would flip a 1000px page limit from one column to two and back as the window grows.
  let windowW = $state(0);
  const narrow = $derived(windowW > 0 && windowW - 232 <= 1000);
  let pane: "edit" | "preview" | "file" = $state("edit");
  function pick(p: "edit" | "preview" | "file") {
    pane = p;
    if (p !== "edit") setSideView(p);
  }
  /** The file as it will be written, for the side column. */
  const fileText = $derived(JSON.stringify(prune(game), null, 2));
  // A question a part of the form wants answered, drawn out here so the dialog covers the window.
  let question: Question | null = $state(null);
  function answer() {
    const q = question;
    question = null;
    q?.onok();
  }
  const unsavedCount = $derived(view === "form" && loaded ? unsavedFields(game, savedGame).length : 0);
  const move = $derived(tools ? { label: folder === "games" ? t.moveToDrafts : t.moveToDatabase, disabled: dirty, why: dirty ? t.moveUnsaved : "", run: () => void moveProfile() } : undefined);
  // The card follows the form as it is edited; its cover is the one the front page keeps.
  // A profile with two stores previews one at a time; it opens on the first.
  let previewStore: StoreKey | null = $state(null);
  const stores = $derived(profileStores(game));
  const card = $derived(profileCard(game, id, folder === "drafts", previewStore));
  const cover = $derived(ed.rows.find((r) => r.id === id)?.art ?? null);
  const title = $derived((view === "form" && typeof game.name === "string" && game.name) || id);

  function revertAll() {
    asking = false;
    game = JSON.parse(savedText);
    text = savedText;
    error = null;
    edited();
  }

  let askedFor = 0;
  let savedTimer: ReturnType<typeof setTimeout> | undefined;
  function edited() {
    saved = false;
    clearTimeout(timer);
    checking = true;
    timer = setTimeout(async () => {
      const mine = ++askedFor;
      try {
        const found = await editorValidate(folder, prune(game));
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
      alert = { title: t.alert.checkTitle, problems: problemsOf(e) };
    }
  }

  async function moveProfile() {
    const to = folder === "games" ? "drafts" : "games";
    try {
      await editorMove(id, folder, to);
      await refreshRows();
      onmoved(to);
    } catch (e) {
      alert = { title: t.alert.moveTitle, problems: problemsOf(e) };
    }
  }

  async function write(): Promise<boolean> {
    try {
      const r = await editorSave(folder, id, view === "form" ? prune(game) : JSON.parse(text));
      // Saved either way (a draft may be unfinished); what is still wrong comes up as a pop-up.
      if (r.errors.length > 0) alert = { title: t.alert.savedWithProblems(r.errors.length), problems: r.errors.map((e) => ({ id: "", folder: "", text: problemLine(e) })) };
      text = r.json;
      // The form keeps its own object, so cards stay open and blank rows stay put; it compares equal to what was written.
      savedGame = JSON.parse(r.json);
      savedText = r.json;
      saved = true;
      clearTimeout(savedTimer);
      savedTimer = setTimeout(() => (saved = false), 3000);
      preview = null;
      error = null;
      void refreshRows();
      return true;
    } catch (e) {
      alert = { title: t.alert.saveTitle, problems: problemsOf(e) };
      preview = null;
      return false;
    }
  }

  onMount(async () => {
    // The schema and settings don't depend on the profile, so they load beside it.
    const schemaAsked = editorSchema().catch(() => null);
    const toolsAsked = getEditor();
    try {
      const loadedGame = await editorGame(folder, id);
      text = JSON.stringify(loadedGame, null, 2);
      game = loadedGame as Record<string, unknown>;
      savedGame = JSON.parse(text);
      savedText = text;
      schema = await schemaAsked;
      // Without the schema there's no form, but the JSON view still works.
      if (schema) edited();
      else view = "json";
      tools = (await toolsAsked).tools;
      loaded = true;
    } catch (e) {
      alert = { title: t.alert.openTitle, problems: problemsOf(e) };
    }
  });
</script>

<svelte:window bind:innerWidth={windowW} />

<ScrollPage>
  {#snippet header()}
    <EditorBanner />
    <PageHeader wrap>
      {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
      <div class="name">
        <h1>{title}</h1>
        <p>{id}.json{#if folder === "drafts"} <em>{t.draft}</em>{/if}</p>
      </div>
      {#snippet actions()}
        {#if dirty}
          <span class="unsaved">{unsavedCount > 0 ? t.form.unsavedCount(unsavedCount) : t.unsavedWord}</span>
          <Button onclick={() => (asking = true)}>{t.form.discard}</Button>
        {/if}
        {#if view === "form" && liveProblems.length > 0}
          <button type="button" class="count" aria-expanded={showProblems} onclick={() => (showProblems = !showProblems)}>{liveProblems.length} {t.problemsWord(liveProblems.length)}</button>
        {/if}
        {#if loaded}
          {#if view === "form" && schema && sideHidden && !narrow}
            <Button onclick={() => hideSide(false)}>{sideView === "file" ? t.form.side.showFile : t.form.side.showPreview}</Button>
          {/if}
          <Segmented
            label={t.form.viewLabel}
            options={[{ id: "form", label: t.form.viewForm, icon: "form" }, { id: "json", label: t.form.viewJson, icon: "braces" }]}
            value={view}
            onchange={(id) => show(id as "form" | "json")}
          />
        {/if}
        {#if saved}<span class="saved" role="status">{t.saved}</span>{/if}
        <Button kind="danger" disabled={!loaded} onclick={() => (deleting = true)}>{t.form.del.button}</Button>
        {#if folder === "games"}<Button disabled={!loaded || dirty} title={dirty ? t.submitSaveFirst : ""} onclick={onsubmit}>{t.submitProfile}</Button>{/if}
        <Button kind="primary" disabled={!loaded} onclick={ask}>{t.save}</Button>
      {/snippet}
    </PageHeader>
  {/snippet}

  <div class="screen">

  {#if !loaded && !error}<p class="mute pad">{t.loading}</p>{/if}
  {#if deleting}
    <DeleteProfile {folder} {id} name={card.name} onclose={() => (deleting = false)} ondeleted={async () => { deleting = false; await refreshRows(); onback(); }} />
  {/if}
  {#if choosingCover}
    <CoverPicker {folder} {id} onclose={() => (choosingCover = false)} ondone={() => { choosingCover = false; void refreshRows(); }} />
  {/if}
  {#if error}<div class="pad"><Banner inline tone="bad" role="alert">{error}</Banner></div>{/if}
  {#if alert}
    <ErrorDialog
      title={alert.title}
      problems={alert.problems}
      onclose={() => {
        alert = null;
        if (!loaded) onback();
      }}
    />
  {/if}

  {#if loaded}
    {#if view === "form" && schema}
      {#if narrow}
        <div class="bar">
          <Segmented
            label={t.form.side.viewLabel}
            options={[{ id: "edit", label: t.form.side.edit, icon: "pencil" }, { id: "preview", label: t.form.side.preview, icon: "eye" }, { id: "file", label: t.form.side.file, icon: "file" }]}
            value={pane}
            onchange={(id) => pick(id as "edit" | "preview" | "file")}
          />
        </div>
      {/if}
      <div class="panes" class:hid={sideHidden && !narrow} class:narrow data-show={pane}>
        <div class="main">
          <Form {game} saved={savedGame} {schema} problems={liveProblems} {checking} bind:showProblems top={0} {move} onask={(q) => (question = q)} onchange={edited} onstore={(k) => (previewStore = k)} />
        </div>
        <aside class="side">
          <SidePanel view={sideView} onview={setSideView} onhide={() => hideSide(true)} {card} {stores} onstore={(k) => (previewStore = k)} {cover} json={fileText} file={`${id}.json`} bar={narrow} onchangecover={() => (choosingCover = true)} />
        </aside>
      </div>
    {:else}
      <div class="raw">
        <JsonView editable label={id} value={text} oninput={(v) => { text = v; saved = false; }} />
      </div>
    {/if}
  {/if}
  </div>
  {#snippet footer()}<EditorFooter {onsubmit} unsaved={dirty} />{/snippet}
</ScrollPage>

{#if question}
  <Confirm message={question.message} ok={question.ok} cancel={t.form.keep} danger onok={answer} oncancel={() => (question = null)} />
{/if}

{#if asking}
  <Confirm message={t.form.revertAsk} ok={t.form.revertYes} cancel={t.cancel} danger onok={revertAll} oncancel={() => (asking = false)} />
{/if}

{#if review}
  <Dialog id="w-title" title={t.writeTitle} role="dialog" width={760} onclose={() => (preview = null)}>
    {#if review.same}
      <p class="mute">{t.noChanges}</p>
    {:else}
      {#if review.new_file}<p class="mute">{t.newFile}</p>{/if}
      <pre class="diff">{#each diffLines(review.diff) as l}<span class={l.kind}>{l.kind === "add" ? "+" : l.kind === "del" ? "-" : l.kind === "ctx" ? " " : ""}{l.text}
</span>{/each}</pre>
    {/if}
    {#snippet actions()}
      <Button onclick={() => (preview = null)}>{t.cancel}</Button>
      <Button kind="primary" onclick={write}>{t.write}</Button>
    {/snippet}
  </Dialog>
{/if}

<style>
  /* The size container for the form's @container rules. */
  /* ScrollPage's `--scroll-h` is the visible height, which a percentage isn't once it's inside a scrolling flex item. */
  .screen { display: flex; flex-direction: column; height: var(--scroll-h, 100%); container: page / inline-size; }
  /* The form and the side column each scroll under the header, so the preview stays in view beside a long form. */
  .panes { display: grid; flex: 1; grid-template-columns: minmax(0, 1fr) clamp(380px, 50%, 600px); grid-template-rows: minmax(0, 1fr); min-height: 0; }
  .panes.hid { grid-template-columns: minmax(0, 1fr); }
  .panes.hid .side { display: none; }
  .main, .side { min-width: 0; min-height: 0; overflow: auto; }
  /* The form's width rules (`@container page`) follow this column, not the whole page. */
  .main { container: page / inline-size; }
  .side { border-left: 1px solid var(--line); }
  .panes.narrow { grid-template-columns: minmax(0, 1fr); }
  .panes.narrow .side { border-left: 0; }
  .panes.narrow[data-show="edit"] .side, .panes.narrow:not([data-show="edit"]) .main { display: none; }
  .bar { padding: 10px 20px; border-bottom: 1px solid var(--line); }
  .bar :global(.seg) { display: flex; }
  .bar :global(.seg button) { flex: 1; }
  .name { min-width: 0; }
  .name h1 { overflow: hidden; font-size: var(--fs-title); font-weight: 600; line-height: 1.3; text-overflow: ellipsis; white-space: nowrap; }
  .name p { overflow: hidden; color: var(--mute); font-size: var(--fs-small); text-overflow: ellipsis; white-space: nowrap; }
  .name em { color: var(--brass); font-style: normal; }
  .saved { color: var(--teal); font-size: var(--fs-small); white-space: nowrap; }
  .unsaved { color: var(--brass); font-size: var(--fs-small); white-space: nowrap; }
  .count { height: var(--h-ctl); padding: 0 12px; border: 1px solid var(--red-line); border-radius: var(--r-btn); background: var(--red-bg); color: var(--red); font-size: var(--fs-medium); cursor: pointer; white-space: nowrap; }
  .raw { padding: 18px 28px; }
  .pad { padding: 14px 28px; }
  .diff { overflow: auto; margin: 0; padding: 10px; border-radius: var(--r-btn); background: var(--bg); font: var(--fs-code)/1.5 var(--mono); }
  .diff span { display: block; white-space: pre; }
  .add { background: color-mix(in srgb, var(--teal) 14%, transparent); color: var(--teal); }
  .del { background: color-mix(in srgb, var(--red) 14%, transparent); color: var(--red); }
</style>
