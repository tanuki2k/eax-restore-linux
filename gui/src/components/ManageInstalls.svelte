<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { fade } from "svelte/transition";
  import {
    answerQuestion,
    closeInstall,
    dismissRun,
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
  import { manageText as t, prefixText, uninstall as tu } from "../lib/strings";
  import type { InstalledGame } from "../lib/tools";
  import PrefixDialog from "./PrefixDialog.svelte";
  import QuestionDialog from "./QuestionDialog.svelte";
  import Button from "./ui/Button.svelte";
  import Pill from "./ui/Pill.svelte";
  import Select from "./ui/Select.svelte";

  let { games, onremove, onreload }: { games: InstalledGame[]; onremove: (card: GameCard) => void; onreload: () => Promise<void> } = $props();

  type Filter = "all" | "installed" | "none";

  let query = $state("");
  let filter: Filter = $state("all");
  let deleting: GameCard | null = $state(null);
  let deleted: string | null = $state(null);

  let picked: Set<string> = $state(new Set());
  let confirming = $state(false);
  let progress: Record<string, "waiting" | "running" | "failed"> = $state({});
  let question: RunSnapshot["question"] = $state(null);

  const has = (g: InstalledGame) => g.card.status === "enabled";
  const found = $derived(search(games, query, (g) => g.label));
  let sort: "game" | "eax" = $state("game");
  let descending = $state(false);
  // Ascending puts the games with EAX first. Ties fall back to the name so the order is stable.
  const shown = $derived(
    found
      .filter((g) => filter === "all" || (filter === "installed") === has(g))
      .sort((a, b) => (sort === "eax" ? Number(has(b)) - Number(has(a)) : 0) * (descending ? -1 : 1) || a.label.localeCompare(b.label) * (sort === "game" && descending ? -1 : 1)),
  );
  function sortBy(key: "game" | "eax") {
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
      guard.sending = false;
      question = null;
    }
    picked = new Set(list.filter((g) => progress[g.card.key] === "failed").map((g) => g.card.key));
    const bad = picked.size;
    announce(bad ? t.someFailed(ok, bad) : t.allDone(ok));
    await onreload();
  }

  async function answer(a: Answer) {
    question = null;
    try {
      await answerQuestion(a);
    } catch {
      // The question may have just answered itself; the next snapshot shows it.
    }
  }
</script>

{#if games.length === 0}
  <p class="mute">{t.none}</p>
{:else}
  <div class="bar">
    <div class="inner">
      <input type="search" placeholder={t.search} aria-label={t.search} bind:value={query} />
      <Select
        label={t.filterLabel}
        value={filter}
        onchange={(id) => (filter = id as Filter)}
        choices={[
          { id: "all", text: t.filterAll },
          { id: "installed", text: t.filterInstalled },
          { id: "none", text: t.filterNone },
        ]}
      />
    </div>
    {#if deleted}
      <div class="done" role="status" transition:fade={{ duration: still ? 0 : 180 }}>
        <span>{deleted}</span>
        <button type="button" class="quiet" onclick={() => (deleted = null)}>{t.dismiss}</button>
      </div>
    {/if}
    <div class="cols">
      <input class="tick" type="checkbox" aria-label={t.selectAll} disabled={guard.sending || !withEax.length}
        checked={withEax.length > 0 && withEax.every((g) => picked.has(g.card.key))}
        onchange={(e) => { const on = e.currentTarget.checked; const next = new Set(picked); for (const g of withEax) on ? next.add(g.card.key) : next.delete(g.card.key); picked = next; }} />
      <span></span>
      {#each [["game", t.colGame, ""], ["eax", t.colEax, "r"]] as [key, label, cls] (key)}
        <button type="button" class="colbtn {cls}" class:on={sort === key} aria-label={t.sortBy(label)} onclick={() => sortBy(key as "game" | "eax")}>
          {label}{#if sort === key}<span class="dir" aria-hidden="true">{descending ? "▼" : "▲"}</span>{/if}
        </button>
      {/each}
      <span></span>
      <span></span>
    </div>
  </div>
  <ul>
    {#each shown as g (g.card.key)}
      {@const art = g.card.icon ?? g.card.art}
      {@const p = progress[g.card.key]}
      <li>
        <input class="tick" type="checkbox" aria-label={t.pick(g.card.name)} disabled={!has(g) || guard.sending}
          checked={has(g) && picked.has(g.card.key)} onchange={(e) => tick(g.card.key, e.currentTarget.checked)} />
        {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart" aria-hidden="true">{g.card.name.trim().charAt(0).toUpperCase()}</span>{/if}
        <span class="name">{g.label}</span>
        <span class="chip">{#if p || has(g)}<Pill tone={p ? (p === "failed" ? "bad" : "warn") : "good"}>{p ? t[p === "failed" ? "failed" : p === "waiting" ? "waiting" : "working"] : t.installed}</Pill>{/if}</span>
        <span class="act">
          {#if has(g)}<Button disabled={guard.sending} title={t.uninstallHint(g.card.name)} onclick={() => onremove(g.card)}>{tu.go}</Button>{/if}
        </span>
        <button type="button" class="quiet danger" disabled={guard.sending} title={t.prefixHint(g.card.name)} onclick={() => (deleting = g.card)}>{prefixText.button}</button>
      </li>
    {:else}
      <li class="mute">{t.noMatch}</li>
    {/each}
  </ul>
  {#if chosen.length}
    <div class="tray" role="region" aria-label={t.selected(chosen.length)}>
      <div class="inner">
        {#if confirming}
          <span>{t.confirm(chosen.length)}</span>
          <span class="btns"><Button onclick={() => (confirming = false)}>{t.cancel}</Button><Button kind="primary" onclick={uninstallPicked}>{t.confirmGo}</Button></span>
        {:else}
          <span>{t.selected(chosen.length)}</span>
          <Button disabled={guard.sending} onclick={() => (confirming = true)}>{t.uninstallSelected(chosen.length)}</Button>
        {/if}
      </div>
    </div>
  {/if}
{/if}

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
  /* Pinned at the top of the scrolling part. The margins reach the page's padding (24px above, 28px beside) so the bar starts where it pins and
     doesn't slide up when scrolling begins, and the list doesn't show past its edges. */
  .bar { position: sticky; top: 0; z-index: 10; margin: -24px -28px 0; padding: 24px 28px 0; background: var(--bg); }
  /* The same 900px as the list, so the filter ends where the rows do. */
  .inner { display: flex; flex-wrap: wrap; gap: 10px 16px; align-items: center; justify-content: space-between; max-width: 900px; }
  input { flex: 0 1 360px; min-width: 0; }
  /* The same width as the other lists' dropdowns, whatever they show. */
  .inner :global(.rs) { width: 150px; }
  p { margin: 0 0 12px; }
  /* Pinned to the bottom of the scrolling part, with the page's 28px and 24px padding cancelled so it spans the width, as the top bar does. */
  .tray { position: sticky; bottom: 0; z-index: 10; margin: 12px -28px -24px; padding: 12px 28px; border-top: 1px solid var(--line); background: var(--bg); }
  .btns { display: flex; gap: 8px; }
  input[type="checkbox"] { flex: none; width: auto; accent-color: var(--brass); }
  .done { display: flex; margin-top: 12px; gap: 12px; align-items: center; justify-content: space-between; max-width: 900px; padding: 9px 14px; border: 1px solid var(--teal-line); border-radius: var(--r-card); background: var(--teal-bg); }
  /* The header rounds the top, so the list's own top edge is square and the header's bottom border is the list's top. */
  .cols { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; max-width: 900px; margin-top: 12px; padding: 12px 14px; box-sizing: border-box; border: 1px solid var(--line); border-radius: var(--r-card) var(--r-card) 0 0; background: var(--panel); color: var(--mute); font-size: 12.5px; font-weight: 500; }
  .colbtn { display: inline-flex; gap: 5px; align-items: center; padding: 0; border: 0; background: none; color: inherit; font: inherit; text-align: left; cursor: pointer; }
  .colbtn.r { justify-content: flex-end; }
  .colbtn:hover, .colbtn.on { color: var(--text); }
  .dir { font-size: 9px; }
  .cols, ul { --cols: 16px 34px minmax(160px, 1fr) 120px 90px 108px; }
  ul { max-width: 900px; margin: 0; padding: 0; border: 1px solid var(--line); border-top: 0; border-radius: 0 0 var(--r-card) var(--r-card); background: var(--panel); list-style: none; }
  /* Fixed cells so the pills, Uninstall buttons and prefix buttons line up down the page whichever games have EAX. */
  li { display: grid; grid-template-columns: var(--cols); gap: 12px; align-items: center; padding: 8px 14px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  img, .noart { flex: none; width: 34px; height: 34px; border-radius: 7px; object-fit: cover; background: var(--panel2); }
  .noart { display: grid; place-items: center; color: var(--mute); font-weight: 600; }
  .name { min-width: 0; overflow-wrap: anywhere; }
  .chip { display: flex; justify-content: flex-end; min-width: 120px; }
  .act { display: flex; justify-content: flex-end; min-width: 90px; }
  .mute { color: var(--mute); font-size: var(--fs-small); }
  li.mute { grid-column: 1 / -1; }
  /* A plain text button: Delete prefix is the destructive one, so it stays quiet until it's pointed at. */
  .quiet { padding: 6px 8px; border: 0; border-radius: var(--r-btn); background: none; color: var(--mute); font: inherit; font-size: 13.5px; cursor: pointer; white-space: nowrap; }
  .quiet:hover, .quiet:focus-visible { color: var(--text); background: var(--panel2); }
  .danger:hover, .danger:focus-visible { color: var(--red); background: var(--red-bg); }
</style>
