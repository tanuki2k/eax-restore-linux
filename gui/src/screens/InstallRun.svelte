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
  import { run as t } from "../lib/strings";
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

<section>
  {#if result}
    {@const r = result}
    <h1 class:fail={!r.ok}>{r.ok ? r.title : t.failedTitle}</h1>
    {#if !r.ok}<p>{r.title}</p>{/if}
    {#each r.lines as line}<p>{line}</p>{/each}

    {#if r.next.length}
      <h2>{t.next}</h2>
      <ol>{#each r.next as step}<li>{step}</li>{/each}</ol>
    {/if}
    {#if r.settings.length}
      <h2>{t.settingsFollowUp}</h2>
      <ul>{#each r.settings as s}<li><strong>{s.title}</strong> {s.follow_up}</li>{/each}</ul>
    {/if}
    {#if r.log}<p class="mute">{t.log}: <code>{r.log}</code></p>{/if}
  {:else}
    <h1>{t.installing}</h1>
    <p class="mute">{t.working}</p>
    <div class="bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round((snap ? progress(snap) : 0) * 100)}>
      <div class="fill" style:width="{(snap ? progress(snap) : 0) * 100}%"></div>
    </div>
  {/if}

  {#if snap}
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
    {#if snap.notes.length}
      <h2>{t.notes}</h2>
      <ul>{#each snap.notes as n}<li>{n}</li>{/each}</ul>
    {/if}
  {/if}

  {#if done}
    <div class="actions">
      <button class="primary" onclick={() => leave(ondone)}>{t.backToLibrary}</button>
      <button onclick={() => leave(ongame)}>{t.backToGame}</button>
      {#if onuninstall}<button onclick={() => leave(onuninstall)}>{t.uninstall}</button>{/if}
      <OpenFolder key={card.key} />
    </div>
  {/if}
</section>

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
  section { padding: 22px 28px 40px; max-width: 760px; }
  h1 { font-size: 22px; margin-bottom: 8px; }
  h1.fail { color: var(--red); }
  h2 { margin: 20px 0 8px; font-size: 13px; font-weight: 600; color: var(--mute); }
  .mute { color: var(--mute); }
  .bar { height: 6px; margin: 14px 0; border-radius: 3px; background: var(--panel2); overflow: hidden; }
  .fill { height: 100%; background: var(--brass); transition: width 0.3s; }
  .steps, .details { padding: 0; list-style: none; }
  .steps { display: grid; gap: 6px; margin-top: 14px; }
  .steps > li { display: grid; grid-template-columns: 22px 1fr; gap: 0 8px; }
  .details { grid-column: 2; font-size: 12.5px; }
  .mark { text-align: center; font-weight: 700; }
  .done .mark { color: var(--teal); }
  .warned .mark { color: var(--brass); }
  ol, ul:not(.steps):not(.details) { padding-left: 20px; }
  .actions { display: flex; gap: 10px; margin-top: 24px; }
  button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); cursor: pointer; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
  .notice { position: fixed; right: 20px; bottom: 20px; display: flex; flex-wrap: wrap; gap: 8px; max-width: 380px; padding: 14px; border: 1px solid #5a4a22; border-radius: 10px; background: #231d0e; }
  .notice p { flex-basis: 100%; }
</style>
