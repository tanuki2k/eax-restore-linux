<script lang="ts">
  import { onMount } from "svelte";
  import { editorNew, installedTitles } from "../lib/api";
  import { slugify, unprofiled, type EditorFolder, type InstalledTitle } from "../lib/editor";
  import { storeLabel } from "../lib/format";
  import { search } from "../lib/search";
  import { ed, refreshRows } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Dialog from "./ui/Dialog.svelte";
  import Field from "./ui/Field.svelte";
  import PickList from "./ui/PickList.svelte";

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

<Dialog id="add-title" title={t.add} role="dialog" width={520} onclose={() => (ed.adding = false)}>
    <form onsubmit={(e) => { e.preventDefault(); void create(); }}>
    {#if installed}
      <div class="from">
        <span class="head">{t.addFromLibrary}</span>
        {#if free.length === 0}
          <p class="mute">{installed.length ? t.addNone : t.addNoGames}</p>
        {:else}
          <input type="search" placeholder={t.addSearch} aria-label={t.addSearch} bind:value={query} />
          <PickList items={shown} key={(g) => g.store + g.id} {picked} empty={t.addNoMatch} onpick={pick}>
            {#snippet tail(g)}<small>{storeLabel(g.store)}</small><small class="appid">{g.id}</small>{/snippet}
          </PickList>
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
</Dialog>

<style>
  form { display: grid; gap: 8px; }
  .error { color: var(--red); }
  .from { display: grid; gap: 6px; }
  .head { font-weight: 500; }
  .mute { color: var(--mute); font-size: var(--fs-small); }
  small { color: var(--mute); }
  .appid { width: 11ch; font-family: var(--mono); text-align: right; }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
