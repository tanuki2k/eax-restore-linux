<script lang="ts">
  import { onMount } from "svelte";
  import { reviewApply, reviewInstall, startRun, type GameCard, type Review } from "../lib/api";
  import { install as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import BottomBar from "../components/ui/BottomBar.svelte";
  import Stepper from "../components/ui/Stepper.svelte";
  import ToolSplit from "../components/ui/ToolSplit.svelte";

  let {
    card,
    installed,
    onback,
    onstart,
  }: { card: GameCard; installed: boolean; onback: () => void; onstart: () => void } = $props();

  let review: Review | null = $state(null);
  let error: string | null = $state(null);
  let starting = $state(false);

  onMount(async () => {
    try {
      review = await (installed ? reviewApply : reviewInstall)(card.key);
    } catch (e) {
      error = String(e);
    }
  });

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
      {#snippet crumb()}<Button onclick={onback}>← {review?.caution ? t.back : t.changeChoices}</Button>{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <Stepper steps={[...t.steps]} current={1} />
    <ToolSplit stack>
      {#snippet main()}
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#if !review && !error}
      <p class="mute">{t.reviewing}</p>
    {:else if review}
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
          <Button kind="primary" disabled={starting} onclick={start}>{review.title === "Install" ? t.start : t.apply}</Button>
        {/if}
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
  .caution { margin-bottom: 12px; padding: 12px 14px; border: 1px solid var(--brass-line); border-radius: var(--r-input); background: var(--brass-bg); white-space: pre-line; }
</style>
