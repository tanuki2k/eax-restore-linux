<script lang="ts" module>
  import type { GameDetail as Detail } from "../lib/api";
  // Details already read this run, so a game opened a second time has its page at once.
  // The checks are never kept: the point of them is how the PC is now.
  const seen = new Map<string, Detail>();
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { gameStatus, getGame, openFolder, openSource, setFavourite, type GameCard, type GameDetail, type GameStatus } from "../lib/api";
  import { detail as t, extras, install as ti, library, prefixText, tools, uninstall as tu } from "../lib/strings";
  import { apiLabel, formatReleased, storeLabel } from "../lib/format";
  import { statusBox } from "../lib/gamePage";
  import Cover from "../components/Cover.svelte";
  import Rating from "../components/Rating.svelte";
  import SettingList from "../components/SettingList.svelte";
  import PrefixDialog from "../components/PrefixDialog.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Button from "../components/ui/Button.svelte";
  import Tabs from "../components/ui/Tabs.svelte";

  let {
    card,
    onback,
    oninstall,
    onuninstall,
    onfavourite,
  }: {
    card: GameCard;
    onback: () => void;
    oninstall: () => void;
    onuninstall: () => void;
    /** So the star is still right when the player comes back from setting up. */
    onfavourite: (on: boolean) => void;
  } = $props();

  // svelte-ignore state_referenced_locally
  let game: GameDetail | null = $state(seen.get(card.key) ?? null);
  let status: GameStatus | null = $state(null);
  let error: string | null = $state(null);
  let checkError: string | null = $state(null);
  let openError: string | null = $state(null);
  let checking = $state(false);
  let tab = $state("notes");
  let deletingPrefix = $state(false);
  let prefixDeleted = $state(false);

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

  onMount(async () => {
    void check();
    try {
      game = await getGame(card.key);
      seen.set(card.key, game);
    } catch (e) {
      error = String(e);
    }
  });

  async function attempt(work: () => Promise<void>) {
    openError = null;
    try {
      await work();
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
  const passed = $derived((status as GameStatus | null)?.checks.filter((c) => c.level === "ok") ?? []);
  const others = $derived((status as GameStatus | null)?.checks.some((c) => c.level !== "ok") ?? false);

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
    const list: { id: string; label: string; count?: number }[] = [];
    if (g.in_database) list.push({ id: "notes", label: t.tabs.notes });
    if (audioCount) list.push({ id: "audio", label: t.tabs.audio, count: audioCount });
    if (offers && g.optional_settings.length) list.push({ id: "optional", label: t.tabs.optional, count: g.optional_settings.length });
    if (card.status !== "not_on_pc") list.push({ id: "locations", label: t.tabs.locations });
    return list;
  });
  const active = $derived(tabs.some((x) => x.id === tab) ? tab : (tabs[0]?.id ?? ""));

  // The card knows the store at once; a game that isn't on this PC only learns it with the details.
  const shownStore = $derived((game as GameDetail | null)?.store ?? card.store);

  const delisted = $derived.by(() => {
    const g = game as GameDetail | null;
    return g?.delisted && g.store ? t.delisted(storeLabel(g.store)) : "";
  });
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
      <!-- The poster and title come from the card at once; the rest fills in when the details arrive. -->
      <div class="panel hero">
        <div class="cover">
          <Cover art={card.art} name={card.name} />
          {#if shownStore}<span class="store">{storeLabel(shownStore)}</span>{/if}
          <span class="rate"><Rating rating={card.rating} bare size={18} /></span>
          <button class="star" class:on={card.favourite} onclick={star} disabled={!card.favourite_key}
            aria-label={card.favourite ? library.unstar : library.star} aria-pressed={card.favourite}>{card.favourite ? "★" : "☆"}</button>
        </div>
        <div class="info">
          <h1 title={game?.name ?? card.name}>{game?.name ?? card.name}</h1>
          {#if !game}
            <p class="mute">{t.loading}</p>
          {:else if !game.in_database}
            <p class="mute">{t.noRecord}</p>
          {:else}
            <dl>
              {#if game.store}<dt>{t.facts.id}</dt><dd>{game.store_id}</dd>{/if}
              {#if game.released}<dt>{t.facts.released}</dt><dd>{formatReleased(game.released)}</dd>{/if}
              <dt>{t.facts.versions}</dt><dd>{game.eax_versions.join(", ") || t.none}</dd>
              {#if game.eax_api}
                <dt>{t.facts.audio}</dt>
                <dd>{apiLabel(game.eax_api)}{game.sound_system ? ` (${t.soundSystem[game.sound_system] ?? game.sound_system})` : ""}</dd>
              {/if}
              {#if game.restore_with}<dt>{t.facts.restore}</dt><dd>{game.restore_with}</dd>{/if}
            </dl>
            {#if game.description}<p class="desc" title={game.description}>{game.description}</p>{/if}
          {/if}
        </div>
      </div>

      {#if openError}<p class="error" role="alert">{openError}</p>{/if}

      {#if box && game}
        <div class="status {box.tone}">
          <span class="mark" aria-hidden="true">{box.mark}</span>
          <div class="said">
            <div class="head">
              <h2>{box.title}</h2>
              {#if passed.length && box.action === "install"}
                <details>
                  <summary>{t.passed(passed.length, others)}</summary>
                  <ul>
                    {#each passed as c}<li>{c.label} <span class="mute">{c.value}</span></li>{/each}
                  </ul>
                </details>
              {/if}
            </div>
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
            {#if box.recheck}<Button disabled={checking} onclick={() => check(true)}>{ti.checkAgain}</Button>{/if}
            {#if box.action === "install"}
              <Button kind="primary" disabled={box.disabled || checking} onclick={oninstall}>{ti.openInstall}</Button>
            {:else if box.action === "installed"}
              <Button kind="danger" onclick={onuninstall}>{tu.go}</Button>
              <Button kind="primary" onclick={oninstall}>{ti.openChange}</Button>
            {/if}
          </div>
        </div>
      {/if}

      {#if game && tabs.length}
        <div class="panel more">
          <Tabs {tabs} {active} onchange={(id) => (tab = id)} />
          <div class="body">
            {#if active === "notes"}
              {@const problem = box?.saysProblem ? "" : game.problem}
              {#if game.store_details || delisted}
                <div>
                  <h3>{t.storeDetails}</h3>
                  <p class="pre">{game.store_details || delisted}</p>
                </div>
              {/if}
              {#if game.patches}<div><h3>{t.patches}</h3><p class="pre">{game.patches}</p></div>{/if}
              {#if problem || game.notes}
                <div>
                  <h3>{t.notes}</h3>
                  {#if problem}<p class="pre">{problem}</p>{/if}
                  {#if game.notes}<p class="pre">{game.notes}</p>{/if}
                </div>
              {/if}
              {#if game.sources.length}
                <div>
                  <h3>{t.sources}</h3>
                  {#each game.sources as source, i}
                    <button class="link" title={source.url} onclick={() => attempt(() => openSource(card.key, i))}>{source.title}</button>
                  {/each}
                </div>
              {/if}
              {#if !(game.store_details || delisted || game.patches || problem || game.notes || game.sources.length)}
                <p class="mute">{t.noNotes(game.name)}</p>
              {/if}
            {:else if active === "audio"}
              <div>
                <SettingList settings={game.audio_settings} store={game.store ?? ""} />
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
              </div>
            {:else if active === "optional"}
              <div><SettingList settings={game.optional_settings} store={game.store ?? ""} /></div>
            {:else}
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
            {/if}
          </div>
        </div>
      {/if}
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
  .page { display: grid; gap: 14px; max-width: 980px; padding: 24px 28px 40px; }
  .panel { min-width: 0; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  p { margin: 0; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
  .pre { max-width: 70ch; white-space: pre-line; overflow-wrap: anywhere; }

  .hero { display: flex; gap: 22px; align-items: flex-start; padding: 18px; }
  .cover { position: relative; flex: none; width: 180px; overflow: hidden; border-radius: var(--r-card); }
  .cover :global(.frame), .cover :global(.fallback) { border-radius: var(--r-card); }
  .store { position: absolute; top: 10px; left: 10px; z-index: 1; display: inline-flex; align-items: center; height: 28px; padding: 0 10px; border-radius: 7px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); color: var(--text); font-size: var(--fs-small); }
  .rate { position: absolute; right: 10px; bottom: 10px; display: inline-flex; align-items: center; justify-content: center; width: 32px; height: 32px; border-radius: 8px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); }
  .star { position: absolute; top: 10px; right: 10px; width: 28px; height: 28px; padding: 0; border: 0; border-radius: 7px; background: color-mix(in srgb, var(--sidebar) 80%, transparent); color: var(--mute); font-size: 15px; cursor: pointer; opacity: 0; }
  .star.on { color: var(--brass); }
  .star.on, .cover:hover .star, .star:focus-visible { opacity: 1; }
  .star:disabled { cursor: default; }
  .cover:hover .star:disabled { opacity: 0.3; }
  @media (prefers-reduced-motion: no-preference) { .star { transition: opacity 0.16s ease; } }
  /* Never taller than the poster, so the status box doesn't move from game to game. */
  .info { display: flex; flex: 1; flex-direction: column; gap: 8px; min-width: 0; max-height: 270px; overflow: hidden; }
  .info > * { flex: none; }
  h1 { overflow: hidden; font-size: 22px; font-weight: 600; letter-spacing: -0.015em; text-overflow: ellipsis; white-space: nowrap; }
  dl { display: grid; grid-template-columns: 100px minmax(0, 1fr); gap: 7px 12px; margin: 8px 0 0; }
  dt { color: var(--mute); }
  dd { margin: 0; overflow-wrap: anywhere; font-weight: 500; }
  .desc { display: -webkit-box; margin-top: 10px; overflow: hidden; color: var(--mute); -webkit-box-orient: vertical; -webkit-line-clamp: 2; line-clamp: 2; }

  /* As tall while checking as a ready game's box, so the tabs below don't jump when the answer lands. */
  .status { min-height: 70px; display: grid; grid-template-columns: 24px minmax(0, 1fr) auto; gap: 0 12px; padding: 12px 16px; border: 1px solid var(--edge); border-radius: var(--r-card); background: var(--fill); }
  .status.ready { --c: var(--teal); --edge: var(--teal-line); --fill: var(--teal-bg); }
  .status.catch { --c: var(--brass); --edge: var(--brass-line); --fill: var(--brass-bg); }
  .status.warn { --c: var(--warn); --edge: var(--warn-line); --fill: color-mix(in srgb, var(--warn) 9%, var(--bg)); }
  .status.blocked { --c: var(--red); --edge: var(--red-line); --fill: var(--red-bg); }
  .status.none { --c: var(--mute); --edge: var(--line-strong); --fill: var(--panel); }
  .mark { display: grid; place-items: center; width: 24px; height: 24px; border: 2px solid var(--c); border-radius: 50%; color: var(--c); font-size: 12px; font-weight: 700; }
  .said { min-width: 0; overflow-wrap: anywhere; }
  .head { display: flex; flex-wrap: wrap; gap: 0 14px; align-items: center; }
  h2 { font-size: 15px; font-weight: 600; line-height: 24px; }
  .head details { font-size: var(--fs-small); }
  .head details[open] { flex-basis: 100%; margin: 4px 0 8px; }
  summary { color: var(--mute); cursor: pointer; }
  summary:hover { color: var(--text); }
  ul { display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 4px 12px; margin-top: 8px; padding: 0; list-style: none; }
  ul li::before { content: "✓ "; color: var(--teal); }
  ol { display: grid; gap: 2px; margin-top: 6px; padding: 0; list-style-position: inside; }
  ol li::marker { color: var(--c); font-weight: 600; }
  .extra { margin-top: 6px; }
  .extra b { font-weight: 600; }
  .acts { display: flex; gap: 8px; align-items: center; align-self: center; }
  @media (max-width: 900px) { .acts { grid-column: 2; justify-self: start; margin-top: 10px; } }

  .more { padding: 6px 18px 18px; }
  .body { display: grid; gap: 22px; padding-top: 16px; }
  h3 { margin-bottom: 6px; font-size: var(--fs-head); font-weight: 600; }
  .link { display: block; max-width: 100%; padding: 3px 0; border: 0; background: none; color: var(--blue); text-align: left; overflow-wrap: anywhere; cursor: pointer; }
  .link:hover { text-decoration: underline; }
  .path { padding: 0; font-family: var(--mono); font-size: var(--fs-small); }
  .places { grid-template-columns: max-content minmax(0, 1fr); gap: 8px 20px; margin: 0; align-items: baseline; }
  .places dd { font-weight: 400; }
  .reset { margin-top: 8px; }
  .item { display: grid; gap: 3px; padding: 12px 0; border-top: 1px solid var(--line); }
  .item:first-child { padding-top: 0; border-top: 0; }
  .item b { font-weight: 500; }
  .name { display: flex; flex-wrap: wrap; gap: 4px 10px; align-items: center; }
  .tag { padding: 1px 9px; border: 1px solid var(--line); border-radius: 99px; color: var(--mute); font-size: 12px; white-space: nowrap; }
  pre { margin-top: 4px; padding: 10px 12px; overflow-x: auto; border-radius: var(--r-input); background: var(--bg); font-family: var(--mono); font-size: var(--fs-small); line-height: 1.7; }

  @media (max-width: 700px) { .hero { flex-direction: column; } .info { max-height: none; } h1 { white-space: normal; } }
</style>
