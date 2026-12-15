<script lang="ts">
  import type { Snippet } from "svelte";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { fade } from "svelte/transition";
  import {
    answerQuestion,
    closeInstall,
    dismissRun,
    holdLaunchers,
    releaseLaunchers,
    onRunUpdate,
    openInstall,
    reviewUninstall,
    startRun,
    type Answer,
    type GameCard,
    type RunSnapshot,
  } from "../lib/api";
  import { guard } from "../lib/guard.svelte";
  import { search } from "../lib/search";
  import { bulkList, library, manageText as t, prefixText, uninstall as tu } from "../lib/strings";
  import type { InstalledGame } from "../lib/tools";
  import Select from "./ui/Select.svelte";
  import PrefixDialog from "./PrefixDialog.svelte";
  import QuestionDialog from "./QuestionDialog.svelte";
  import Button from "./ui/Button.svelte";
  import Card from "./ui/Card.svelte";
  import Pill from "./ui/Pill.svelte";
  import Banner from "./ui/Banner.svelte";
  import ListHead from "./ui/ListHead.svelte";
  import ListToolbar from "./ui/ListToolbar.svelte";
  import RowList from "./ui/RowList.svelte";
  import SortButton from "./ui/SortButton.svelte";
  import ToolFooter from "./ui/ToolFooter.svelte";
  import ToolSplit from "./ui/ToolSplit.svelte";

  let {
    games,
    onremove,
    onreload,
    ontray,
  }: {
    games: InstalledGame[];
    onremove: (card: GameCard) => void;
    onreload: () => Promise<void>;
    /** Hands the page the bottom toolbar to draw in its footer, outside the scrolling part, or null when nothing is ticked. */
    ontray: (tray: Snippet | null) => void;
  } = $props();

  const cols = "16px 34px minmax(120px, 1fr) 72px 114px 100px";
  let query = $state("");
  let filter = $state("all");
  let launcher = $state("");
  let deleting: GameCard | null = $state(null);
  let deleted: string | null = $state(null);

  let picked: Set<string> = $state(new Set());
  let confirming = $state(false);
  let progress: Record<string, "waiting" | "running" | "failed"> = $state({});
  let question: RunSnapshot["question"] = $state(null);

  const has = (g: InstalledGame) => g.card.status === "enabled";
  const launchers = $derived([...new Set(games.map((g) => g.card.via).filter((l): l is string => !!l))].sort());
  const found = $derived(search(games.filter((g) => !launcher || g.card.via === launcher), query, (g) => `${g.card.name} ${g.card.via ?? ""}`));
  let sort: "game" | "launcher" | "eax" = $state("game");
  let descending = $state(false);
  // Ascending puts the games with EAX first. Ties fall back to the name so the order is stable.
  const shown = $derived(
    found
      .filter((g) => filter === "all" || (filter === "installed") === has(g))
      .sort((a, b) => {
        const dir = descending ? -1 : 1;
        const name = a.card.name.localeCompare(b.card.name);
        const launcher = (a.card.via ?? "").localeCompare(b.card.via ?? "");
        if (sort === "eax") return (Number(has(b)) - Number(has(a))) * dir || name || launcher;
        if (sort === "launcher") return launcher * dir || name;
        return name * dir || launcher;
      }),
  );
  function sortBy(key: "game" | "launcher" | "eax") {
    descending = sort === key ? !descending : false;
    sort = key;
  }
  // The fade is the one motion here and it answers the delete, so it still goes when reduced motion is asked for, only instantly.
  const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function announce(message: string) {
    deleted = message;
    clearTimeout(timer);
    timer = setTimeout(() => (deleted = null), 8000);
  }
  $effect(() => () => clearTimeout(timer));

  // A pick that no longer shows, or no longer has EAX, doesn't count.
  // Changing the picks cancels a confirmation that was about the old ones.
  $effect(() => { void picked; confirming = false; });
  const chosen = $derived(shown.filter((g) => has(g) && picked.has(g.card.key)));
  const withEax = $derived(shown.filter(has));
  function tick(key: string, on: boolean) {
    const next = new Set(picked);
    if (on) next.add(key);
    else next.delete(key);
    picked = next;
  }

  /** Starts the lined-up uninstall and waits for how it went. */
  async function runToEnd(key: string): Promise<NonNullable<RunSnapshot["result"]>> {
    let finish: (r: NonNullable<RunSnapshot["result"]>) => void;
    const done = new Promise<NonNullable<RunSnapshot["result"]>>((resolve) => (finish = resolve));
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

  /** One run per game, so a failure doesn't stop the rest. Each takes the uninstall's default choices, as the single Uninstall page opens with. */
  async function uninstallPicked() {
    const list = chosen;
    confirming = false;
    guard.sending = true;
    progress = Object.fromEntries(list.map((g) => [g.card.key, "waiting"]));
    let ok = 0;
    await holdLaunchers();
    try {
      for (const g of list) {
        const key = g.card.key;
        progress[key] = "running";
        try {
          await openInstall(key);
          await reviewUninstall(key);
          const r = await runToEnd(key);
          await dismissRun();
          await closeInstall(key);
          if (r.ok) {
            ok++;
            delete progress[key];
          } else progress[key] = "failed";
        } catch {
          progress[key] = "failed";
        }
      }
    } finally {
      // Whatever happened, or the whole app stays locked.
      await releaseLaunchers();
      guard.sending = false;
      question = null;
    }
    picked = new Set(list.filter((g) => progress[g.card.key] === "failed").map((g) => g.card.key));
    const bad = picked.size;
    announce(bad ? t.someFailed(ok, bad) : t.allDone(ok));
    await onreload();
  }

  $effect(() => {
    ontray(tray);
    return () => ontray(null);
  });

  async function answer(a: Answer) {
    question = null;
    try {
      await answerQuestion(a);
    } catch {
      // The question may have just answered itself; the next snapshot shows it.
    }
  }
</script>

{#snippet mainCol()}
  <ListToolbar
    bind:query
    bind:filter
    choices={[
      { id: "all", text: t.filterAll },
      { id: "installed", text: t.filterInstalled },
      { id: "none", text: t.filterNone },
    ]}
    search={t.search}
    filterLabel={t.filterLabel}
    refreshLabel={bulkList.refresh}
    onrefresh={onreload}
    refreshDisabled={guard.sending}
  >
    {#snippet more()}
      <Select value={launcher} label={t.colLauncher} onchange={(v) => (launcher = v)} choices={[{ id: "", text: library.anyLauncher }, ...launchers.map((l) => ({ id: l, text: l }))]} />
    {/snippet}
    {#snippet banner()}
      {#if deleted}
        <div class="done" transition:fade={{ duration: still ? 0 : 180 }}>
          <Banner tone="good" inline>
            <span>{deleted}</span>
            <button type="button" class="quiet" onclick={() => (deleted = null)}>{t.dismiss}</button>
          </Banner>
        </div>
      {/if}
    {/snippet}
    <ListHead {cols}>
      <input type="checkbox" aria-label={t.selectAll} disabled={guard.sending || !withEax.length}
        checked={withEax.length > 0 && withEax.every((g) => picked.has(g.card.key))}
        onchange={(e) => { const on = e.currentTarget.checked; const next = new Set(picked); for (const g of withEax) on ? next.add(g.card.key) : next.delete(g.card.key); picked = next; }} />
      <span></span>
      <SortButton active={sort === "game"} {descending} label={t.sortBy(t.colGame)} onclick={() => sortBy("game")}>{t.colGame}</SortButton>
      <SortButton active={sort === "launcher"} {descending} label={t.sortBy(t.colLauncher)} onclick={() => sortBy("launcher")}>{t.colLauncher}</SortButton>
      <SortButton right active={sort === "eax"} {descending} label={t.sortBy(t.colEax)} onclick={() => sortBy("eax")}>{t.colEax}</SortButton>
      <span></span>
    </ListHead>
  </ListToolbar>
  <RowList {cols}>
    {#each shown as g (g.card.key)}
      {@const art = g.card.icon ?? g.card.art}
      {@const p = progress[g.card.key]}
      <li>
        <input type="checkbox" aria-label={t.pick(g.card.name)} disabled={!has(g) || guard.sending}
          checked={has(g) && picked.has(g.card.key)} onchange={(e) => tick(g.card.key, e.currentTarget.checked)} />
        {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart" aria-hidden="true">{g.card.name.trim().charAt(0).toUpperCase()}</span>{/if}
        <span class="name">{g.card.name}</span>
        <span class="launcher">{g.card.via ?? ""}</span>
        <span class="chip">{#if p || has(g)}<Pill tone={p ? (p === "failed" ? "bad" : "warn") : "good"}>{p ? t[p === "failed" ? "failed" : p === "waiting" ? "waiting" : "working"] : t.installed}</Pill>{/if}</span>
        <span class="act">
          {#if has(g)}<Button disabled={guard.sending} title={t.uninstallHint(g.card.name)} onclick={() => onremove(g.card)}>{tu.go}</Button>{/if}
          <button type="button" class="quiet danger" disabled={guard.sending} title={t.prefixHint(g.card.name)} onclick={() => (deleting = g.card)}>{prefixText.button}</button>
        </span>
      </li>
    {:else}
      <li class="span mute">{t.noMatch}</li>
    {/each}
  </RowList>
{/snippet}

{#snippet cardsCol()}
  {#each t.cards as c}
    <Card title={c.title}>
      <ul class="tips">
        {#each c.items as item}<li>{item}</li>{/each}
      </ul>
    </Card>
  {/each}
{/snippet}

{#if games.length === 0}
  <p class="mute">{t.none}</p>
{:else}
  <ToolSplit main={mainCol} side={cardsCol} />
{/if}

{#snippet tray()}
  <ToolFooter>
    {#if confirming}
      <span>{t.confirm(chosen.length)}</span>
      <span class="btns"><Button onclick={() => (confirming = false)}>{t.cancel}</Button><Button kind="primary" onclick={uninstallPicked}>{t.confirmGo}</Button></span>
    {:else}
      <span>{t.selected(chosen.length)}</span>
      <Button disabled={guard.sending || !chosen.length} onclick={() => (confirming = true)}>{t.uninstallSelected(chosen.length)}</Button>
    {/if}
  </ToolFooter>
{/snippet}

{#if question}<QuestionDialog {question} onanswer={answer} />{/if}

{#if deleting}
  <PrefixDialog
    card={deleting}
    onclose={() => (deleting = null)}
    ondeleted={() => {
      if (deleting) announce(prefixText.done(deleting.name));
      deleting = null;
    }}
  />
{/if}

<style>
  .tips { display: grid; gap: 10px; margin: 0; padding: 0 0 0 18px; color: var(--mute); }
  .btns { display: flex; gap: 8px; }
  .done { margin-top: 12px; }
  /* Fixed cells so the pills, Uninstall buttons and prefix buttons line up down the page whichever games have EAX. */
  .name { min-width: 0; overflow-wrap: anywhere; }
  .launcher { color: var(--mute); font-size: var(--fs-small); }
  .chip { display: flex; justify-content: flex-end; }
  /* Stacked: side by side the two buttons pushed Delete prefix off the narrow table. */
  .act { display: flex; flex-direction: column; align-items: flex-end; gap: 4px; }
  .mute { color: var(--mute); font-size: var(--fs-small); }
  /* A plain text button: Delete prefix is the destructive one, so it stays quiet until it's pointed at. */
  .quiet { padding: 6px 8px; border: 0; border-radius: var(--r-btn); background: none; color: var(--mute); font: inherit; font-size: var(--fs-medium); cursor: pointer; white-space: nowrap; }
  .quiet:hover, .quiet:focus-visible { color: var(--text); background: var(--panel2); }
  .danger:hover, .danger:focus-visible { color: var(--red); background: var(--red-bg); }
</style>
