<script lang="ts">
  import { onMount } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import {
    answerQuestion,
    closeInstall,
    directMusicSurvey,
    dismissRun,
    onCloseBlocked,
    onRunUpdate,
    queueDirectMusic,
    quitNow,
    startRun,
    type Answer,
    type GameCard,
    type RunSnapshot,
  } from "../lib/api";
  import { storeLabel } from "../lib/format";
  import { guard } from "../lib/guard.svelte";
  import { musicRows, needing, type MusicRow } from "../lib/music";
  import { musicText as t, run as tr } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import QuestionDialog from "./QuestionDialog.svelte";

  let { cards }: { cards: GameCard[] } = $props();

  type Result = NonNullable<RunSnapshot["result"]>;
  type Progress = { state: "waiting" | "running" } | { state: "failed"; lines: string[]; log: string | null };

  let rows: MusicRow[] = $state([]);
  let parts: string[] = $state([]);
  let picked: Set<string> = $state(new Set());
  let progress: Record<string, Progress> = $state({});
  let loading = $state(true);
  let error: string | null = $state(null);
  let question: RunSnapshot["question"] = $state(null);
  let blocked = $state(false);

  const chosen = $derived(rows.filter((r) => picked.has(r.game.key)));

  async function load() {
    loading = true;
    error = null;
    try {
      const found = await directMusicSurvey();
      rows = musicRows(found.games, cards);
      parts = found.parts;
      picked = needing(rows);
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  onMount(() => {
    void load();
    let off: (() => void) | undefined;
    void onCloseBlocked(() => (blocked = true)).then((f) => (off = f));
    return () => off?.();
  });

  function tick(key: string, on: boolean) {
    const next = new Set(picked);
    if (on) next.add(key);
    else next.delete(key);
    picked = next;
  }

  /** Starts the lined-up job and waits for how it went. */
  async function runToEnd(key: string): Promise<Result> {
    let finish: (r: Result) => void;
    const done = new Promise<Result>((resolve) => (finish = resolve));
    // Listening before the start, so a job that ends at once isn't missed.
    const off = await onRunUpdate((s) => {
      if (s.key !== key) return;
      question = s.question;
      if (s.result) finish(s.result);
    });
    try {
      await startRun(key);
      return await done;
    } finally {
      off();
    }
  }

  /** One run per game, so each has its own log and a failure doesn't stop the rest. */
  async function add() {
    const todo = chosen.map((r) => r.game.key);
    guard.sending = true;
    progress = Object.fromEntries(todo.map((key) => [key, { state: "waiting" }]));
    try {
      for (const key of todo) {
        progress[key] = { state: "running" };
        try {
          await queueDirectMusic(key);
          const r = await runToEnd(key);
          if (r.ok) delete progress[key];
          else progress[key] = { state: "failed", lines: r.lines, log: r.log };
          await dismissRun();
          await closeInstall(key);
        } catch (e) {
          progress[key] = { state: "failed", lines: [String(e)], log: null };
        }
      }
    } finally {
      // Whatever happened, or the whole app stays locked.
      guard.sending = false;
      blocked = false;
    }
    await load();
  }

  async function answer(a: Answer) {
    question = null;
    try {
      await answerQuestion(a);
    } catch {
      // The question may have just answered itself; the next snapshot shows it.
    }
  }

  const where = (c: GameCard) => c.via ?? (c.store ? storeLabel(c.store) : null);
</script>

<p class="lead">{t.lead}</p>
{#if error}<p class="error" role="alert">{error}</p>{/if}

<div class="cols">
  <div class="col">
    <Card>
      {#if loading && !rows.length}
        <p class="mute">{t.loading}</p>
      {:else if !rows.length}
        <p>{t.none}</p>
      {:else}
        <table>
          <thead>
            <tr><th></th><th>{t.game}</th><th>{t.now}</th><th>{t.willAdd}</th></tr>
          </thead>
          <tbody>
            {#each rows as { game, card } (game.key)}
              {@const p = progress[game.key]}
              {@const art = card.icon ?? card.art}
              <tr>
                <td class="tick">
                  <input
                    type="checkbox"
                    aria-label={card.name}
                    checked={picked.has(game.key)}
                    disabled={game.state !== "missing" || guard.sending}
                    onchange={(e) => tick(game.key, e.currentTarget.checked)}
                  />
                </td>
                <td>
                  <div class="game">
                    {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart"></span>{/if}
                    <div>
                      <b>{card.name}</b>
                      <small>{[where(card), game.engine].filter(Boolean).join(" · ")}</small>
                    </div>
                  </div>
                </td>
                <td>
                  {#if p}
                    <span class="state" class:bad={p.state === "failed"}>
                      {p.state === "waiting" ? t.waiting : p.state === "running" ? t.installing : t.failed}
                    </span>
                  {:else}
                    <span class="state" class:good={game.state === "installed"} class:bad={game.state !== "installed"}>{t.state[game.state]}</span>
                    {#if game.state === "no_prefix"}<small>{t.launchFirst}</small>{/if}
                  {/if}
                </td>
                <td class="mute">
                  {#if game.state === "installed"}
                    {t.nothing}
                  {:else if game.state === "missing"}
                    {t.parts(game.parts)}
                    {#if game.dsound}<span class="tag">{t.addsDsound}</span>{/if}
                  {/if}
                </td>
              </tr>
              {#if p?.state === "failed"}
                <tr class="why">
                  <td></td>
                  <td colspan="3">
                    {#each p.lines as line}<p>{line}</p>{/each}
                    {#if p.log}<p class="mute">{tr.log}: <code>{p.log}</code></p>{/if}
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      {/if}
    </Card>

    {#if rows.length}
      <div class="bar">
        <span class="mute">{t.selected(chosen.length)}</span>
        <Button disabled={loading || guard.sending} onclick={load}>{t.checkAgain}</Button>
        <Button disabled={guard.sending} onclick={() => (picked = needing(rows))}>{t.selectAll}</Button>
        <Button kind="primary" disabled={guard.sending || !chosen.length} onclick={add}>{t.add(chosen.length)}</Button>
      </div>
    {/if}
  </div>

  {#if parts.length}
    <div class="col">
      <Card title={t.whatTitle}>
        <p class="mute">{t.what}</p>
        <ul class="parts">
          {#each parts as part}<li class:extra={part === "dsound"}>{part}</li>{/each}
        </ul>
        <p class="mute">{t.dsound}</p>
      </Card>
      <p class="callout"><b>{t.keptTitle}</b> {t.kept}</p>
    </div>
  {/if}
</div>

{#if question}
  <QuestionDialog {question} onanswer={answer} />
{/if}

{#if blocked && guard.sending}
  <div class="notice" role="alert">
    <p>{tr.closeBlocked}</p>
    <Button onclick={() => (blocked = false)}>{tr.keepWaiting}</Button>
    <Button onclick={() => quitNow()}>{tr.quitAnyway}</Button>
  </div>
{/if}

<style>
  .lead { max-width: 72ch; margin-bottom: 18px; color: var(--mute); }
  .error { margin-bottom: 10px; color: var(--red); }
  .mute { color: var(--mute); }
  .cols { display: flex; flex-wrap: wrap; gap: 22px; align-items: flex-start; }
  .col { display: grid; flex: 1 1 520px; grid-template-columns: minmax(0, 1fr); gap: 18px; min-width: 0; }
  .col + .col { flex: 1 1 300px; max-width: 360px; }
  table { width: 100%; border-collapse: collapse; text-align: left; }
  th { padding: 0 10px 10px; color: var(--mute); font-size: var(--fs-small); font-weight: 500; }
  td { padding: 12px 10px; border-top: 1px solid var(--line); vertical-align: middle; }
  .tick { width: 36px; }
  input { accent-color: var(--brass); }
  .why td { padding-top: 0; border-top: 0; color: var(--red); overflow-wrap: anywhere; }
  .game { display: flex; gap: 12px; align-items: center; }
  .game img, .noart { flex: none; width: 38px; height: 38px; border-radius: 7px; object-fit: cover; background: var(--panel2); }
  b { display: block; font-weight: 500; }
  small { display: block; color: var(--mute); font-size: var(--fs-small); }
  .state::before { content: ""; display: inline-block; width: 8px; height: 8px; margin-right: 7px; border-radius: 50%; background: var(--mute); }
  .good::before { background: var(--teal); }
  .bad { color: var(--warn); }
  .bad::before { background: var(--warn); }
  .tag { margin-left: 6px; padding: 1px 9px; border: 1px solid var(--line); border-radius: 99px; font-size: 12px; white-space: nowrap; }
  .bar { display: flex; flex-wrap: wrap; gap: 12px; align-items: center; padding: 14px 18px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .bar span { margin-right: auto; }
  .parts { display: grid; grid-template-columns: 1fr 1fr; gap: 5px 14px; margin: 10px 0 14px; padding: 0; list-style: none; color: var(--mute); font: var(--fs-small) var(--mono); }
  .extra { color: var(--brass); }
  .callout { padding: 12px 14px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel2); color: var(--mute); font-size: var(--fs-small); }
  .callout b { display: inline; color: var(--text); }
  code { font-family: var(--mono); }
  .notice { position: fixed; right: 20px; bottom: 20px; display: flex; flex-wrap: wrap; gap: 8px; max-width: 380px; padding: 14px; border: 1px solid var(--brass-line); border-radius: 10px; background: var(--brass-bg); }
  .notice p { flex-basis: 100%; }
</style>
