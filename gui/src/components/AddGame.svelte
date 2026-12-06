<script lang="ts">
  import { editorNew } from "../lib/api";
  import { slugify, type EditorFolder } from "../lib/editor";
  import { ed, refreshRows } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Field from "./ui/Field.svelte";

  let { oncreated }: { oncreated: (folder: EditorFolder, id: string) => void } = $props();

  let name = $state("");
  let id = $state("");
  let touched = $state(false);
  let error: string | null = $state(null);

  async function create() {
    error = null;
    try {
      await editorNew(id, name.trim());
      await refreshRows();
      ed.adding = false;
      oncreated("games", id);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<div class="backdrop" role="presentation">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="add-title">
    <h2 id="add-title">{t.add}</h2>
    <form onsubmit={(e) => { e.preventDefault(); void create(); }}>
    <Field label={t.addName}><input type="text" bind:value={name} oninput={() => !touched && (id = slugify(name))} /></Field>
    <Field label={t.addId} hint={t.addHint}><input type="text" bind:value={id} oninput={() => (touched = true)} /></Field>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <Button onclick={() => (ed.adding = false)}>{t.cancel}</Button>
      <Button kind="primary" type="submit" disabled={!name.trim() || !id}>{t.create}</Button>
    </div>
    </form>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 50; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { display: grid; gap: 8px; width: min(520px, 92vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  form { display: grid; gap: 8px; }
  h2 { margin-bottom: 6px; font-size: 16px; }
  .error { color: var(--red); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
