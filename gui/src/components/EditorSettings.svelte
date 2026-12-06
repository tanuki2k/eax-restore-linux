<script lang="ts">
  import { onMount } from "svelte";
  import { getEditor, setEditor, updateGameFiles, type EditorState } from "../lib/api";
  import { editorSettings as t } from "../lib/strings";

  let { onchange }: { onchange: (enabled: boolean) => void } = $props();

  let info: EditorState | null = $state(null);
  let clone = $state("");
  let error: string | null = $state(null);
  let note: string | null = $state(null);
  let updating = $state(false);

  const current = $derived(info as EditorState | null);

  async function apply(enabled: boolean, folder: string) {
    try {
      info = await setEditor(enabled, folder);
      clone = info.clone ?? "";
      error = null;
      onchange(info.enabled);
    } catch (e) {
      error = String(e);
    }
  }

  async function update() {
    updating = true;
    note = null;
    try {
      const r = await updateGameFiles();
      note = t.updated(r.added, r.updated, r.kept);
      error = null;
      info = await getEditor();
    } catch (e) {
      error = String(e);
    } finally {
      updating = false;
    }
  }

  onMount(async () => {
    try {
      info = await getEditor();
      clone = info.clone ?? "";
    } catch (e) {
      error = String(e);
    }
  });
</script>

<h2>{t.heading}</h2>
<div class="group">
  <label class="row">
    <span class="name">{t.mode}</span>
    <select
      value={current?.enabled ? "on" : "off"}
      onchange={(e) => apply(e.currentTarget.value === "on", clone)}
    >
      <option value="off">{t.off}</option>
      <option value="on">{t.on}</option>
    </select>
    <span class="help mute">{t.modeHelp}</span>
  </label>
  {#if current?.enabled}
    <div class="row">
      <label class="name" for="clone-folder">{t.clone}</label>
      <span class="inline">
        <input id="clone-folder" type="text" bind:value={clone} placeholder={t.clonePlaceholder} />
        <button onclick={() => apply(true, clone)}>{t.use}</button>
      </span>
      <span class="help mute">{t.cloneHelp}</span>
    </div>
    {#if !current.clone}
      <div class="row">
        <span class="name">{t.update}</span>
        <span class="inline"><button disabled={updating} onclick={update}>{updating ? t.updating : t.update}</button></span>
        <span class="help mute">{note ?? t.updateHelp}</span>
      </div>
    {/if}
  {/if}
</div>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<style>
  h2 { margin: 24px 0 8px; font-size: 13px; font-weight: 600; color: var(--mute); }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .group { display: grid; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  .row { display: grid; grid-template-columns: 170px 1fr; gap: 4px 14px; align-items: center; padding: 12px 14px; border-bottom: 1px solid var(--line); }
  .row:last-child { border-bottom: 0; }
  .help { grid-column: 2; font-size: 12.5px; }
  .inline { display: flex; gap: 8px; }
  .inline input { flex: 1; }
  button { padding: 7px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); color: var(--text); cursor: pointer; }
  button:disabled { opacity: 0.6; cursor: default; }
</style>
