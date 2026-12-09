<script lang="ts">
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
  import Stepper from "../components/ui/Stepper.svelte";
  import OpenFolder from "../components/OpenFolder.svelte";
  import QuestionDialog from "../components/QuestionDialog.svelte";

  let {
    card,
    ondone,
    ongame,
    onuninstall,
  }: { card: GameCard; ondone: () => void; ongame: () => void; onuninstall?: () => void } = $props();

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

<ScrollPage>
  {#snippet header()}
  <PageHeader title={result ? (result.ok ? result.title : t.failedTitle) : t.installing}>
      <!-- Only once it's over: there's no leaving a run halfway. -->
      {#snippet crumb()}{#if done}<Button onclick={() => leave(ongame)}>← {ti.back}</Button>{/if}{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    <Stepper steps={[...ti.steps]} current={done ? 3 : 2} />
    <div class="cols">
      <div class="col">
        {#if result}
          {@const r = result}
          <Card title={r.ok ? r.title : t.failedTitle}>
            {#if !r.ok}<p class="fail">{r.title}</p>{/if}
            {#each r.lines as line}<p>{line}</p>{/each}
          </Card>
          {#if r.next.length}
            <Card title={t.next}><ol>{#each r.next as step}<li>{step}</li>{/each}</ol></Card>
          {/if}
          {#if r.settings.length}
            <Card title={t.settingsFollowUp}>
              <ul>{#each r.settings as s}<li><strong>{s.title}</strong> {s.follow_up}</li>{/each}</ul>
            </Card>
          {/if}
          {#if r.log}<p class="mute">{t.log}: <code>{r.log}</code></p>{/if}
        {:else}
          <Card title={t.installing}>
            <p class="mute">{t.working}</p>
            <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round((snap ? progress(snap) : 0) * 100)}>
              <div class="fill" style:width="{(snap ? progress(snap) : 0) * 100}%"></div>
            </div>
          </Card>
        {/if}

        {#if snap && snap.notes.length}
          <Card title={t.notes}><ul>{#each snap.notes as n}<li>{n}</li>{/each}</ul></Card>
        {/if}

        {#if done}
          <div class="actions">
            <Button kind="primary" onclick={() => leave(ondone)}>{t.backToLibrary}</Button>
            {#if onuninstall}<Button onclick={() => leave(onuninstall)}>{t.uninstall}</Button>{/if}
            <OpenFolder key={card.key} />
          </div>
        {/if}
      </div>

      <div class="col">
        {#if snap}
          <Card title={ti.steps[2]}>
            <ul class="steps">
              {#each snap.steps as step, i}
                <li class={states[i]}>
                  <span class="mark" aria-label={t.steps[states[i]]}>{states[i] === "done" ? "✓" : states[i] === "warned" ? "!" : "…"}</span>
                  <span>{step.title}</span>
                  {#if step.details.length}
                    <ul class="details">{#each step.details as d}<li class="mute">{d}</li>{/each}</ul>
                  {/if}
                </li>
              {/each}
            </ul>
          </Card>
        {/if}
      </div>
    </div>
  </div>
</ScrollPage>


{#if snap?.question}
  <QuestionDialog question={snap.question} onanswer={answer} />
{/if}

{#if blocked && !done}
  <div class="notice" role="alert">
    <p>{t.closeBlocked}</p>
    <button onclick={() => (blocked = false)}>{t.keepWaiting}</button>
    <button onclick={() => quitNow()}>{t.quitAnyway}</button>
  </div>
{/if}


<style>
  .page { padding: 24px 28px 40px; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 330px; gap: 22px; align-items: start; }
  .col { display: grid; gap: 18px; align-content: start; }
  .mute { color: var(--mute); }
  .fail { color: var(--red); }
  .bar { height: 6px; margin: 14px 0 0; border-radius: 3px; background: var(--panel2); overflow: hidden; }
  .fill { height: 100%; background: var(--brass); transition: width 0.3s; }
  .steps, .details { padding: 0; list-style: none; }
  .steps { display: grid; gap: 8px; font: var(--fs-small) / 1.7 var(--mono); }
  .steps > li { display: grid; grid-template-columns: 22px 1fr; gap: 0 8px; }
  .details { grid-column: 2; }
  .mark { text-align: center; font-weight: 700; }
  .done .mark { color: var(--teal); }
  .warned .mark { color: var(--brass); }
  ol, ul:not(.steps):not(.details) { padding-left: 20px; }
  .actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; }
  .notice { position: fixed; right: 20px; bottom: 20px; display: flex; flex-wrap: wrap; gap: 8px; max-width: 380px; padding: 14px; border: 1px solid var(--brass-line); border-radius: 10px; background: var(--brass-bg); }
  .notice p { flex-basis: 100%; }
  .notice button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); cursor: pointer; }
</style>
