<script lang="ts">
  import Section from "./ui/Section.svelte";
  import { onMount } from "svelte";
  import { fetchCovers, getArtKey, openUrl, setArtKey } from "../lib/api";
  import { artwork as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Button from "./ui/Button.svelte";
  import TextLink from "./ui/TextLink.svelte";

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

<Section title={t.heading}>
  <Card>
    <Row label={t.key} hint={t.keyHelp}>
      <form onsubmit={(e) => { e.preventDefault(); void save(); }}>
        <input type="password" autocomplete="off" spellcheck="false" bind:value={key} placeholder={isSet ? "••••••••••••••••" : t.placeholder} aria-label={t.key} />
        {#if key.trim() || !isSet}
          <Button type="submit" kind="primary" disabled={busy || !key.trim()}>{t.save}</Button>
        {:else}
          <Button kind="danger" disabled={busy} onclick={remove}>{t.remove}</Button>
        {/if}
      </form>
    </Row>
    <p class="note">{t.sends} <TextLink onclick={() => openUrl(t.keyPage).catch((e) => (error = String(e)))}>{t.getKey}</TextLink></p>
  </Card>
  {#if note}<p class="mute" role="status">{note}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Section>

<style>
  form { display: flex; flex-wrap: nowrap; align-items: center; gap: 8px; justify-content: flex-end; }
  input { flex: 1 1 200px; min-width: 0; width: min(240px, 100%); }
  form :global(button) { flex: none; }
  .note { margin-top: 10px; color: var(--mute); font-size: var(--fs-small); }
</style>
