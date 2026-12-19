<script lang="ts">
  import { editorDelete } from "../../lib/api";
  import { editorText } from "../../lib/strings";
  import TypedConfirm from "../ui/TypedConfirm.svelte";

  /** Three steps before a profile's file goes: what it deletes, what that means, then typing its name. */
  let { folder, id, name, onclose, ondeleted }: { folder: string; id: string; name: string; onclose: () => void; ondeleted: () => void } = $props();
  const t = editorText.form.del;

  let busy = $state(false);
  let error: string | null = $state(null);

  async function remove() {
    if (busy) return;
    busy = true;
    error = null;
    try {
      await editorDelete(folder, id);
      ondeleted();
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }
</script>

<TypedConfirm
  id="delete-profile-title"
  title={t.title(name)}
  phrase={name}
  confirmBefore={t.confirmBefore}
  confirmAfter={t.confirmAfter}
  cancel={t.cancel}
  want={t.want}
  understand={t.understand}
  ok={t.ok}
  working={t.deleting}
  {busy}
  {error}
  onconfirm={remove}
  {onclose}
>
  {#snippet first()}
    <p>{t.first(`data/${folder}/${id}.json`)}</p>
  {/snippet}
  {#snippet second()}
    <p>{t.second}</p>
  {/snippet}
</TypedConfirm>

<style>
  p { margin: 0; }
</style>
