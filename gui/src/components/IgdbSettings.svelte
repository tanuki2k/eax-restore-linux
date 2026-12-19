<script lang="ts">
  import Section from "./ui/Section.svelte";
  import { onMount } from "svelte";
  import { igdbForget, igdbSave, igdbStatus, openUrl } from "../lib/api";
  import { igdbSettings as t } from "../lib/strings";
  import Card from "./ui/Card.svelte";
  import Row from "./ui/Row.svelte";
  import Button from "./ui/Button.svelte";
  import TextLink from "./ui/TextLink.svelte";

  /** The Twitch application IGDB needs. The ID is kept in `gui.json`; the secret goes in the desktop's wallet and is never shown again. */
  let saved: string | null = $state(null);
  let id = $state("");
  let secret = $state("");
  let busy = $state(false);
  let note: string | null = $state(null);
  let error: string | null = $state(null);

  async function save() {
    busy = true;
    error = null;
    note = t.checking;
    try {
      saved = await igdbSave(id, secret);
      id = "";
      secret = "";
      note = t.saved(saved);
    } catch (e) {
      error = String(e);
      note = null;
    } finally {
      busy = false;
    }
  }

  async function forget() {
    error = null;
    try {
      await igdbForget();
      saved = null;
      note = t.forgotten;
    } catch (e) {
      error = String(e);
    }
  }

  onMount(async () => {
    saved = await igdbStatus().catch(() => null);
  });
</script>

<Section title={t.heading}>
  <Card>
    <p class="mute intro">{t.intro} <TextLink onclick={() => openUrl(t.guidePage).catch((e) => (error = String(e)))}>{t.guide}</TextLink>.</p>
    {#if saved}
      <Row label={t.clientId} hint={t.saved(saved)}>
        <Button kind="danger" disabled={busy} onclick={forget}>{t.forget}</Button>
      </Row>
    {:else}
      <form onsubmit={(e) => { e.preventDefault(); void save(); }}>
        <Row label={t.clientId}>
          <input type="text" autocomplete="off" spellcheck="false" bind:value={id} aria-label={t.clientId} />
        </Row>
        <Row label={t.secret}>
          <input type="password" autocomplete="off" spellcheck="false" bind:value={secret} aria-label={t.secret} />
        </Row>
        <div class="acts"><Button type="submit" kind="primary" disabled={busy || !id.trim() || !secret.trim()}>{t.save}</Button></div>
      </form>
    {/if}
  </Card>
  {#if note}<p class="mute" role="status">{note}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
</Section>

<style>
  .intro { margin-bottom: 10px; font-size: var(--fs-small); }
  input { width: 360px; max-width: 100%; }
  .acts { display: flex; justify-content: flex-end; padding-top: 10px; }
</style>
