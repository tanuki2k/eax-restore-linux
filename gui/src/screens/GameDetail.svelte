<script lang="ts" module>
  import type { GameDetail as Detail } from "../lib/api";
  // Details already read this run, so a game opened a second time has its page at once.
  // The checks are never kept: the point of them is how the PC is now.
  const seen = new Map<string, Detail>();
</script>

<script lang="ts">
  import Card from "../components/ui/Card.svelte";
  import { onMount } from "svelte";
  import {
    checkAgain,
    gameStatus,
    getGame,
    openFolder,
    openInstall,
    openSource,
    queueUpdateBuilds,
    setChoice,
    setFavourite,
    setSoundLog,
    setTick,
    startRun,
    type GameCard,
    type GameDetail,
    type GameStatus,
    type Setup,
  } from "../lib/api";
  import { detail as t, extras, install as ti, library, prefixText, tools, uninstall as tu } from "../lib/strings";
  import { storeLabel } from "../lib/format";
  import { checksLink, facts, railRows, statusBox, type RailRow } from "../lib/gamePage";
  import Cover from "../components/Cover.svelte";
  import Rating from "../components/Rating.svelte";
  import SettingList from "../components/SettingList.svelte";
  import PrefixDialog from "../components/PrefixDialog.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Button from "../components/ui/Button.svelte";
  import Tabs from "../components/ui/Tabs.svelte";
  import Select from "../components/ui/Select.svelte";
  import Row from "../components/ui/Row.svelte";
  import Toggle from "../components/ui/Toggle.svelte";

  let {
    card,
    onback,
    onreview,
    onrun,
    onuninstall,
    onfavourite,
    focus = null,
  }: {
    card: GameCard;
    onback: () => void;
    /** Opens the review of what the install will do; `installed` says whether this is a change. */
    onreview: (installed: boolean) => void;
    onrun: () => void;
    onuninstall: () => void;
    /** So the star is still right when the player comes back from setting up. */
    onfavourite: (on: boolean) => void;
    /** The row to scroll to and mark, when a Tools tile sent the player here. */
    focus?: string | null;
  } = $props();

  // svelte-ignore state_referenced_locally
  let game: GameDetail | null = $state(seen.get(card.key) ?? null);
  let status: GameStatus | null = $state(null);
  let setup: Setup | null = $state(null);
  let error: string | null = $state(null);
  let checkError: string | null = $state(null);
  let setupError: string | null = $state(null);
  let openError: string | null = $state(null);
  let checking = $state(false);
  let busy = $state(false);
  // svelte-ignore state_referenced_locally
  let tab = $state(focus ? "restore" : "overview");
  let deletingPrefix = $state(false);
  let prefixDeleted = $state(false);

  // A game that isn't on this PC, or has no EAX to restore, has no install to choose for.
  // svelte-ignore state_referenced_locally
  const session = card.status !== "not_on_pc" && card.rating !== "unsupported" && !card.key.startsWith("folder:");

  async function check(again = false) {
    // A game that isn't on this PC has nothing to look at.
    if (card.status === "not_on_pc") return;
    checking = true;
    try {
      status = await gameStatus(card.key, again);
      checkError = null;
    } catch (e) {
      checkError = String(e);
    } finally {
      checking = false;
    }
  }

  /** Every change to the install's choices comes back as the whole new setup. */
  async function work(job: () => Promise<Setup>) {
    busy = true;
    try {
      setup = await job();
      setupError = null;
    } catch (e) {
      setupError = String(e);
    } finally {
      busy = false;
    }
  }

  async function recheck() {
    await Promise.all([check(true), session ? work(() => (setup ? checkAgain : openInstall)(card.key)) : Promise.resolve()]);
  }

  onMount(async () => {
    void check();
    if (session) void work(() => openInstall(card.key));
    try {
      game = await getGame(card.key);
      seen.set(card.key, game);
    } catch (e) {
      error = String(e);
    }
  });

  // Once the page has its rows, bring the one a Tools tile named into view.
  let focused = false;
  $effect(() => {
    if (!setup || !focus || focused) return;
    focused = true;
    reveal(focus);
  });

  function reveal(row: string) {
    queueMicrotask(() => {
      const el = document.querySelector(`[data-row="${row}"]`);
      el?.scrollIntoView({ block: "center" });
      el?.classList.add("focus");
    });
  }

  function open(row: RailRow) {
    tab = row.tab;
    if (row.kind) reveal(row.kind);
  }

  /** Swaps the DSOAL and OpenAL Soft files for the newest builds. It has no review: nothing else changes. */
  async function updateBuilds() {
    busy = true;
    try {
      await queueUpdateBuilds(card.key);
      await startRun(card.key);
      onrun();
    } catch (e) {
      setupError = String(e);
      busy = false;
    }
  }

  async function attempt(job: () => Promise<void>) {
    openError = null;
    try {
      await job();
    } catch (e) {
      openError = String(e);
    }
  }

  function star() {
    const key = card.favourite_key;
    if (!key) return;
    const on = !card.favourite;
    onfavourite(on);
    void attempt(async () => {
      try {
        await setFavourite(key, on);
      } catch (e) {
        onfavourite(!on);
        throw e;
      }
    });
  }

  const box = $derived(game ? statusBox(card, game, status, checkError) : null);
  const link = $derived.by(() => {
    const s = status as GameStatus | null;
    return s ? checksLink(s.checks) : null;
  });
  const factList = $derived(game?.in_database ? facts(card, game) : []);
  const rail = $derived.by(() => {
    const s = setup as Setup | null;
    return s && !s.gate ? railRows(s) : [];
  });
  const installed = $derived(box?.action === "installed");

  // Settings are only worth listing for a game an install can do something for.
  const offers = $derived(!!game && card.rating !== "unsupported");
  const audioCount = $derived.by(() => {
    const g = game as GameDetail | null;
    if (!g || !offers) return 0;
    return g.audio_settings.length + Number(g.openal.length > 0) + Number(g.eax_unified) + Number(g.directmusic);
  });
  const tabs = $derived.by(() => {
    const g = game as GameDetail | null;
    if (!g) return [];
    const list: { id: string; label: string; count?: number }[] = [{ id: "overview", label: t.tabs.overview }];
    if (session) list.push({ id: "restore", label: t.tabs.restore });
    if (audioCount) list.push({ id: "audio", label: t.tabs.audio, count: audioCount });
    if (offers && g.optional_settings.length) list.push({ id: "optional", label: t.tabs.optional, count: g.optional_settings.length });
    if (g.sources.length) list.push({ id: "sources", label: t.tabs.sources, count: g.sources.length });
    if (status) list.push({ id: "checks", label: t.tabs.checks, count: status.checks.length });
    if (card.status !== "not_on_pc") list.push({ id: "files", label: t.tabs.files });
    return list;
  });
  const active = $derived(tabs.some((x) => x.id === tab) ? tab : (tabs[0]?.id ?? ""));

  // The card knows the store at once; a game that isn't on this PC only learns it with the details.
  const shownStore = $derived((game as GameDetail | null)?.store ?? card.store);

  const delisted = $derived.by(() => {
    const g = game as GameDetail | null;
    return g?.delisted && g.store ? t.delisted(storeLabel(g.store)) : "";
  });

  const mark = { ok: "✓", warn: "!", fail: "✕", unknown: "–" } as const;
</script>

<ScrollPage>
  {#snippet header()}
  <PageHeader>
      {#snippet crumb()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    {#if error}
      <p class="mute" role="alert">{error}</p>
    {:else}
      <div class="cols" class:solo={!session}>
          <!-- The poster and title come from the card at once; the rest fills in when the details arrive. -->
          <div class="panel hero">
            <div class="cover">
              <Cover art={card.art} name={card.name} />
              {#if card.via}<span class="store">{card.via}</span>{/if}
              <span class="rate"><Rating rating={card.rating} bare size={18} /></span>
              <button class="star" class:on={card.favourite} onclick={star} disabled={!card.favourite_key}
                aria-label={card.favourite ? library.unstar : library.star} aria-pressed={card.favourite}>{card.favourite ? "★" : "☆"}</button>
            </div>
            <div class="info">
              <div class="titlerow">
                <h1 title={game?.name ?? card.name}>{game?.name ?? card.name}</h1>
                {#if game?.delisted}<span class="chip">{t.delistedChip}</span>{/if}
              </div>
              {#if !game}
                <p class="mute">{t.loading}</p>
              {:else if !game.in_database}
                <p class="mute">{t.noRecord}</p>
              {:else}
                <dl class="facts">
                  {#each factList as f (f.id)}
                    <div>
                      <dt>{f.label}</dt>
                      <dd class={f.tone ? `tone-${f.tone}` : ""}>{f.value}{#if f.note}<span class="note">({f.note})</span>{/if}</dd>
                    </div>
                  {/each}
                </dl>
              {/if}
            </div>
          </div>

          <div class="a-status">
          {#if box && game}
            <div class="status {box.tone}" class:stepped={box.steps.length > 0}>
              <span class="mark" aria-hidden="true">{box.mark}</span>
              <div class="said">
                <h2>{box.title}</h2>
                {#each box.text as line}<p>{line}</p>{/each}
                {#if box.steps.length}
                  <ol>{#each box.steps as step}<li>{step}</li>{/each}</ol>
                {/if}
                {#if box.extra}
                  <p class="extra"><b>{t.steps}</b></p>
                  <p class="pre">{box.extra}</p>
                {/if}
              </div>
              <div class="acts">
                {#if link && box.tone !== "none"}
                  <button class="linkbtn" onclick={() => (tab = "checks")}>{link.text} ›</button>
                {/if}
                {#if box.recheck}<Button disabled={checking || busy} onclick={recheck}>{ti.checkAgain}</Button>{/if}
              </div>
              {#if installed && status?.update}
                <div class="upd">
                  <span>{t.updateBuilds.text(status.update)}</span>
                  <Button kind="primary" disabled={!session || !setup || checking || busy} onclick={updateBuilds}>{t.updateBuilds.button}</Button>
                </div>
              {/if}
            </div>
          {/if}

          {#if openError}<p class="error" role="alert">{openError}</p>{/if}

          {#if game}
            {@const problem = box?.saysProblem ? "" : game.problem}
            {@const fix = box?.extra || game.rollback ? "" : game.fix}
            {#if problem}
              <div class="issue">
                <h3>{t.knownIssue}</h3>
                <p class="pre">{problem}</p>
                {#if fix}
                  <p class="extra"><b>{t.steps}</b></p>
                  <p class="pre">{fix}</p>
                {/if}
              </div>
            {/if}
          {/if}
          </div>

          {#if game && tabs.length}
            <div class="a-tabs"><Tabs {tabs} {active} onchange={(id) => (tab = id)} /></div>
            <div class="body">
              {#if active === "overview"}
                <Card>
                  <h3>{t.about}</h3>
                  <p class="mute sub">{t.aboutFor(shownStore ? storeLabel(shownStore) : "")}</p>
                  {#if !(game.description || game.store_details || delisted || game.patches || game.notes)}
                    <p class="mute">{t.noNotes(game.name)}</p>
                  {:else}
                    <dl class="kv">
                      {#if game.description}<dt>{t.description}</dt><dd class="pre">{game.description}</dd>{/if}
                      {#if game.store_details || delisted}
                        <dt>{t.storeDetails}</dt>
                        <dd><p class="pre">{game.store_details}</p>{#if game.store_details && delisted}<p class="mute pre">{delisted}</p>{:else if delisted}<p class="pre">{delisted}</p>{/if}</dd>
                      {/if}
                      {#if game.patches}<dt>{t.patches}</dt><dd class="pre">{game.patches}</dd>{/if}
                      {#if game.notes}<dt>{t.notes}</dt><dd class="pre">{game.notes}</dd>{/if}
                    </dl>
                  {/if}
                </Card>
              {:else if active === "restore"}
                {#if setupError && !setup}
                  <p class="error" role="alert">{setupError}</p>
                {:else if !setup}
                  <p class="mute">{t.rail.loading}</p>
                {:else if setup.gate}
                  <Card>
                    {#each setup.gate as line}<p>{line}</p>{/each}
                  </Card>
                {:else}
                  {#each setup.sections as sec}
                    <Card>
                      <h3>{sec.title}</h3>
                      {#each sec.rows as row}
                        <Row dataRow={row.kind} label={row.title + (row.detected ? ` · ${ti.detected}` : "")}>
                          <div class="opt">
                            <Select
                              value={String(row.chosen)}
                              disabled={busy}
                              label={row.title}
                              onchange={(v) => work(() => setChoice(card.key, row.kind, Number(v)))}
                              choices={row.options.map((opt, i) => ({ id: String(i), text: opt.label }))}
                            />
                            <span class="help">{row.options[row.chosen]?.help}</span>
                          </div>
                        </Row>
                      {/each}
                    </Card>
                  {/each}
                  {#if setup.sound_log !== null}
                    <Card>
                      <h3>{extras.soundLog.title}</h3>
                      <div data-row="sound_log">
                        <Row label={extras.soundLog.title} labelFor="sound-log">
                          <div class="opt">
                            <Toggle
                              id="sound-log"
                              checked={setup.sound_log}
                              disabled={busy}
                              label={extras.soundLog.title}
                              onchange={() => work(() => setSoundLog(card.key, !setup?.sound_log))}
                            />
                            <span class="help">{extras.soundLog.about}</span>
                          </div>
                        </Row>
                      </div>
                    </Card>
                  {/if}
                {/if}
              {:else if active === "audio"}
                <Card>
                  <SettingList
                    settings={game.audio_settings}
                    store={game.store ?? ""}
                    live={setup?.settings.filter((s) => s.category === "audio") ?? null}
                    {busy}
                    onset={(title, on) => work(() => setTick(card.key, title, on))}
                  />
                  {#if game.openal.length}
                    <div class="item">
                      <div class="name"><b>{t.openal}</b>{#if !game.openal_verified}<span class="tag">{t.unverified}</span>{/if}</div>
                      {#each game.openal as v}{#if v.help}<p class="mute">{v.help}</p>{/if}{/each}
                      <pre>{game.openal.map((v) => `[${v.section}] ${v.key} = ${v.value}`).join("\n")}</pre>
                    </div>
                  {/if}
                  {#if game.eax_unified}
                    <div class="item"><b>{tools.eaxUnified.title}</b><p class="mute">{tools.eaxUnified.blurb}</p></div>
                  {/if}
                  {#if game.directmusic}
                    <div class="item"><b>{tools.directMusic.title}</b><p class="mute">{tools.directMusic.blurb}</p></div>
                  {/if}
                </Card>
              {:else if active === "optional"}
                <Card>
                  <SettingList
                    settings={game.optional_settings}
                    store={game.store ?? ""}
                    live={setup?.settings.filter((s) => s.category === "optional") ?? null}
                    {busy}
                    onset={(title, on) => work(() => setTick(card.key, title, on))}
                  />
                </Card>
              {:else if active === "sources"}
                <Card>
                  <h3>{t.sources}</h3>
                  {#each game.sources as source, i}
                    <button class="link" title={source.url} onclick={() => attempt(() => openSource(card.key, i))}>{source.title}</button>
                  {/each}
                </Card>
              {:else if active === "checks" && status}
                <Card>
                  <h3>{t.checks.title}</h3>
                  <p class="mute sub">{t.checks.sub}</p>
                  <ul class="checks">
                    {#each status.checks as c}
                      <li class={c.level}>
                        <span class="cmark" aria-label={ti.check[c.level]}>{mark[c.level]}</span>
                        <span class="clabel">{c.label}</span>
                        <span class="cvalue">
                          {#if c.label === "Location"}
                            <button class="link path" title={extras.openFolder} onclick={() => attempt(() => openFolder(card.key))}>{c.value}</button>
                          {:else if c.label === "Prefix" && status.prefix}
                            <button class="link path" title={extras.openFolder} onclick={() => attempt(() => openFolder(card.key, true))}>{c.value}</button>
                          {:else}{c.value}{/if}
                        </span>
                      </li>
                    {/each}
                  </ul>
                  <div class="again"><Button disabled={checking || busy} onclick={recheck}>{ti.checkAgain}</Button></div>
                </Card>
              {:else}
                <Card>
                  <dl class="places">
                    <dt>{t.gameFolder}</dt>
                    <dd>
                      {#if status}<button class="link path" title={extras.openFolder} onclick={() => attempt(() => openFolder(card.key))}>{status.folder}</button>{/if}
                    </dd>
                    <dt>{t.prefix}</dt>
                    <dd>
                      {#if status?.prefix}
                        <button class="link path" onclick={() => attempt(() => openFolder(card.key, true))}>{status.prefix}</button>
                        <div class="reset"><Button kind="danger" onclick={() => (deletingPrefix = true)}>{prefixText.button}</Button></div>
                      {:else if status}
                        <span class="mute">{t.noPrefix}</span>
                      {/if}
                    </dd>
                  </dl>
                  {#if prefixDeleted}<p role="status">{prefixText.done(card.name)}</p>{/if}
                </Card>
              {/if}
            </div>
          {/if}

        {#if session}
          <aside class="rail">
            <Card>
              <h3>{t.rail.title}</h3>
              <p class="mute sub">{t.rail.sub}</p>
              {#if setupError && !setup}
                <p class="error" role="alert">{setupError}</p>
              {:else if !setup}
                <p class="mute">{t.rail.loading}</p>
              {:else}
                {#if setupError}<p class="error" role="alert">{setupError}</p>{/if}
                {#if setup.gate}
                  <p class="mute">{ti.noInstall}</p>
                {:else}
                  <ul class="rows">
                    {#each rail as r}
                      <li>
                        <button class="railrow" onclick={() => open(r)}>
                          <span class="rname">{r.title}</span>
                          <span class="rvalue" class:changed={r.changed}>{r.value}</span>
                          <span class="chev" aria-hidden="true">›</span>
                        </button>
                      </li>
                    {/each}
                  </ul>
                {/if}
                <div class="go">
                  <Button kind="primary" disabled={busy || setup.stopped || !!box?.disabled || (setup.installed && !setup.changed)} onclick={() => onreview(setup?.installed ?? false)}>
                    {setup.installed ? ti.openChange : t.rail.restore}
                  </Button>
                  {#if installed}<Button kind="danger" onclick={onuninstall}>{tu.go}</Button>{/if}
                </div>
                <p class="mute fine">{ti.nothingYet}</p>
              {/if}
            </Card>
          </aside>
        {/if}
      </div>
    {/if}
  </div>
</ScrollPage>

{#if deletingPrefix}
  <PrefixDialog
    {card}
    onclose={() => (deletingPrefix = false)}
    ondeleted={() => {
      deletingPrefix = false;
      prefixDeleted = true;
      void check(true);
    }}
  />
{/if}

<style>
  .page { max-width: 1180px; padding: 24px 28px 40px; }
  /* The columns follow the page's own width, not the window's: the sidebar takes 232px of it. */
  .page { container-type: inline-size; }
  .cols {
    display: grid; grid-template-columns: minmax(0, 1fr) 320px; gap: 14px 16px; align-items: start;
    grid-template-areas: "hero rail" "status rail" "tabs rail" "body rail"; grid-template-rows: auto auto auto 1fr;
  }
  .cols.solo { grid-template-columns: minmax(0, 1fr); grid-template-areas: "hero" "status" "tabs" "body"; grid-template-rows: none; max-width: 980px; }
  .hero { grid-area: hero; }
  .a-status { grid-area: status; display: grid; gap: 14px; min-width: 0; }
  .a-status:empty { display: none; }
  .a-tabs { grid-area: tabs; min-width: 0; }
  .body { grid-area: body; }
  .rail { grid-area: rail; position: sticky; top: 0; }
  .panel { min-width: 0; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  p { margin: 0; }
  .mute { color: var(--mute); }
  .sub { margin: -8px 0 12px; font-size: var(--fs-small); }
  .error { color: var(--red); }
  .pre { max-width: 70ch; white-space: pre-line; overflow-wrap: anywhere; }

  .hero { display: flex; gap: 22px; align-items: flex-start; padding: 16px; }
  .cover { position: relative; flex: none; width: 160px; overflow: hidden; border-radius: var(--r-card); }
  .cover :global(.frame), .cover :global(.fallback) { border-radius: var(--r-card); }
  .store { position: absolute; top: 10px; left: 10px; z-index: 1; display: inline-flex; align-items: center; height: 28px; padding: 0 10px; border-radius: 7px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); color: var(--text); font-size: var(--fs-small); }
  .rate { position: absolute; right: 10px; bottom: 10px; display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: 8px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); }
  .star { position: absolute; top: 10px; right: 10px; width: 28px; height: 28px; padding: 0; border: 0; border-radius: 7px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); color: var(--mute); font-size: 15px; cursor: pointer; opacity: 0; }
  .star.on { color: var(--brass); }
  .star.on, .cover:hover .star, .star:focus-visible { opacity: 1; }
  .star:disabled { cursor: default; }
  .cover:hover .star:disabled { opacity: 0.3; }
  @media (prefers-reduced-motion: no-preference) { .star { transition: opacity 0.16s ease; } }
  .info { display: flex; flex: 1; flex-direction: column; gap: 12px; min-width: 0; }
  .titlerow { display: flex; flex-wrap: wrap; gap: 4px 12px; align-items: center; }
  h1 { font-size: 22px; font-weight: 600; letter-spacing: -0.015em; overflow-wrap: anywhere; }
  .chip { padding: 2px 10px; border: 1px solid var(--warn-line); border-radius: 6px; color: var(--warn); font-size: var(--fs-small); }
  .facts { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px 24px; margin: 0; }
  dt { color: var(--mute); font-size: var(--fs-small); }
  dd { margin: 0; overflow-wrap: anywhere; font-weight: 500; }
  .note { margin-left: 0.3em; color: var(--mute); font-weight: 400; }
  .tone-verified { color: var(--teal); }
  .tone-playable { color: var(--brass); }
  .tone-unsupported { color: var(--warn); }
  .tone-unknown { color: var(--mute); }

  /* As tall while checking as a ready game's box, so the tabs below don't jump when the answer lands. */
  .status { min-height: 70px; display: grid; grid-template-columns: 24px minmax(0, 1fr) auto; gap: 0 12px; padding: 12px 16px; border: 1px solid var(--edge); border-radius: var(--r-card); background: var(--fill); }
  .status.ready { --c: var(--teal); --edge: var(--teal-line); --fill: var(--teal-bg); }
  .status.catch { --c: var(--brass); --edge: var(--brass-line); --fill: var(--brass-bg); }
  .status.warn { --c: var(--warn); --edge: var(--warn-line); --fill: color-mix(in srgb, var(--warn) 9%, var(--bg)); }
  .status.blocked { --c: var(--red); --edge: var(--red-line); --fill: var(--red-bg); }
  .status.none { --c: var(--mute); --edge: var(--line-strong); --fill: var(--panel); }
  .mark { display: grid; place-items: center; width: 24px; height: 24px; border: 2px solid var(--c); border-radius: 50%; color: var(--c); font-size: 12px; font-weight: 700; }
  .said { min-width: 0; overflow-wrap: anywhere; }
  h2 { font-size: 15px; font-weight: 600; line-height: 24px; }
  .said p { color: var(--mute); }
  /* Steps are what the player has to do, so they read in the main text colour at a comfortable line length; the one-line intro above them stays quiet. */
  .stepped .said > p:first-of-type { margin-bottom: 4px; }
  ol { display: grid; gap: 8px; margin-top: 10px; padding: 0; list-style: none; counter-reset: step; max-width: 62ch; color: var(--text); line-height: 1.55; }
  ol li { display: grid; grid-template-columns: 22px minmax(0, 1fr); counter-increment: step; }
  ol li::before { content: counter(step) "."; color: var(--c); font-weight: 700; font-variant-numeric: tabular-nums; }
  /* Beside the steps the button would squeeze them into a narrow column, so it drops below. */
  .stepped .acts { grid-column: 2; justify-self: start; margin-top: 12px; }
  .extra { margin-top: 6px; }
  .extra b { font-weight: 600; }
  .acts { display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; align-self: center; justify-content: flex-end; }
  /* A row inside the status box, under the message, for the one thing the box can offer. */
  .upd { grid-column: 2 / -1; display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; justify-content: space-between; margin-top: 10px; padding: 9px 12px; border: 1px solid var(--brass-line); border-radius: var(--r-btn); background: var(--brass-bg); }
  .linkbtn { padding: 0; border: 0; background: none; color: var(--blue); font-size: var(--fs-small); white-space: nowrap; cursor: pointer; }
  .linkbtn:hover { text-decoration: underline; }
  /* The checks link stays left of the button at any width; the link wraps its text before the pair would stack. A box with steps drops the group below (see .stepped .acts). */
  .status:not(.stepped) .acts { flex-wrap: nowrap; }
  .status:not(.stepped) .acts :global(button:not(.linkbtn)) { flex: none; }
  .status:not(.stepped) .linkbtn { flex: 0 1 auto; min-width: 0; white-space: normal; text-align: right; }

  .issue { padding: 14px 18px; border: 1px solid var(--warn-line); border-radius: var(--r-card); background: color-mix(in srgb, var(--warn) 9%, var(--bg)); }
  .issue h3 { margin-bottom: 4px; }

  .body { display: grid; gap: 14px; }
  h3 { margin-bottom: 12px; font-size: var(--fs-head); font-weight: 600; }
  .kv { display: grid; grid-template-columns: max-content minmax(0, 1fr); gap: 0; margin: 0; }
  .kv dt, .kv dd { padding: 12px 0; border-top: 1px solid var(--line); font-size: inherit; }
  .kv dt:first-of-type, .kv dd:first-of-type { border-top: 0; padding-top: 0; }
  .kv dd { padding-left: 28px; font-weight: 400; }
  .link { display: block; max-width: 100%; padding: 3px 0; border: 0; background: none; color: var(--blue); text-align: left; overflow-wrap: anywhere; cursor: pointer; }
  .link:hover { text-decoration: underline; }
  .path { padding: 0; font-family: var(--mono); font-size: var(--fs-small); }
  .places { grid-template-columns: max-content minmax(0, 1fr); gap: 8px 20px; margin: 0; align-items: baseline; display: grid; }
  .places dd { font-weight: 400; }
  .reset { margin-top: 8px; }
  .opt { display: grid; justify-items: end; gap: 4px; max-width: 420px; text-align: right; }
  .help { color: var(--mute); font-size: var(--fs-small); }
  .item { display: grid; gap: 3px; padding: 12px 0; border-top: 1px solid var(--line); }
  .item:first-child { padding-top: 0; border-top: 0; }
  .item b { font-weight: 500; }
  .name { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: center; }
  .tag { padding: 1px 9px; border: 1px solid var(--line); border-radius: 99px; color: var(--mute); font-size: 12px; white-space: nowrap; }
  pre { margin-top: 4px; padding: 10px 12px; overflow-x: auto; border-radius: var(--r-input); background: var(--bg); font-family: var(--mono); font-size: var(--fs-small); line-height: 1.7; }

  .checks { display: grid; margin: 0; padding: 0; list-style: none; }
  .checks li { display: grid; grid-template-columns: 22px 120px minmax(0, 1fr); gap: 8px; align-items: baseline; padding: 11px 0; border-top: 1px solid var(--line); overflow-wrap: anywhere; }
  .checks li:first-child { border-top: 0; padding-top: 0; }
  .cmark { text-align: center; font-weight: 700; }
  .ok .cmark { color: var(--teal); }
  .warn .cmark { color: var(--brass); }
  .fail .cmark { color: var(--red); }
  .clabel { color: var(--mute); }
  .again { margin-top: 12px; }

  .rows { display: grid; margin: 0 0 14px; padding: 0; list-style: none; }
  .railrow { display: grid; /* The label keeps its width, so a long value wraps beside it rather than squeezing it to nothing. */ grid-template-columns: auto minmax(0, 1fr) 12px; gap: 10px; align-items: center; width: 100%; padding: 10px 0; border: 0; border-top: 1px solid var(--line); background: none; color: var(--text); font-weight: 500; text-align: left; cursor: pointer; }
  .rows li:first-child .railrow { border-top: 0; }
  .railrow:hover .chev, .railrow:focus-visible .chev { color: var(--text); }
  .rvalue { overflow-wrap: anywhere; color: var(--mute); font-size: var(--fs-small); font-weight: 400; text-align: right; }
  .rvalue.changed { color: var(--brass); }
  .chev { color: var(--mute); }
  .go { display: grid; gap: 8px; }
  .go :global(button) { width: 100%; justify-content: center; }
  .fine { margin-top: 10px; font-size: var(--fs-small); text-align: center; }
  :global(.focus) { outline: 2px solid var(--brass); outline-offset: 2px; }

  /* Too narrow for two columns: the install card drops to the bottom, under the tabs' content. */
  @container (max-width: 900px) {
    .cols { grid-template-columns: minmax(0, 1fr); grid-template-areas: "hero" "status" "tabs" "body" "rail"; grid-template-rows: none; }
    .cols.solo { grid-template-areas: "hero" "status" "tabs" "body"; }
    .rail { position: static; }
    .rows { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 0 28px; }
    .rows li:nth-child(2) .railrow { border-top: 0; }
  }
  /* The label column keeps its full width otherwise, which leaves the value too thin to read. */
  @container (max-width: 640px) {
    .kv, .places { grid-template-columns: minmax(0, 1fr); }
    .kv dt, .places dt { padding-bottom: 0; border-top: 1px solid var(--line); }
    .kv dd { border-top: 0; padding: 4px 0 12px; }
    .places { gap: 0; }
    .places dt { padding-top: 12px; }
    .places dd { padding-bottom: 4px; }
    .places dt:first-of-type { border-top: 0; padding-top: 0; }
  }
  @container (max-width: 520px) {
    .checks li { grid-template-columns: 22px minmax(0, 1fr); gap: 2px 8px; }
    .checks .cvalue { grid-column: 2; }
    /* A value like a Proton build name needs the full width, so it goes under its label. */
    .railrow { grid-template-columns: minmax(0, 1fr) 12px; gap: 2px 10px; }
    .railrow .rvalue { grid-column: 1; grid-row: 2; text-align: left; }
    .railrow .chev { grid-column: 2; grid-row: 1 / 3; }
    .rows { grid-template-columns: minmax(0, 1fr); }
    .rows li:nth-child(2) .railrow { border-top: 1px solid var(--line); }
    .linkbtn { white-space: normal; text-align: left; }
  }
  @container (max-width: 520px) { .hero { flex-direction: column; } .facts { grid-template-columns: minmax(0, 1fr); } }
</style>
