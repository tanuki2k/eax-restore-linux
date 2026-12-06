<script lang="ts">
  import { onMount } from "svelte";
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

<div class="sect">
  <h2>{t.heading}</h2>
  <Card>
    <Row label={t.mode} hint={t.modeHelp}>
      <Toggle label={t.mode} checked={current?.enabled ?? false} onchange={() => apply(!(current?.enabled ?? false), clone)} />
    </Row>
    {#if current?.enabled}
      <Row label={t.clone} hint={t.cloneHelp}>
        <span class="inline">
          <input id="clone-folder" type="text" bind:value={clone} placeholder={t.clonePlaceholder} aria-label={t.clone} />
          <Button onclick={() => apply(true, clone)}>{t.use}</Button>
        </span>
      </Row>
      {#if !current.clone}
        <Row label={t.update} hint={note ?? t.updateHelp}>
          <Button disabled={updating} onclick={update}>{updating ? t.updating : t.update}</Button>
        </Row>
      {/if}
    {/if}
  </Card>
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .sect { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
  .error { color: var(--red); }
  .inline { display: flex; gap: 8px; }
  .inline { flex-wrap: wrap; }
  .inline input { width: min(260px, 100%); }
</style>
