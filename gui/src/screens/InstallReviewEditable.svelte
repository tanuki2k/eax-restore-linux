<!-- Not wired in: the review page with its choices editable in place. Kept for later; InstallReview.svelte is the read-only summary. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { getSetup, reviewApply, reviewInstall, startRun, type GameCard, type Review, type Setup } from "../lib/api";
  import { install as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import BottomBar from "../components/ui/BottomBar.svelte";
  import Stepper from "../components/ui/Stepper.svelte";
  import SetupRows from "../components/SetupRows.svelte";

  let {
    card,
    installed,
    onback,
    onstart,
  }: { card: GameCard; installed: boolean; onback: () => void; onstart: () => void } = $props();

  let review: Review | null = $state(null);
  let error: string | null = $state(null);
  let starting = $state(false);
  let setup: Setup | null = $state(null);
  let busy = $state(false);

  const refresh = async () => (review = await (installed ? reviewApply : reviewInstall)(card.key));

  onMount(async () => {
    try {
      await refresh();
      setup = await getSetup(card.key);
    } catch (e) {
      error = String(e);
    }
  });

  /** A change here drops the lined-up review, so ask for it again. */
  async function run(work: () => Promise<Setup>) {
    busy = true;
    try {
      setup = await work();
      await refresh();
      error = null;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function start() {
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
  <PageHeader title={t.reviewTitle}>
      {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <Stepper steps={[...t.steps]} current={1} />
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if !review && !error}
      <p class="mute">{t.reviewing}</p>
    {:else if review}
      {#if setup}<SetupRows cardKey={card.key} {setup} {busy} {run} />{/if}
      {#if review.nothing_to_do}
        <Card><p>{t.nothingToChange}</p></Card>
      {:else}
        <Card title={review.caution ? undefined : review.heading}>
          {#if review.caution}<p class="caution">{review.heading}</p>{/if}
          {#each review.lines as line}
            <Row label={line.label}><span>{line.value}</span></Row>
          {/each}
        </Card>
      {/if}
      <BottomBar>
        <span class="mute">{t.nothingYet}</span>
        {#if !review.nothing_to_do}
          <Button kind="primary" disabled={starting || busy} onclick={start}>{review.title === "Install" ? t.start : t.apply}</Button>
        {/if}
      </BottomBar>
    {/if}
  </div>
</ScrollPage>

<style>
  .page { display: grid; gap: 18px; max-width: 900px; padding: 24px 28px 40px; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
  .caution { margin-bottom: 12px; padding: 12px 14px; border: 1px solid var(--brass-line); border-radius: var(--r-input); background: var(--brass-bg); white-space: pre-line; }
</style>
