<script lang="ts">
  import ToolSplit from "../components/ui/ToolSplit.svelte";
  import { onMount } from "svelte";
  import {
    answerQuestion,
    dismissRun,
    onCloseBlocked,
    onRunUpdate,
    quitNow,
    runSnapshot,
    type Answer,
    type GameCard,
    type RunSnapshot,
  } from "../lib/api";
  import { progress, stepStates } from "../lib/run";
  import { install as ti, run as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import Notice from "../components/ui/Notice.svelte";
  import Stepper from "../components/ui/Stepper.svelte";
  import QuestionDialog from "../components/QuestionDialog.svelte";

  let {
    card,
    ongame,
  }: { card: GameCard; ongame: () => void } = $props();

  let snap: RunSnapshot | null = $state(null);
  let blocked = $state(false);

  onMount(() => {
    const stops: (() => void)[] = [];
    let gone = false;
    (async () => {
      // A page that opens mid-run (or after it) asks for where things stand.
      const first = await runSnapshot();
      if (first && first.key === card.key) snap = first;
      const off = await onRunUpdate((s) => {
        if (s.key === card.key) snap = s;
      });
      const offBlocked = await onCloseBlocked(() => (blocked = true));
      if (gone) {
        off();
        offBlocked();
      } else stops.push(off, offBlocked);
    })();
    return () => {
      gone = true;
      stops.forEach((f) => f());
    };
  });

  const states = $derived(snap ? stepStates(snap) : []);
  // `snap` is set from event callbacks, which the type checker can't follow,
  // so what the template reads goes through a typed copy.
  const current = $derived(snap as RunSnapshot | null);
  const result = $derived(current?.result ?? null);
  const done = $derived(result !== null);
  // A setting the run turned on is already listed under What changed; only one
  // with something left for the player to do belongs under what to do next.
  const todo = $derived(result?.settings.filter((s) => s.follow_up) ?? []);

  async function answer(a: Answer) {
    try {
      await answerQuestion(a);
    } catch {
      // The question may have just answered itself; the next snapshot shows it.
    }
  }

  async function leave(next: () => void) {
    await dismissRun();
    next();
  }
</script>

{#snippet stepRows()}
  {#if current}
    <ul class="steps">
      {#each current.steps as step, i}
        <li class={states[i]}>
          <span class="mark" aria-label={t.steps[states[i]]}>
            {#if states[i] === "running"}<span class="spin"></span>{:else}{states[i] === "warned" ? "!" : "✓"}{/if}
          </span>
          <span class="title">{step.title}</span>
          {#if step.details.length}<span class="detail mute">{step.details.join(", ")}</span>{/if}
        </li>
      {/each}
      {#each current.pending ?? [] as title}
        <li class="pending">
          <span class="mark" aria-label={t.steps.pending}><span class="dot"></span></span>
          <span class="title">{title}</span>
        </li>
      {/each}
    </ul>
  {/if}
{/snippet}

<ScrollPage>
  {#snippet header()}
  <PageHeader title={result ? (result.ok ? result.title : t.failedTitle) : t.installing}>
      <!-- Only once it's over: there's no leaving a run halfway. -->
      {#snippet crumb()}{#if done}<Button onclick={() => leave(ongame)}>← {ti.back}</Button>{/if}{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <Stepper steps={[...ti.steps]} current={done ? 3 : 2} />
    <ToolSplit stack>
      {#snippet main()}
        {#if result}
          {@const r = result}
          {#if r.ok}
            <!-- One box for the outcome: the title, anything the run said, and
                 everything left for the player to do, the game settings to check included. -->
            <section class="ready">
              <h3><span class="badge" aria-hidden="true">✓</span>{r.title}</h3>
              {#each r.lines as line}<p>{line}</p>{/each}
              {#if r.next.length || todo.length}
                <p class="mute">{t.next}</p>
                <ul>
                  {#each r.next as step}<li>{step}</li>{/each}
                  {#each todo as s}<li>{s.follow_up}</li>{/each}
                </ul>
              {/if}
            </section>
          {:else}
            <Card title={t.failedTitle}>
              <p class="fail">{r.title}</p>
              {#each r.lines as line}<p>{line}</p>{/each}
            </Card>
          {/if}
          {#if current?.steps.length}<Card title={t.changed}>{@render stepRows()}</Card>{/if}
          {#if r.log}<p class="mute">{t.log}: <code>{r.log}</code></p>{/if}
        {:else}
          <Card title={t.installingCard}>
            <p class="mute">{t.working}</p>
            <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round((snap ? progress(snap) : 0) * 100)}>
              <div class="fill" style:width="{(snap ? progress(snap) : 0) * 100}%"></div>
            </div>
            {@render stepRows()}
          </Card>
        {/if}

        {#if snap && snap.notes.length}
          <Card title={t.notes}><ul>{#each snap.notes as n}<li>{n}</li>{/each}</ul></Card>
        {/if}

      {/snippet}
      {#snippet side()}
        {#if current}
          <Card title={t.logTitle}>
            <ul class="log">
              {#each current.steps as step, i}
                {#each step.details as d}
                  <li class={states[i] === "warned" ? "warned" : ""}>{d}</li>
                {/each}
              {/each}
            </ul>
          </Card>
        {/if}
      {/snippet}
    </ToolSplit>
  </div>
</ScrollPage>


{#if snap?.question}
  <QuestionDialog question={snap.question} onanswer={answer} />
{/if}

{#if blocked && !done}
  <Notice>
    <p>{t.closeBlocked}</p>
    <Button onclick={() => (blocked = false)}>{t.keepWaiting}</Button>
    <Button onclick={() => quitNow()}>{t.quitAnyway}</Button>
  </Notice>
{/if}


<style>
  /* Tight at the bottom and under the step bar, so the finished summary fits the pop-up without scrolling. */
  .page { padding: 24px 28px 16px; }
  .page > :global(ol) { margin-bottom: 16px; }
  .fail { color: var(--red); }
  .bar { height: 6px; margin: 14px 0 0; border-radius: 3px; background: var(--panel2); overflow: hidden; }
  .fill { height: 100%; background: var(--brass); transition: width 0.3s; }
  .steps, .log { padding: 0; list-style: none; }
  .steps { margin: 14px 0 0; }
  .steps > li { display: grid; grid-template-columns: 22px 1fr; gap: 0 8px; padding: 12px 0; border-top: 1px solid var(--line); }
  .detail { grid-column: 2; font-size: var(--fs-small); }
  .mark { text-align: center; font-weight: 700; }
  .done .mark { color: var(--teal); }
  .warned .mark { color: var(--brass); }
  .pending { color: var(--mute); }
  .dot { display: inline-block; width: 6px; height: 6px; border-radius: 50%; background: var(--line); vertical-align: middle; }
  .spin { display: inline-block; width: 12px; height: 12px; border: 2px solid var(--line); border-top-color: var(--brass); border-radius: 50%; animation: spin 0.9s linear infinite; }
  @keyframes spin { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .spin { animation: none; } }
  .log { display: grid; gap: 4px; font: var(--fs-small) / 1.6 var(--mono); }
  .log .warned { color: var(--brass); }
  .ready { padding: 18px 20px; border: 1px solid var(--teal-line); border-radius: var(--r-card); background: var(--teal-bg); }
  .ready h3 { display: flex; align-items: center; gap: 10px; margin-bottom: 8px; font-size: var(--fs-head); font-weight: 600; }
  .badge { display: inline-grid; place-items: center; width: 24px; height: 24px; border-radius: 50%; background: var(--teal); color: var(--bg); font-size: 14px; }
  .ready ul { margin-top: 6px; }
  .ready li { margin: 6px 0; }
  ul:not(.steps):not(.log) { padding-left: 20px; }
</style>
