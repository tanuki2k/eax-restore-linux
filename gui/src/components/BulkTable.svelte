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
    /** The sound log's level while it's on. */
    level?: "basic" | "full" | null;
    /** The level can be chosen. */
    levels?: boolean;
    /** What the game's log files take up. */
    logBytes?: number;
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
    /** Present when the table sets each game on or off with a switch, as the sound log does, and the switches wait for this button. */
    apply?: (n: number) => string;
    /** The tool can only be added, never taken out, so a game has a button to add it, not a switch. */
    keep?: boolean;
    /** The button on a game that lacks the tool, when it can only be added. */
    addOne?: string;
    /** A bar button that switches on every game that lacks the tool, for a switch list that goes both ways. */
    switchAll?: string;
    /** How many switches have been flipped. */
    changes?: (n: number) => string;
    /** Side cards of things to know. */
    cards?: readonly { title: string; items: readonly string[] }[];
    /** The pill on a game that has been flipped: what applying will do to it. */
    will?: { on: string; off: string; level?: (level: string) => string };
    /** The choice of log level, shown on a game whose switch is on. */
    levels?: { label: string; basic: string; full: string };
    /** Deleting the log files a table's tool leaves behind. */
    logs?: {
      size: (size: string) => string;
      deleteOne: string;
      confirmOne: (size: string) => string;
      confirmAll: (size: string) => string;
      confirm: string;
      cancel: string;
      deleteAll: (size: string) => string;
      done: (files: number, size: string) => string;
      nothing: string;
      failed: (n: number) => string;
    };
  }
</script>

<script lang="ts">
  import { onMount, type Snippet } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import {
    answerQuestion,
    closeInstall,
    deleteLogs,
    type LogsDeleted,
    dismissRun,
    onCloseBlocked,
    onRunUpdate,
    quitNow,
    startRun,
    type Answer,
    type GameCard,
    type RunSnapshot,
  } from "../lib/api";
  import { formatBytes, storeLabel } from "../lib/format";
  import { guard } from "../lib/guard.svelte";
  import { run as tr } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Toggle from "./ui/Toggle.svelte";
  import Pill from "./ui/Pill.svelte";
  import Segmented from "./ui/Segmented.svelte";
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
    queue: (key: string, action: "add" | "remove", level?: "basic" | "full") => Promise<void>;
    /** Extra cards beside the table. */
    side?: Snippet;
  } = $props();

  type Result = NonNullable<RunSnapshot["result"]>;
  type Progress = { state: "waiting" | "running" } | { state: "failed"; lines: string[]; log: string | null };
  type Line = { row: BulkRow; card: GameCard };
  type Item = { line: Line; action: "add" | "remove"; level?: "basic" | "full" };

  let rows: Line[] = $state([]);
  let picked: Set<string> = $state(new Set());
  let progress: Record<string, Progress> = $state({});
  let loading = $state(true);
  let error: string | null = $state(null);
  let question: RunSnapshot["question"] = $state(null);
  let blocked = $state(false);
  /** In switch mode: the setting each flipped game will get. A game not here stays as it is. */
  let want: Record<string, boolean> = $state({});
  /** The level picked for a game; a game not here keeps the one it has, or the basic one. */
  let picks: Record<string, "basic" | "full"> = $state({});
  let note: string | null = $state(null);
  /** The log delete waiting for a second click: a game's key, or "all". */
  let confirming: string | null = $state(null);

  const switches = $derived(!!t.apply);
  const addOnly = $derived(switches && !!t.keep);
  const chosen = $derived(rows.filter((r) => picked.has(r.row.key)));
  const isOn = (r: Line) => want[r.row.key] ?? r.row.state === "have";
  const levelOf = (r: Line): "basic" | "full" => picks[r.row.key] ?? r.row.level ?? "basic";
  const levelChanged = (r: Line) => r.row.state === "have" && isOn(r) && !!r.row.levels && levelOf(r) !== (r.row.level ?? "basic");
  const isChanged = (r: Line) => r.row.state !== "blocked" && (isOn(r) !== (r.row.state === "have") || levelChanged(r));
  const flipped = $derived(rows.filter(isChanged));
  const logBytes = $derived(rows.reduce((n, r) => n + (r.row.logBytes ?? 0), 0));
  const lackers = $derived(rows.filter((r) => r.row.state === "lack"));
  const work = $derived<Item[]>(
    addOnly
      ? lackers.map((line) => ({ line, action: "add" }))
      : switches
      ? flipped.map((line) => ({ line, action: isOn(line) ? "add" : "remove", level: isOn(line) ? levelOf(line) : undefined }))
      : chosen.filter((r) => r.row.state === "lack").map((line) => ({ line, action: "add" })),
  );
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
      want = {};
      picks = {};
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

  function flip(r: Line) {
    want[r.row.key] = !isOn(r);
  }

  function switchAllOn() {
    for (const r of rows) if (r.row.state === "lack") want[r.row.key] = true;
  }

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
  async function go(items: Item[]) {
    const todo = items.map((i) => i.line.row.key);
    const actions = new Map(items.map((i) => [i.line.row.key, i]));
    guard.sending = true;
    progress = Object.fromEntries(todo.map((key) => [key, { state: "waiting" }]));
    try {
      for (const key of todo) {
        progress[key] = { state: "running" };
        try {
          const item = actions.get(key);
          await queue(key, item?.action ?? "add", item?.level);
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

  /** Updates the log sizes without touching the switches the player has flipped. */
  async function refreshSizes() {
    const found = await survey();
    for (const l of rows) l.row.logBytes = found.find((f) => f.key === l.row.key)?.logBytes ?? 0;
  }

  async function removeLogs(list: Line[]) {
    if (!t.logs) return;
    note = null;
    confirming = null;
    try {
      const r: LogsDeleted = await deleteLogs(list.map((l) => l.row.key));
      note = r.files === 0 ? t.logs.nothing : t.logs.done(r.files, formatBytes(r.bytes));
      if (r.failed) note += ` ${t.logs.failed(r.failed)}`;
      await refreshSizes();
    } catch (e) {
      error = String(e);
    }
  }

  async function answer(a: Answer) {
    question = null;
    try {
      await answerQuestion(a);
    } catch {
      // The question may have just answered itself; the next snapshot shows it.
    }
  }

  type Tone = "neutral" | "good" | "warn" | "bad" | "none";
  /** The pill at the end of a game's row in switch mode. */
  function chip(l: Line, p: Progress | undefined): [Tone, string] {
    if (p) return p.state === "failed" ? ["bad", t.failed] : ["warn", p.state === "waiting" ? t.waiting : t.working];
    if (l.row.state === "blocked") return ["none", l.row.why ? t.blocked[l.row.why] : ""];
    if (levelChanged(l) && isOn(l)) return ["warn", t.will?.level?.(t.levels?.[levelOf(l)] ?? "") ?? ""];
    if (isOn(l) !== (l.row.state === "have")) return ["warn", isOn(l) ? (t.will?.on ?? "") : (t.will?.off ?? "")];
    return l.row.state === "have" ? ["good", t.states.have] : ["neutral", t.states.lack];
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
        {#if switches}
          <ul class="list">
            {#each rows as line (line.row.key)}
              {@const { row, card } = line}
              {@const p = progress[row.key]}
              {@const art = card.icon ?? card.art}
              {@const [tone, label] = chip(line, p)}
              <li>
                <div class="game">
                  {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart"></span>{/if}
                  <div>
                    <b>{card.name}</b>
                    <small>{row.state === "blocked" && row.why ? t.blockedHint[row.why] : [where(card), row.engine].filter(Boolean).join(" · ")}</small>
                    {#if row.state === "lack" && (row.next || row.tag)}
                      <small>{[row.next, row.tag].filter(Boolean).join(", ")}</small>
                    {/if}
                    {#if t.logs && (row.logBytes ?? 0) > 0}
                      <small class="logs">
                        {#if confirming === row.key}
                          <span>{t.logs.confirmOne(formatBytes(row.logBytes ?? 0))}</span>
                          <button type="button" class="link bad" disabled={guard.sending} onclick={() => removeLogs([line])}>{t.logs.confirm}</button>
                          <button type="button" class="link" onclick={() => (confirming = null)}>{t.logs.cancel}</button>
                        {:else}
                          <span>{t.logs.size(formatBytes(row.logBytes ?? 0))}</span>
                          <button type="button" class="link" disabled={guard.sending} onclick={() => (confirming = row.key)}>{t.logs.deleteOne}</button>
                        {/if}
                      </small>
                    {/if}
                  </div>
                </div>
                <div class="ctl">
                  {#if t.levels}
                  <!-- A cell of its own, empty when there's no choice, so the pill and switch line up from row to row. -->
                  <div class="levels">
                    {#if t.levels && row.levels && isOn(line)}
                    <fieldset class="bare" disabled={guard.sending}>
                      <Segmented
                        compact
                        label={`${t.levels.label}: ${card.name}`}
                        value={levelOf(line)}
                        options={[
                          { id: "basic", label: t.levels.basic },
                          { id: "full", label: t.levels.full },
                        ]}
                        onchange={(id) => (picks[row.key] = id === "full" ? "full" : "basic")}
                      />
                    </fieldset>
                    {/if}
                  </div>
                  {/if}
                  <div class="chip"><Pill {tone}>{label}</Pill></div>
                  {#if addOnly}
                    <div class="act">
                      {#if row.state === "lack"}
                        <Button disabled={guard.sending} onclick={() => go([{ line, action: "add" }])}>{t.addOne}</Button>
                      {/if}
                    </div>
                  {:else}
                    <Toggle checked={isOn(line)} label={card.name} disabled={row.state === "blocked" || guard.sending} onchange={() => flip(line)} />
                  {/if}
                </div>
              </li>
              {#if p?.state === "failed"}
                <li class="why">
                  <div>
                    {#each p.lines as text}<p>{text}</p>{/each}
                    {#if p.log}<p class="mute">{tr.log}: <code>{p.log}</code></p>{/if}
                  </div>
                </li>
              {/if}
            {/each}
          </ul>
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
                  {#if switches}
                    <Toggle checked={isOn({ row, card })} label={card.name} disabled={row.state === "blocked" || guard.sending} onchange={() => flip({ row, card })} />
                  {:else}
                    <input
                      type="checkbox"
                      aria-label={card.name}
                      checked={picked.has(row.key)}
                      disabled={row.state === "blocked" || row.state === "have" || guard.sending}
                      onchange={(e) => tick(row.key, e.currentTarget.checked)}
                    />
                  {/if}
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
                  {#if row.state === "blocked"}
                    <!-- Nothing can happen to it. -->
                  {:else if switches}
                    {#if isOn({ row, card }) !== (row.state === "have")}{isOn({ row, card }) ? t.willDo.lack : t.willDo.have}{/if}
                  {:else}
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
      {/if}
    </Card>

    {#if rows.length}
      <div class="bar">
        <span class="mute">{addOnly ? t.changes?.(lackers.length) : switches ? t.changes?.(flipped.length) : t.selected(chosen.length)}</span>
        <Button disabled={loading || guard.sending} onclick={load}>{t.checkAgain}</Button>
        {#if !switches}
          <Button disabled={guard.sending} onclick={() => (picked = lacking(rows))}>{t.selectAll}</Button>
        {:else if t.switchAll}
          <Button disabled={guard.sending} onclick={switchAllOn}>{t.switchAll}</Button>
        {/if}
        {#if t.logs && logBytes > 0}
          {#if confirming === "all"}
            <span class="ask">
              {t.logs.confirmAll(formatBytes(logBytes))}
              <Button kind="danger" disabled={guard.sending} onclick={() => removeLogs(rows)}>{t.logs.confirm}</Button>
              <Button onclick={() => (confirming = null)}>{t.logs.cancel}</Button>
            </span>
          {:else}
            <Button disabled={guard.sending} onclick={() => (confirming = "all")}>{t.logs.deleteAll(formatBytes(logBytes))}</Button>
          {/if}
        {/if}
        <Button kind="primary" disabled={guard.sending || !work.length} onclick={() => go(work)}>{(t.apply ?? t.add)(work.length)}</Button>
      </div>
      {#if note}<p class="mute" role="status">{note}</p>{/if}
    {/if}
  </div>

  {#if side}
    <div class="col">{@render side()}</div>
  {:else if t.cards}
    <div class="col">
      {#each t.cards as c}
        <Card title={c.title}>
          <ul class="tips">
            {#each c.items as item}<li>{item}</li>{/each}
          </ul>
        </Card>
      {/each}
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
  .list { margin: 0; padding: 0; list-style: none; }
  .list li { display: flex; flex-wrap: wrap; gap: 8px 16px; align-items: center; justify-content: space-between; padding: 12px 0; border-top: 1px solid var(--line); }
  .list li:first-child { border-top: 0; padding-top: 0; }
  .list li:last-child { padding-bottom: 0; }
  .list .why { display: block; padding-top: 0; border-top: 0; color: var(--red); overflow-wrap: anywhere; }
  .list .game { flex: 1 1 260px; min-width: 0; }
  .ctl { display: flex; gap: 12px; align-items: center; margin-left: auto; }
  /* Fixed cells: the picker comes and goes with the switch, and the pill and switch shouldn't move when it does. */
  .levels { display: flex; justify-content: flex-end; min-width: 118px; }
  .chip { display: flex; justify-content: flex-end; min-width: 150px; }
  /* Empty on a game that has the tool, so the pills still line up. */
  .act { display: flex; justify-content: flex-end; min-width: 76px; }
  .logs { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: baseline; font-variant-numeric: tabular-nums; }
  .ask { display: inline-flex; flex-wrap: wrap; gap: 8px 10px; align-items: center; margin-right: auto; }
  .bare { margin: 0; padding: 0; border: 0; min-width: 0; }
  .link { padding: 0; border: 0; background: none; color: var(--brass); font: inherit; text-decoration: underline; cursor: pointer; }
  .link:disabled { opacity: 0.5; cursor: default; }
  .link.bad { color: var(--red); }
  .link:hover:not(:disabled) { text-decoration-thickness: 2px; }
  .tips { display: grid; gap: 10px; margin: 0; padding: 0 0 0 18px; color: var(--mute); }
  code { font-family: var(--mono); }
  .notice { position: fixed; right: 20px; bottom: 20px; display: flex; flex-wrap: wrap; gap: 8px; max-width: 380px; padding: 14px; border: 1px solid var(--brass-line); border-radius: 10px; background: var(--brass-bg); }
  .notice p { flex-basis: 100%; }
</style>
