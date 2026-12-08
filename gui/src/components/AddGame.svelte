<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { editorNew, installedTitles } from "../lib/api";
  import { slugify, unprofiled, type EditorFolder, type InstalledTitle } from "../lib/editor";
  import { storeLabel } from "../lib/format";
  import { search } from "../lib/search";
  import { ed, refreshRows } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Field from "./ui/Field.svelte";

  let { oncreated }: { oncreated: (folder: EditorFolder, id: string) => void } = $props();

  let name = $state("");
  let id = $state("");
  let touched = $state(false);
  let error: string | null = $state(null);

  // null while the libraries are being read.
  let installed: InstalledTitle[] | null = $state(null);
  let query = $state("");
  let picked: InstalledTitle | null = $state(null);
  const free = $derived(installed ? unprofiled(installed, ed.rows) : []);
  const shown = $derived(search(free, query, (g) => g.name));

  onMount(async () => {
    try {
      installed = await installedTitles();
    } catch {
      // The name can still be typed, which is all the dialog needs.
      installed = [];
    }
  });

  function pick(g: InstalledTitle) {
    picked = g;
    name = g.name;
    id = slugify(g.name);
    touched = false;
  }

  async function create() {
    error = null;
    try {
      await editorNew(id, name.trim(), picked?.store, picked?.id);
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
    {#if installed}
      <div class="from">
        <span class="head">{t.addFromLibrary}</span>
        {#if free.length === 0}
          <p class="mute">{installed.length ? t.addNone : t.addNoGames}</p>
        {:else}
          <input type="search" placeholder={t.addSearch} aria-label={t.addSearch} bind:value={query} />
          <ul>
            {#each shown as g (g.store + g.id)}
              <li><button type="button" class="game" class:on={picked === g} aria-pressed={picked === g} onclick={() => pick(g)}>
                <span class="icon" aria-hidden="true">{g.name.slice(0, 1)}{#if g.icon}<img src={convertFileSrc(g.icon)} alt="" loading="lazy" onerror={(e) => (e.currentTarget as HTMLImageElement).remove()} />{/if}</span>
                <span class="title">{g.name}</span>
                <small>{storeLabel(g.store)}</small>
                <small class="appid">{g.id}</small>
              </button></li>
            {:else}
              <li class="mute">{t.addNoMatch}</li>
            {/each}
          </ul>
        {/if}
        {#if picked}
          <p class="mute">{t.addFills(storeLabel(picked.store), picked.id)} <button type="button" class="link" onclick={() => (picked = null)}>{t.addClear}</button></p>
        {/if}
      </div>
    {/if}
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
  .from { display: grid; gap: 6px; }
  .head { font-weight: 500; }
  .mute { color: var(--mute); font-size: var(--fs-small); }
  ul { display: grid; gap: 2px; align-content: start; max-height: 260px; margin: 0; padding: 4px; overflow: auto; border: 1px solid var(--line); border-radius: var(--r-input); list-style: none; }
  li.mute { padding: 4px 8px; }
  .game { display: grid; grid-template-columns: 24px minmax(0, 1fr) auto 11ch; gap: 10px; align-items: center; width: 100%; padding: 5px 8px; border: 1px solid transparent; border-radius: 6px; background: none; color: var(--text); text-align: left; cursor: pointer; }
  .game:hover { background: var(--panel2); }
  .game.on { border-color: var(--brass); background: var(--brass-bg); }
  small { color: var(--mute); }
  .appid { font-family: var(--mono); text-align: right; }
  .title { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* The first letter shows through when there's no picture, or it fails to load. */
  .icon { position: relative; display: grid; place-items: center; width: 24px; height: 24px; overflow: hidden; border-radius: 5px; background: var(--panel2); color: var(--mute); font-size: 12px; font-weight: 600; }
  .icon img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; background: var(--panel2); }
  .link { padding: 0; border: 0; background: none; color: var(--blue); font: inherit; cursor: pointer; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
