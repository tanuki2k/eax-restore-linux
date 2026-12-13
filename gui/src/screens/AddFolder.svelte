<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { openFolderGame, type OpenedFolder } from "../lib/api";
  import { addFolder as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";

  let { onback, onopened }: { onback: () => void; onopened: (r: Exclude<OpenedFolder, { kind: "choose" }>) => void } = $props();

  let path = $state("");
  let busy = $state(false);
  let error: string | null = $state(null);
  /** The launchers that all have this folder, when the player has to pick one. */
  let launchers: string[] = $state([]);

  async function browse() {
    const picked = await open({ directory: true, multiple: false, title: t.pick });
    // Cancelling the picker leaves things as they were.
    if (typeof picked === "string") path = picked;
  }

  async function go(launcher?: string) {
    busy = true;
    error = null;
    try {
      const r = await openFolderGame(path, launcher);
      if (r.kind === "choose") launchers = r.launchers;
      else onopened(r);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<ScrollPage>
  {#snippet header()}
  <PageHeader title={t.title}>
      {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
    </PageHeader>
  {/snippet}
  <div class="page">
    <p class="mute">{t.intro}</p>
    <Card>
      <Row label={t.label} labelFor="folder-path" hint={t.needs}>
        <form onsubmit={(e) => { e.preventDefault(); void go(); }}>
          <input id="folder-path" type="text" bind:value={path} oninput={() => (launchers = [])} placeholder={t.placeholder} spellcheck="false" autocomplete="off" />
          <Button onclick={browse}>{t.browse}</Button>
          <Button type="submit" kind="primary" disabled={busy || !path.trim()}>{t.go}</Button>
        </form>
      </Row>
    </Card>
    {#if launchers.length}
      <Card>
        <Row label={t.chooseLauncher}>
          <div class="pick">
            {#each launchers as l (l)}<Button disabled={busy} onclick={() => go(l)}>{l}</Button>{/each}
          </div>
        </Row>
      </Card>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
</ScrollPage>

<style>
  .page { display: grid; gap: 16px; max-width: 900px; padding: 24px 28px 40px; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
  form { display: flex; flex-wrap: nowrap; align-items: center; gap: 8px; }
  .pick { display: flex; flex-wrap: wrap; gap: 8px; }
  input { flex: 1 1 260px; min-width: 0; }
  form :global(button) { flex: none; }
</style>
