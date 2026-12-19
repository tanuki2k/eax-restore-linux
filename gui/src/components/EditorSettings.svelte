<script lang="ts">
  import Section from "./ui/Section.svelte";
  import IgdbSettings from "./IgdbSettings.svelte";
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getEditor, setEditor, updateGameFiles, type EditorState } from "../lib/api";
  import { editorSettings as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Button from "./ui/Button.svelte";
  import Toggle from "./ui/Toggle.svelte";

  let { onchange }: { onchange: (enabled: boolean) => void } = $props();

  let info: EditorState | null = $state(null);
  let clone = $state("");
  let error: string | null = $state(null);
  let note: string | null = $state(null);
  let updating = $state(false);
  // The toggle's own state: it can be on while the folder is still empty, and nothing is saved until a folder is given.
  let custom = $state(false);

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

  async function browse() {
    const picked = await open({ directory: true, multiple: false, title: t.pick });
    // Cancelling the picker leaves the field as it was.
    if (typeof picked === "string") {
      clone = picked;
      await apply(true, clone);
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
      custom = !!info.clone;
    } catch (e) {
      error = String(e);
    }
  });
</script>

<Section title={t.heading}>
  <Card>
    <Row label={t.mode} hint={t.modeHelp}>
      <Toggle label={t.mode} checked={current?.enabled ?? false} onchange={() => apply(!(current?.enabled ?? false), clone)} />
    </Row>
    {#if current?.enabled}
      <Row label={t.clone} hint={t.cloneHelp}>
        <Toggle
          label={t.clone}
          checked={custom}
          onchange={() => {
            custom = !custom;
            // Back to the app's copy right away; turning it on waits for a folder.
            if (!custom) apply(true, "");
          }}
        />
      </Row>
      {#if custom}
        <div class="inline">
          <input id="clone-folder" type="text" bind:value={clone} placeholder={t.clonePlaceholder} aria-label={t.clone} onchange={() => clone.trim() && apply(true, clone)} />
          <Button onclick={browse}>{t.browse}</Button>
        </div>
      {/if}
      {#if !current.clone}
        <Row label={t.update} hint={note ?? t.updateHelp}>
          <Button disabled={updating} onclick={update}>{updating ? t.updating : t.update}</Button>
        </Row>
      {/if}
    {/if}
  </Card>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Section>
{#if current?.enabled}<IgdbSettings />{/if}

<style>
  .inline { display: flex; gap: 8px; padding-bottom: 9px; }
  .inline input { flex: 1 1 auto; min-width: 0; }
</style>
