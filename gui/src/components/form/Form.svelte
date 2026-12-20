<script lang="ts">
  import { tick as settle } from "svelte";
  import GeneralTab from "./GeneralTab.svelte";
  import EaxTab from "./EaxTab.svelte";
  import StoresTab from "./StoresTab.svelte";
  import PatchesTab from "./PatchesTab.svelte";
  import CompatTab from "./CompatTab.svelte";
  import OpenalTab from "./OpenalTab.svelte";
  import GameTab from "./GameTab.svelte";
  import Tabs from "../ui/Tabs.svelte";
  import type { IconName } from "../../lib/icons";
  import type { Schema } from "../../lib/api";
  import type { FormCtx, Question } from "../../lib/form/ctx";
  import { parseProblem, pathKey, problemLine, prune, sectionOf, type Path, type Section } from "../../lib/form/paths";
  const ICON: Record<Section, IconName> = { general: "general", eax: "speaker", stores: "store", patches: "patch", compat: "shield", openal: "wave", game: "settings" };
  import { SECTIONS, tabCount, type StoreTab } from "../../lib/form/layout";
  import { unsavedFields } from "../../lib/form/marks";
  import { editorText } from "../../lib/strings";
  import "./form.css";

  let {
    game,
    saved,
    schema,
    problems,
    checking,
    showProblems = $bindable(),
    top,
    move,
    onask,
    onchange,
    onstore,
  }: {
    game: Record<string, unknown>;
    saved: Record<string, unknown>;
    schema: Schema;
    problems: string[];
    checking: boolean;
    showProblems: boolean;
    /** How far down the pinned header reaches, so the tabs pin under it. */
    top: number;
    move?: { label: string; disabled: boolean; why: string; run: () => void };
    onask: (q: Question) => void;
    /** Called when the Stores tab moves to a store, so the preview beside the form can follow. */
    onstore?: (k: "steam" | "gog" | "non_store") => void;
    onchange: () => void;
  } = $props();

  const t = editorText.form;
  let section: Section = $state("general");
  let store: StoreTab = $state("steam");
  // Open on a store the game has.
  // svelte-ignore state_referenced_locally
  if (!(game.stores as Record<string, unknown> | undefined)?.steam && (game.stores as Record<string, unknown> | undefined)?.gog) store = "gog";
  // svelte-ignore state_referenced_locally
  if (!(game.stores as Record<string, unknown> | undefined)?.steam && !(game.stores as Record<string, unknown> | undefined)?.gog && (game.stores as Record<string, unknown> | undefined)?.non_store) store = "non_store";
  $effect(() => {
    onstore?.(store);
  });
  // Settings are mounted the first time they're opened and then kept, with whatever is half typed in them.
  let seenGame = $state(false);
  $effect(() => {
    if (section === "game") seenGame = true;
  });

  // Bumped on every change so what is marked as edited recomputes; the game is edited in place.
  let tick = $state(0);
  const edited = $derived.by(() => {
    void tick;
    return new Set(unsavedFields(game, saved).map(sectionOf));
  });
  const marked = $derived(new Set(problems.map((p) => sectionOf(parseProblem(p).path))));

  function changed() {
    tick++;
    onchange();
  }


  /** Switches to the problem's tab, opens what's folded around it, then scrolls to it, flashes it and focuses it. */
  async function jump(problem: string) {
    const { path } = parseProblem(problem);
    section = sectionOf(path);
    revealPath = path;
    showProblems = false;
    await settle();
    await settle();
    // The exact field if it's there, else the nearest thing around it (a missing block shows its parent).
    const all = [...document.querySelectorAll<HTMLElement>("[data-path]")].filter((e) => e.offsetParent !== null);
    for (let n = path.length; n >= 0; n--) {
      const want = pathKey(path.slice(0, n));
      const el = all.find((e) => e.getAttribute("data-path") === want);
      if (!el) continue;
      el.scrollIntoView({ block: "center", behavior: "smooth" });
      el.classList.add("flash");
      setTimeout(() => el.classList.remove("flash"), 1400);
      el.querySelector<HTMLElement>("input, textarea, button")?.focus({ preventScroll: true });
      break;
    }
    revealPath = null;
  }
  let revealPath: Path | null = $state(null);
  const errors = $derived.by(() => {
    const out: Record<string, string> = {};
    for (const p of problems) {
      const { path, message } = parseProblem(p);
      const k = pathKey(path);
      out[k] = out[k] ? `${out[k]} ${message}` : message;
    }
    return out;
  });
  const fctx: FormCtx = {
    get root() { return schema; },
    get game() { return game; },
    get saved() { return saved; },
    get errors() { return errors; },
    get reveal() { return revealPath; },
    boxed: false,
    change: changed,
    ask: (q) => onask(q),
  };
  // Game settings outlines a whole field; the other tabs outline the input.
  const boxed: FormCtx = Object.create(fctx, { boxed: { value: true } });
</script>

<div class="form" style:--top="{top}px">
  <div class="tabbar">
    <Tabs tabs={SECTIONS.map((k) => ({ id: k, label: t.sections[k], icon: ICON[k], count: tabCount(game, k), edited: edited.has(k), problem: marked.has(k) }))} active={section} onchange={(id) => (section = id as Section)} />
  </div>

  {#if showProblems}
    <div class="problems" class:none={problems.length === 0}>
      {#if problems.length === 0}
        {checking ? t.checking : t.problemsNone}
      {:else}
        <strong>{t.problemsCount(problems.length)}</strong>
        <ul>{#each problems as p}<li><button type="button" onclick={() => jump(p)}>{problemLine(p)}</button></li>{/each}</ul>
      {/if}
    </div>
  {/if}

  <div class="body">
      {#if section === "general"}
        <GeneralTab ctx={fctx} {move} />
      {:else if section === "eax"}
        <EaxTab ctx={fctx} />
      {:else if section === "stores"}
        <StoresTab ctx={fctx} bind:store />
      {:else if section === "patches"}
        <PatchesTab ctx={fctx} />
      {:else if section === "compat"}
        <CompatTab ctx={fctx} />
      {:else if section === "openal"}
        <OpenalTab ctx={fctx} />
      {/if}
      {#if seenGame || section === "game"}
        <div hidden={section !== "game"}><GameTab ctx={boxed} /></div>
      {/if}
  </div>
</div>

<style>
  .form { display: flex; flex: 1; flex-direction: column; min-width: 0; }
  .tabbar { position: sticky; top: var(--top); z-index: 15; padding: 0 28px; background: var(--bg); }
  .body { min-width: 0; padding: 0 28px 32px; }
  .problems { margin: 14px 28px 0; padding: 14px 16px; border: 1px solid var(--red-line); border-radius: var(--r-card); background: var(--red-bg); font-size: var(--fs-medium); }
  .problems.none { color: var(--mute); }
  .problems ul { display: grid; gap: 6px; margin-top: 8px; padding: 0; list-style: none; }
  .problems button { padding: 0; border: 0; background: none; color: var(--red); font: inherit; line-height: 1.4; text-align: left; cursor: pointer; overflow-wrap: anywhere; }
  :global(.flash) { animation: flash 1.4s ease-out; }
  @keyframes flash { from { background: color-mix(in srgb, var(--red) 28%, transparent); } to { background: transparent; } }
  @container page (max-width: 640px) {
    .tabbar, .body { padding-left: 16px; padding-right: 16px; }
    .problems { margin-left: 16px; margin-right: 16px; }
  }
</style>
