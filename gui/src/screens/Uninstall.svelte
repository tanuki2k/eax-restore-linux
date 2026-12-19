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
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import BottomBar from "../components/ui/BottomBar.svelte";
  import Stepper from "../components/ui/Stepper.svelte";
  import ToolSplit from "../components/ui/ToolSplit.svelte";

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

<ScrollPage>
  {#snippet header()}
  <PageHeader title={t.title}>
      {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <ToolSplit stack>
      {#snippet main()}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if !review && !error}
      <p class="mute">{t.loading}</p>
    {:else if review}
      <Card title={t.files}>
        <ul class="files">
          {#each review.files as f}
            <li><code>{f.path}</code>{#if f.restores} <span class="mute">· {t.restores}</span>{/if}</li>
          {/each}
        </ul>
      </Card>
      {#if review.replaced.length}
        <Card title={t.replaced}>
          <ul class="files">{#each review.replaced as p}<li><code>{p}</code></li>{/each}</ul>
        </Card>
      {/if}
      {#if review.shared_with > 0}<p class="mute">{t.shared(review.shared_with)}</p>{/if}

      {#if review.options.length}
        <Card title={t.choices}>
          {#each review.options as o}
            <Row label={o.label} labelFor={`un-${o.id}`}>
              <input id={`un-${o.id}`} type="checkbox" checked={o.on} aria-label={o.label} onchange={(e) => toggle(o.id, e.currentTarget.checked)} />
            </Row>
          {/each}
        </Card>
      {/if}
      <BottomBar>
        <span></span>
        <Button kind="danger" disabled={starting} onclick={go}>{t.go}</Button>
      </BottomBar>
    {/if}
      {/snippet}
      {#snippet side()}
        <Card title={t.goodTitle}>
          <ul class="tips">{#each t.good as item}<li>{item}</li>{/each}</ul>
        </Card>
      {/snippet}
    </ToolSplit>
  </div>
</ScrollPage>

<style>
  .page { display: grid; gap: 18px; padding: 24px 28px 40px; }
  .tips { display: grid; gap: 10px; margin: 0; padding: 0 0 0 18px; color: var(--mute); }
  .files { display: grid; gap: 6px; padding: 0; list-style: none; word-break: break-all; font-size: var(--fs-small); }
  code { font-family: var(--mono); }
</style>
