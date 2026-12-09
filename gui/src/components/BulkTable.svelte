<script lang="ts" module>
  /** One game in a table. `have` is the tool already in place, `lack` is a game it can go into. */
  export interface BulkRow {
    key: string;
    state: "have" | "lack" | "blocked";
    /** For a blocked game: what comes first. */
    why?: "no_prefix" | "no_launcher" | null;
    /** The audio fix the game takes, shown under its name. */
    engine?: string;
    /** Replaces the default "what happens next" cell. */
    next?: string;
    tag?: string;
  }

  export interface BulkText {
    lead: string;
    loading: string;
    none: string;
    game: string;
    now: string;
    next: string;
    states: { have: string; lack: string };
    blocked: { no_prefix: string; no_launcher: string };
    blockedHint: { no_prefix: string; no_launcher: string };
    /** The "what happens next" cell for a game in each state. */
    willDo: { have: string; lack: string };
    waiting: string;
    working: string;
    failed: string;
    selected: (n: number) => string;
    selectAll: string;
    checkAgain: string;
    add: (n: number) => string;
    /** Present when the table can also undo, as the sound log can. */
    remove?: (n: number) => string;
  }
</script>

<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import {
    answerQuestion,
    closeInstall,
    dismissRun,
    onCloseBlocked,
    onRunUpdate,
    quitNow,
    startRun,
    type Answer,
    type GameCard,
    type RunSnapshot,
  } from "../lib/api";
  import { storeLabel } from "../lib/format";
  import { guard } from "../lib/guard.svelte";
  import { run as tr } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import QuestionDialog from "./QuestionDialog.svelte";

  let {
    cards,
    text: t,
    load: survey,
    queue,
    side,
  }: {
    cards: GameCard[];
    text: BulkText;
    load: () => Promise<BulkRow[]>;
    queue: (key: string, action: "add" | "remove") => Promise<void>;
    /** Extra cards beside the table. */
    side?: Snippet;
  } = $props();

  type Result = NonNullable<RunSnapshot["result"]>;
  type Progress = { state: "waiting" | "running" } | { state: "failed"; lines: string[]; log: string | null };
  type Line = { row: BulkRow; card: GameCard };

  let rows: Line[] = $state([]);
  let picked: Set<string> = $state(new Set());
  let progress: Record<string, Progress> = $state({});
  let loading = $state(true);
  let error: string | null = $state(null);
  let question: RunSnapshot["question"] = $state(null);
  let blocked = $state(false);

  const canUndo = $derived(!!t.remove);
  const chosen = $derived(rows.filter((r) => picked.has(r.row.key)));
  const toAdd = $derived(chosen.filter((r) => r.row.state === "lack"));
  const toRemove = $derived(chosen.filter((r) => r.row.state === "have"));
  const lacking = (list: Line[]) => new Set(list.filter((r) => r.row.state === "lack").map((r) => r.row.key));

  async function load() {
    loading = true;
    error = null;
    try {
      const found = await survey();
      rows = found
        .flatMap((row) => {
          const card = cards.find((c) => c.key === row.key);
          return card ? [{ row, card }] : [];
        })
        .sort((a, b) => a.card.name.localeCompare(b.card.name));
      picked = lacking(rows);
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
  async function go(list: Line[], action: "add" | "remove") {
    const todo = list.map((r) => r.row.key);
    guard.sending = true;
    progress = Object.fromEntries(todo.map((key) => [key, { state: "waiting" }]));
    try {
      for (const key of todo) {
        progress[key] = { state: "running" };
        try {
          await queue(key, action);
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
            <tr><th></th><th>{t.game}</th><th>{t.now}</th><th>{t.next}</th></tr>
          </thead>
          <tbody>
            {#each rows as { row, card } (row.key)}
              {@const p = progress[row.key]}
              {@const art = card.icon ?? card.art}
              <tr>
                <td class="tick">
                  <input
                    type="checkbox"
                    aria-label={card.name}
                    checked={picked.has(row.key)}
                    disabled={row.state === "blocked" || (row.state === "have" && !canUndo) || guard.sending}
                    onchange={(e) => tick(row.key, e.currentTarget.checked)}
                  />
                </td>
                <td>
                  <div class="game">
                    {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart"></span>{/if}
                    <div>
                      <b>{card.name}</b>
                      <small>{[where(card), row.engine].filter(Boolean).join(" · ")}</small>
                    </div>
                  </div>
                </td>
                <td>
                  {#if p}
                    <span class="state" class:bad={p.state === "failed"}>
                      {p.state === "waiting" ? t.waiting : p.state === "running" ? t.working : t.failed}
                    </span>
                  {:else if row.state === "blocked" && row.why}
                    <span class="state bad">{t.blocked[row.why]}</span>
                    <small>{t.blockedHint[row.why]}</small>
                  {:else if row.state !== "blocked"}
                    <span class="state" class:good={row.state === "have"} class:bad={row.state === "lack"}>{t.states[row.state]}</span>
                  {/if}
                </td>
                <td class="mute">
                  {#if row.state !== "blocked"}
                    {row.next ?? t.willDo[row.state]}
                    {#if row.tag}<span class="tag">{row.tag}</span>{/if}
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
        <Button disabled={guard.sending} onclick={() => (picked = lacking(rows))}>{t.selectAll}</Button>
        {#if t.remove}
          <Button disabled={guard.sending || !toRemove.length} onclick={() => go(toRemove, "remove")}>{t.remove(toRemove.length)}</Button>
        {/if}
        <Button kind="primary" disabled={guard.sending || !toAdd.length} onclick={() => go(toAdd, "add")}>{t.add(toAdd.length)}</Button>
      </div>
    {/if}
  </div>

  {#if side}
    <div class="col">{@render side()}</div>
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
  code { font-family: var(--mono); }
  .notice { position: fixed; right: 20px; bottom: 20px; display: flex; flex-wrap: wrap; gap: 8px; max-width: 380px; padding: 14px; border: 1px solid var(--brass-line); border-radius: 10px; background: var(--brass-bg); }
  .notice p { flex-basis: 100%; }
</style>
