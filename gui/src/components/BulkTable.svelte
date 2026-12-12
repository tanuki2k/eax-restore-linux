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
    add: (n: number) => string;
    /** Present when the table sets each game on or off with a switch, as the sound log does, and the switches wait for this button. */
    apply?: (n: number) => string;
    /** Leave every game unticked when the list opens, so the player chooses which to change. */
    startEmpty?: boolean;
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
      deleteAll: (size: string) => string;
      dialog: LogDialogText;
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
    holdLaunchers,
    releaseLaunchers,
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
  import { search } from "../lib/search";
  import { bulkList, run as tr } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Toggle from "./ui/Toggle.svelte";
  import Pill from "./ui/Pill.svelte";
  import Segmented from "./ui/Segmented.svelte";
  import Notice from "./ui/Notice.svelte";
  import TextLink from "./ui/TextLink.svelte";
  import ListHead from "./ui/ListHead.svelte";
  import ListToolbar from "./ui/ListToolbar.svelte";
  import RowList from "./ui/RowList.svelte";
  import SortButton from "./ui/SortButton.svelte";
  import ToolFooter from "./ui/ToolFooter.svelte";
  import ToolSplit from "./ui/ToolSplit.svelte";
  import Card from "./ui/Card.svelte";
  import QuestionDialog from "./QuestionDialog.svelte";
  import LogDeleteDialog, { type LogDialogText } from "./LogDeleteDialog.svelte";

  let {
    cards,
    text: t,
    load: survey,
    queue,
    side,
    ontray,
  }: {
    cards: GameCard[];
    text: BulkText;
    load: () => Promise<BulkRow[]>;
    queue: (key: string, action: "add" | "remove", level?: "basic" | "full") => Promise<void>;
    /** Extra cards beside the table. */
    side?: Snippet;
    /** Hands the page the action bar to draw in its footer, outside the scrolling part, or null when there are no games. Without it the bar sits under the table. */
    ontray?: (tray: Snippet | null) => void;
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
  // Present from the start, so the bar doesn't appear once the games load.
  $effect(() => {
    if (!ontray) return;
    ontray(bar);
    return () => ontray(null);
  });
  let query = $state("");
  let filter = $state("all");
  let sort: "game" | "state" = $state("game");
  let descending = $state(false);
  /** The log delete waiting in its confirmation dialog: the games, and the size going. */
  let confirming: { lines: Line[]; bytes: number } | null = $state(null);

  const switches = $derived(!!t.apply);
  const addOnly = $derived(switches && !!t.keep);
  const rank = (l: Line) => (l.row.state === "lack" ? 0 : l.row.state === "blocked" ? 1 : 2);
  // Ascending puts the games that need the tool first. Ties fall back to the name so the order is stable.
  const shown = $derived(
    search(rows, query, (l) => l.card.name)
      .filter((l) => filter === "all" || (l.row.state === "have") === (filter === "have"))
      .sort((a, b) => (sort === "state" ? (rank(a) - rank(b)) * (descending ? -1 : 1) : 0) || a.card.name.localeCompare(b.card.name) * (sort === "game" && descending ? -1 : 1)),
  );
  function sortBy(key: "game" | "state") {
    descending = sort === key ? !descending : false;
    sort = key;
  }
  // A pick that no longer shows doesn't count.
  const chosen = $derived(shown.filter((r) => picked.has(r.row.key)));
  const isOn = (r: Line) => want[r.row.key] ?? r.row.state === "have";
  const levelOf = (r: Line): "basic" | "full" => picks[r.row.key] ?? r.row.level ?? "basic";
  const levelChanged = (r: Line) => r.row.state === "have" && isOn(r) && !!r.row.levels && levelOf(r) !== (r.row.level ?? "basic");
  const isChanged = (r: Line) => r.row.state !== "blocked" && (isOn(r) !== (r.row.state === "have") || levelChanged(r));
  const flipped = $derived(shown.filter(isChanged));
  const logBytes = $derived(rows.reduce((n, r) => n + (r.row.logBytes ?? 0), 0));
  const lackers = $derived(shown.filter((r) => r.row.state === "lack"));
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
        });
      picked = t.startEmpty ? new Set() : lacking(rows);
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
    for (const r of shown) if (r.row.state === "lack") want[r.row.key] = true;
  }

  const needing = $derived(lacking(shown));
  function pickAll(on: boolean) {
    const next = new Set(picked);
    for (const k of needing) on ? next.add(k) : next.delete(k);
    picked = next;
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
    await holdLaunchers();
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
      await releaseLaunchers();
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

  const detail = (l: Line) => (l.row.state === "blocked" && l.row.why ? t.blockedHint[l.row.why] : [where(l.card), l.row.engine].filter(Boolean).join(" · "));
  const nextLine = (l: Line) => (l.row.state === "lack" ? [l.row.next ?? (switches ? undefined : t.willDo.lack), l.row.tag].filter(Boolean).join(", ") : "");
  // One grid for the header and every row, so the columns line up whichever tool this is.
  const cols = $derived([switches ? null : "16px", "34px", "minmax(160px, 1fr)", t.levels ? "118px" : null, "150px", switches ? "76px" : null].filter(Boolean).join(" "));

  const where = (c: GameCard) => c.via ?? (c.store ? storeLabel(c.store) : null);
</script>

{#if error}<p class="error" role="alert">{error}</p>{/if}

{#snippet mainCol()}
  <ListToolbar
    bind:query
    bind:filter
    choices={[
      { id: "all", text: bulkList.filterAll },
      { id: "lack", text: t.states.lack },
      { id: "have", text: t.states.have },
    ]}
    search={bulkList.search}
    filterLabel={bulkList.filterLabel}
    refreshLabel={bulkList.refresh}
    onrefresh={load}
    refreshDisabled={loading || guard.sending}
  >
    <ListHead {cols}>
      {#if !switches}
        <input type="checkbox" aria-label={t.selectAll} disabled={guard.sending || !needing.size}
          checked={needing.size > 0 && [...needing].every((k) => picked.has(k))} onchange={(e) => pickAll(e.currentTarget.checked)} />
      {/if}
      <span></span>
      <SortButton active={sort === "game"} {descending} label={bulkList.sortBy(t.game)} onclick={() => sortBy("game")}>{t.game}</SortButton>
      {#if t.levels}<span>{t.levels.label}</span>{/if}
      <SortButton right active={sort === "state"} {descending} label={bulkList.sortBy(t.now)} onclick={() => sortBy("state")}>{t.now}</SortButton>
      {#if switches}<span></span>{/if}
    </ListHead>
  </ListToolbar>
  <RowList {cols}>
    {#each shown as line (line.row.key)}
      {@const { row, card } = line}
      {@const p = progress[row.key]}
      {@const art = card.icon ?? card.art}
      {@const [tone, label] = chip(line, p)}
      <li>
        {#if !switches}
          <input type="checkbox" aria-label={card.name} checked={picked.has(row.key)}
            disabled={row.state === "blocked" || row.state === "have" || guard.sending} onchange={(e) => tick(row.key, e.currentTarget.checked)} />
        {/if}
        {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart" aria-hidden="true">{card.name.trim().charAt(0).toUpperCase()}</span>{/if}
        <div class="game">
          <b>{card.name}</b>
          <small>{detail(line)}</small>
          {#if nextLine(line)}<small>{nextLine(line)}</small>{/if}
          {#if t.logs && (row.logBytes ?? 0) > 0}
            <small class="logs">
              <span>{t.logs.size(formatBytes(row.logBytes ?? 0))}</span>
              <TextLink disabled={guard.sending} onclick={() => (confirming = { lines: [line], bytes: row.logBytes ?? 0 })}>{t.logs.deleteOne}</TextLink>
            </small>
          {/if}
        </div>
        {#if t.levels}
          <!-- A cell of its own, empty when there's no choice, so the pill and switch line up from row to row. -->
          <div class="levels">
            {#if row.levels && isOn(line)}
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
        {#if switches}
          <div class="act">
            {#if addOnly}
              {#if row.state === "lack"}<Button disabled={guard.sending} onclick={() => go([{ line, action: "add" }])}>{t.addOne}</Button>{/if}
            {:else}
              <Toggle checked={isOn(line)} label={card.name} disabled={row.state === "blocked" || guard.sending} onchange={() => flip(line)} />
            {/if}
          </div>
        {/if}
      </li>
      {#if p?.state === "failed"}
        <li class="span why">
          {#each p.lines as text}<p>{text}</p>{/each}
          {#if p.log}<p class="mute">{tr.log}: <code>{p.log}</code></p>{/if}
        </li>
      {/if}
    {:else}
      <li class="span mute none">{loading ? t.loading : rows.length ? bulkList.noMatch : t.none}</li>
    {/each}
  </RowList>
  {#if !ontray}{@render bar()}{/if}
  {#if note}<p class="mute note" role="status">{note}</p>{/if}
{/snippet}

{#snippet cardsCol()}
  {#each t.cards ?? [] as c}
    <Card title={c.title}>
      <ul class="tips">
        {#each c.items as item}<li>{item}</li>{/each}
      </ul>
    </Card>
  {/each}
{/snippet}

<ToolSplit main={mainCol} side={side ?? (t.cards ? cardsCol : undefined)} />

{#snippet bar()}
  <ToolFooter>
    <span class="mute">{addOnly ? t.changes?.(lackers.length) : switches ? t.changes?.(flipped.length) : t.selected(chosen.length)}</span>
    <span class="btns">
      {#if switches && t.switchAll}
        <Button disabled={guard.sending} onclick={switchAllOn}>{t.switchAll}</Button>
      {/if}
      {#if t.logs && logBytes > 0}
        <Button disabled={guard.sending} onclick={() => (confirming = { lines: rows.filter((l) => (l.row.logBytes ?? 0) > 0), bytes: logBytes })}>{t.logs.deleteAll(formatBytes(logBytes))}</Button>
      {/if}
      <Button kind="primary" disabled={guard.sending || !work.length} onclick={() => go(work)}>{(t.apply ?? t.add)(work.length)}</Button>
    </span>
  </ToolFooter>
{/snippet}

{#if question}
  <QuestionDialog {question} onanswer={answer} />
{/if}

{#if confirming && t.logs}
  {@const c = confirming}
  <LogDeleteDialog
    text={t.logs.dialog}
    games={c.lines.map((l) => l.card.name)}
    size={formatBytes(c.bytes)}
    onclose={() => (confirming = null)}
    onconfirm={() => {
      confirming = null;
      removeLogs(c.lines);
    }}
  />
{/if}

{#if blocked && guard.sending}
  <Notice>
    <p>{tr.closeBlocked}</p>
    <Button onclick={() => (blocked = false)}>{tr.keepWaiting}</Button>
    <Button onclick={() => quitNow()}>{tr.quitAnyway}</Button>
  </Notice>
{/if}

<style>
  .error { margin-bottom: 10px; color: var(--red); }
  .mute { color: var(--mute); }
  .note { margin-top: 12px; }
  .game { min-width: 0; overflow-wrap: anywhere; }
  b { display: block; font-weight: 500; }
  small { display: block; color: var(--mute); font-size: var(--fs-small); }
  li.why { padding-top: 0; border-top: 0; color: var(--red); overflow-wrap: anywhere; }
  li.none { padding: 18px 14px; }
  .btns { display: flex; flex-wrap: wrap; gap: 8px; }
  /* Fixed cells: the picker comes and goes with the switch, and the pill and switch shouldn't move when it does. */
  .levels { display: flex; justify-content: flex-end; }
  .chip { display: flex; justify-content: flex-end; }
  /* Empty on a game that has the tool, so the pills still line up. */
  .act { display: flex; justify-content: flex-end; }
  .logs { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: baseline; font-variant-numeric: tabular-nums; }
  .bare { margin: 0; padding: 0; border: 0; min-width: 0; }
  .tips { display: grid; gap: 10px; margin: 0; padding: 0 0 0 18px; color: var(--mute); }
  code { font-family: var(--mono); }
</style>
