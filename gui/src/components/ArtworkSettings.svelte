<script lang="ts">
  import { onMount } from "svelte";
  import { fetchCovers, getArtKey, setArtKey } from "../lib/api";
  import { artwork as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Button from "./ui/Button.svelte";

  let isSet = $state(false);
  let key = $state("");
  let busy = $state(false);
  let note: string | null = $state(null);
  let error: string | null = $state(null);

  async function save() {
    busy = true;
    error = null;
    try {
      isSet = await setArtKey(key);
      key = "";
      note = t.saved;
      // The Library fills in the next time it opens, so the answer is only reported here.
      note = t.found(await fetchCovers());
    } catch (e) {
      error = String(e);
      note = null;
    } finally {
      busy = false;
    }
  }

  async function remove() {
    error = null;
    try {
      isSet = await setArtKey("");
      note = t.removed;
    } catch (e) {
      error = String(e);
    }
  }

  onMount(async () => {
    try {
      isSet = await getArtKey();
    } catch (e) {
      error = String(e);
    }
  });
</script>

<div class="sect">
  <h2>{t.heading}</h2>
  <Card>
    <Row label={t.key} hint={t.keyHelp}>
      <form onsubmit={(e) => { e.preventDefault(); void save(); }}>
        <input type="password" autocomplete="off" spellcheck="false" bind:value={key} placeholder={isSet ? t.isSet : t.placeholder} aria-label={t.key} />
        <Button type="submit" disabled={busy || !key.trim()}>{t.save}</Button>
        {#if isSet}<Button kind="danger" disabled={busy} onclick={remove}>{t.remove}</Button>{/if}
      </form>
    </Row>
    <p class="note">{t.sends}</p>
  </Card>
  {#if note}<p class="mute" role="status">{note}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</div>

<style>
  .sect { display: grid; gap: 10px; }
  h2 { font-size: 15px; font-weight: 600; }
  form { display: flex; flex-wrap: wrap; gap: 8px; justify-content: flex-end; }
  input { width: min(260px, 100%); }
  .note { margin-top: 10px; color: var(--mute); font-size: var(--fs-small); }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
</style>
