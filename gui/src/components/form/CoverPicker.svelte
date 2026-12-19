<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { coverCandidates, getArtKey, pickCover, resetCover, type CoverChoice } from "../../lib/api";
  import { editorText } from "../../lib/strings";
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";

  /** Lets the player choose a profile's cover from SteamGridDB's best-rated, or hand it back to the automatic pick. */
  let { folder, id, onclose, ondone }: { folder: string; id: string; onclose: () => void; ondone: () => void } = $props();
  const t = editorText.form.cover;

  let choices = $state<CoverChoice[] | null>(null);
  let keyless = $state(false);
  let error = $state<string | null>(null);
  let busy = $state(false);

  onMount(async () => {
    try {
      if (!(await getArtKey())) {
        keyless = true;
        return;
      }
      choices = await coverCandidates(folder, id);
    } catch (e) {
      error = String(e);
    }
  });

  async function run(job: () => Promise<void>) {
    busy = true;
    error = null;
    try {
      await job();
      ondone();
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }
</script>

<Dialog title={t.title} role="dialog" width={640} {onclose}>
  {#if keyless}
    <p>{t.noKey}</p>
  {:else}
    <p class="note">{t.intro}</p>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    {#if choices === null && !error}
      <p role="status">{t.loading}</p>
    {:else if choices}
      <div class="grid">
        {#each choices as c (c.url)}
          <button type="button" class="pick" disabled={busy} onclick={() => void run(() => pickCover(folder, id, c.url))}>
            <img src={convertFileSrc(c.thumb)} alt="" />
            <span>{t.score(c.score)}</span>
          </button>
        {/each}
      </div>
    {/if}
  {/if}
  {#snippet actions()}
    {#if !keyless}<Button disabled={busy} onclick={() => void run(() => resetCover(folder, id))}>{t.automatic}</Button>{/if}
    <Button onclick={onclose}>{t.cancel}</Button>
  {/snippet}
</Dialog>

<style>
  .note { color: var(--mute); }
  .error { color: var(--bad, #e5484d); }
  .grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(110px, 1fr)); gap: 12px; max-height: 50vh; overflow-y: auto; }
  .pick { display: grid; gap: 4px; padding: 6px; border: 1px solid var(--line); border-radius: 8px; background: transparent; color: inherit; font-size: var(--fs-small); cursor: pointer; text-align: center; }
  .pick:hover:not(:disabled), .pick:focus-visible { outline: 2px solid var(--accent, currentColor); }
  .pick:disabled { opacity: 0.5; cursor: default; }
  img { display: block; width: 100%; aspect-ratio: 2 / 3; object-fit: cover; border-radius: 5px; }
</style>
