<script lang="ts">
  import { clearCache, type CacheInfo } from "../lib/api";
  import { formatBytes } from "../lib/format";
  import { nameMatches } from "../lib/prefix";
  import { cacheSettings as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  let { info, onclose, ondone }: { info: CacheInfo; onclose: () => void; ondone: (freed: number) => void } = $props();

  let error: string | null = $state(null);
  let deleting = $state(false);
  // As for a Wine prefix, like deleting a repository on GitHub: what, then what it means, then the words.
  let step: 1 | 2 | 3 = $state(1);
  let typed = $state("");
  const confirmed = $derived(nameMatches(typed, t.phrase));

  async function remove() {
    // Enter in the box gets here without the button, so the check can't live on the button alone.
    if (!confirmed || deleting) return;
    deleting = true;
    error = null;
    try {
      ondone(await clearCache());
    } catch (e) {
      error = String(e);
      deleting = false;
    }
  }

  function next(e: MouseEvent) {
    // The next button appears under the pointer, so a double-click would skip past the warnings.
    if (e.detail > 1) return;
    step = step === 1 ? 2 : 3;
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && !deleting && onclose()} />

<div class="backdrop" role="presentation">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="cache-title">
    <h2 id="cache-title">{t.dialogTitle}</h2>
    {#if step === 1}
      <p class="path">{info.path}</p>
      <ul>
        {#each info.items as item (item.label)}
          <li><span>{item.label}</span><span class="size">{formatBytes(item.bytes)}</span></li>
        {/each}
      </ul>
    {:else if step === 2}
      <p>{t.redownload}</p>
      <p class="warn">{t.offline}</p>
      <p class="warn">{t.prereleases}</p>
    {:else}
      <label class="confirm">
        <span>{t.confirmBefore} <span class="name">{t.phrase}</span> {t.confirmAfter}</span>
        <input
          type="text"
          autocomplete="off"
          spellcheck="false"
          disabled={deleting}
          bind:value={typed}
          onkeydown={(e) => e.key === "Enter" && remove()}
          {@attach (el) => el.focus()}
        />
      </label>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <Button disabled={deleting} onclick={onclose}>{t.clearNo}</Button>
      <!-- A new button for each step, so a held Enter key can't carry focus through all of them. -->
      {#key step}
        {#if step < 3}
          <Button kind="danger" onclick={next}>{step === 1 ? t.want : t.understand}</Button>
        {:else}
          <Button kind="danger" disabled={deleting || !confirmed} onclick={remove}>{deleting ? t.clearing : t.clearYes}</Button>
        {/if}
      {/key}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 20; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { display: grid; gap: 10px; width: min(500px, 92vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  h2 { font-size: 16px; }
  p { margin: 0; }
  ul { display: grid; gap: 4px; margin: 0; padding: 0; list-style: none; }
  li { display: flex; justify-content: space-between; gap: 12px; }
  .path { overflow-wrap: anywhere; font-family: var(--mono); font-size: var(--fs-small); }
  .size { color: var(--mute); font-variant-numeric: tabular-nums; }
  .warn { color: var(--warn); }
  .error { color: var(--red); }
  .confirm { display: grid; gap: 6px; margin-top: 6px; }
  .name { padding: 1px 5px; border-radius: 4px; background: var(--panel2); font-family: var(--mono); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
