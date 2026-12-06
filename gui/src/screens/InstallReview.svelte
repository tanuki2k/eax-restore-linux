<script lang="ts">
  import { onMount } from "svelte";
  import { reviewApply, reviewInstall, startRun, type GameCard, type Review } from "../lib/api";
  import { install as t } from "../lib/strings";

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

<section>
  <h1>{t.reviewTitle}</h1>
  {#if error}<p class="error" role="alert">{error}</p>{/if}

  {#if !review && !error}
    <p class="mute">{t.reviewing}</p>
  {:else if review}
    {#if review.nothing_to_do}
      <p>{t.nothingToChange}</p>
    {:else}
      <p class="heading" class:caution={review.caution}>{review.heading}</p>
      <dl>
        {#each review.lines as line}
          <dt>{line.label}</dt>
          <dd>{line.value}</dd>
        {/each}
      </dl>
    {/if}
  {/if}

  <div class="actions">
    <!-- After a caution the safe answer comes first, as it does in the terminal app. -->
    <button onclick={onback}>{review?.caution ? t.back : t.changeChoices}</button>
    {#if review && !review.nothing_to_do}
      <button class="primary" disabled={starting} onclick={start}>
        {review.title === "Install" ? t.start : t.apply}
      </button>
    {/if}
  </div>
</section>

<style>
  section { padding: 22px 28px 40px; max-width: 760px; }
  h1 { font-size: 22px; margin-bottom: 12px; }
  .mute { color: var(--mute); }
  .error { margin: 10px 0; color: var(--red); }
  .heading { margin-bottom: 14px; white-space: pre-line; }
  .caution { padding: 12px 14px; border: 1px solid #5a4a22; border-radius: 9px; background: #231d0e; }
  dl { display: grid; grid-template-columns: 200px 1fr; gap: 8px 14px; padding: 14px; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  dt { color: var(--mute); }
  dd { margin: 0; }
  .actions { display: flex; gap: 10px; margin-top: 22px; }
  button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); cursor: pointer; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .primary:disabled { opacity: 0.5; cursor: default; }
</style>
