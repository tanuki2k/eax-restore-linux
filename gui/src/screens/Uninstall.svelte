<script lang="ts">
  import { onMount } from "svelte";
  import {
    openInstall,
    reviewUninstall,
    setUninstallOption,
    startRun,
    type GameCard,
    type UninstallOption,
    type UninstallReview,
  } from "../lib/api";
  import { uninstall as t } from "../lib/strings";

  let { card, onback, onstart }: { card: GameCard; onback: () => void; onstart: () => void } =
    $props();

  let review: UninstallReview | null = $state(null);
  let error: string | null = $state(null);
  let starting = $state(false);

  onMount(async () => {
    try {
      // The uninstall is read from the same page the install uses.
      await openInstall(card.key);
      review = await reviewUninstall(card.key);
    } catch (e) {
      error = String(e);
    }
  });

  async function toggle(id: UninstallOption["id"], on: boolean) {
    try {
      review = await setUninstallOption(card.key, id, on);
    } catch (e) {
      error = String(e);
    }
  }

  async function go() {
    starting = true;
    try {
      await startRun(card.key);
      onstart();
    } catch (e) {
      error = String(e);
      starting = false;
    }
  }
</script>

<section>
  <h1>{t.title}</h1>
  <p class="mute">{card.name}</p>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if !review && !error}
    <p class="mute">{t.loading}</p>
  {:else if review}
    <h2>{t.files}</h2>
    <ul class="files">
      {#each review.files as f}
        <li><code>{f.path}</code>{#if f.restores} <span class="mute">· {t.restores}</span>{/if}</li>
      {/each}
    </ul>
    {#if review.replaced.length}
      <h2>{t.replaced}</h2>
      <ul class="files">{#each review.replaced as p}<li><code>{p}</code></li>{/each}</ul>
    {/if}
    {#if review.shared_with > 0}<p class="mute">{t.shared(review.shared_with)}</p>{/if}

    {#if review.options.length}
      <h2>{t.choices}</h2>
      <div class="group">
        {#each review.options as o}
          <label class="row">
            <input type="checkbox" checked={o.on} onchange={(e) => toggle(o.id, e.currentTarget.checked)} />
            {o.label}
          </label>
        {/each}
      </div>
    {/if}
  {/if}

  <div class="actions">
    <button onclick={onback}>{t.back}</button>
    {#if review}
      <button class="primary" disabled={starting} onclick={go}>{t.go}</button>
    {/if}
  </div>
</section>

<style>
  section { padding: 22px 28px 40px; max-width: 760px; }
  h1 { font-size: 22px; }
  h2 { margin: 20px 0 8px; font-size: 13px; font-weight: 600; color: var(--mute); }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .files { display: grid; gap: 4px; padding: 0; list-style: none; word-break: break-all; }
  .group { border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  .row { display: flex; gap: 10px; align-items: center; padding: 11px 14px; border-bottom: 1px solid var(--line); }
  .row:last-child { border-bottom: 0; }
  .actions { display: flex; gap: 10px; margin-top: 24px; }
  button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); cursor: pointer; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .primary:disabled { opacity: 0.5; cursor: default; }
</style>
