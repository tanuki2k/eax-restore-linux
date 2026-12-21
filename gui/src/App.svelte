<script lang="ts">
  import { onMount } from "svelte";
  import { viewFromPref, type View as StartView } from "./lib/filter";
  import { restartView } from "./lib/libraryView.svelte";
  import { appBuild, closeInstall, getEditor, getPrefs, listGames, loadBuilds, onLibraryStale, refreshDatabase, type GameCard, type OpenedFolder } from "./lib/api";
  import { listed } from "./lib/libraryView.svelte";
  import UpdateBanner from "./components/UpdateBanner.svelte";
  import WelcomeDialog from "./components/WelcomeDialog.svelte";
  import Sidebar, { type Screen } from "./components/Sidebar.svelte";
  import GameDetail from "./screens/GameDetail.svelte";
  import InstallReview from "./screens/InstallReview.svelte";
  import InstallRun from "./screens/InstallRun.svelte";
  import InstallSetup from "./screens/InstallSetup.svelte";
  import Uninstall from "./screens/Uninstall.svelte";
  import Tools from "./screens/Tools.svelte";
  import Library from "./screens/Library.svelte";
  import Settings from "./screens/Settings.svelte";
  import EditorHome from "./screens/EditorHome.svelte";
  import AddGame from "./components/AddGame.svelte";
  import { ed, refreshRows } from "./lib/editorList.svelte";
  import EditorGame from "./screens/EditorGame.svelte";
  import Submit from "./screens/Submit.svelte";
  import Dialog from "./components/ui/Dialog.svelte";
  import Button from "./components/ui/Button.svelte";
  import AddToLibrary from "./components/AddToLibrary.svelte";
  import { guard } from "./lib/guard.svelte";
  import { editorText } from "./lib/strings";

  // Where the player is inside the Library: the list, a game's page, or a
  // step of installing or changing one.
  type View =
    | { kind: "library" }
    | { kind: "game"; card: GameCard; focus?: string }
    | { kind: "setup"; card: GameCard; focus?: string }
    | { kind: "review"; card: GameCard; installed: boolean; popup?: boolean }
    | { kind: "uninstall"; card: GameCard; popup?: boolean }
    | { kind: "run"; card: GameCard; popup?: boolean };

  let adding = $state(false);
  let screen: Screen = $state("library");
  let view: View = $state({ kind: "library" });
  // Editor mode: the Editor page appears only while it is on.
  let editorOn = $state(false);
  let editing: { folder: string; id: string } | null = $state(null);
  // The Submit page, over the Editor; `first` is the profile it was opened from.
  let submitting: { first?: string } | null = $state(null);

  // The Library's starting view from Settings; null until the saved choice has been read.
  let startView: StartView | null = $state(null);
  let build: string | null = $state(null);
  async function loadStatus() {
    try {
      const prefs = await getPrefs();
      const first = startView === null;
      startView = viewFromPref(prefs.view);
      if (!first) restartView(startView);
    } catch {
      startView ??= "all";
    }
  }

  // Animations are switched off while a page scrolls (see tokens.css), and back on shortly after it stops.
  onMount(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    const onScroll = () => {
      document.documentElement.classList.add("scrolling");
      clearTimeout(timer);
      timer = setTimeout(() => document.documentElement.classList.remove("scrolling"), 150);
    };
    window.addEventListener("scroll", onScroll, { capture: true, passive: true });
    return () => {
      window.removeEventListener("scroll", onScroll, { capture: true });
      clearTimeout(timer);
    };
  });

  onMount(() => {
    void loadStatus();
    void appBuild().then((b) => (build = b)).catch(() => {});
    // So a game's page and the Update builds tool know the newest builds; the lookup is kept for an hour.
    void loadBuilds().catch(() => {});
    // Scans read the saved database, so the newer one is fetched here, after the screen has drawn.
    void refreshDatabase().catch(() => {});
    let off: (() => void) | undefined;
    void onLibraryStale(() => void loadStatus()).then((f) => (off = f));
    return () => off?.();
  });

  onMount(async () => {
    try {
      editorOn = (await getEditor()).enabled;
    } catch {
      editorOn = false;
    }
  });

  /** Leaving a game's page, a setup or a review closes its install page on the Rust side. */
  function leave() {
    if (view.kind === "game" || view.kind === "setup" || view.kind === "review" || view.kind === "uninstall") void closeInstall(view.card.key);
  }

  function show(next: View) {
    view = next;
  }

  // Leaving an editor page with changes asks first; `pending` is where the player was heading.
  let pending: (() => void) | null = $state(null);
  function guarded(action: () => void) {
    if (guard.dirty) pending = action;
    else action();
  }

  function leaveNow() {
    guard.dirty = false;
    const run = pending;
    pending = null;
    run?.();
  }

  /** Writes the profile first. If that fails the player stays, and the page shows why. */
  async function saveThenLeave() {
    if (await guard.save?.()) leaveNow();
    else pending = null;
  }

  function go(s: Screen) {
    if (guard.sending) return;
    guarded(() => {
      leave();
      screen = s;
      editing = null;
      submitting = null;
      view = { kind: "library" };
    });
  }

  function toGame(card: GameCard) {
    leave();
    // A folder added by hand has no game page; the library is where it lands.
    show(card.key.startsWith("folder:") ? { kind: "library" } : { kind: "game", card });
  }

  /** A card for a folder the library doesn't list, so the install pages have something to show. */
  const folderCard = (key: string, name: string): GameCard => ({
    key, favourite_key: null, name, year: "", store: null, via: null, api: null, eax_versions: [], rating: "unknown",
    status: "ready", favourite: false, art: null, icon: null,
  });

  function closeGame() {
    leave();
    show({ kind: "library" });
  }

  async function folderOpened(r: Exclude<OpenedFolder, { kind: "choose" }>) {
    adding = false;
    if (r.kind === "unlisted") {
      show({ kind: "setup", card: folderCard(r.key, r.name) });
      return;
    }
    const card = listed.games?.find((g) => g.key === r.key) ?? (await listGames()).games.find((g) => g.key === r.key);
    show(card ? { kind: "game", card } : { kind: "library" });
  }
</script>

{#if pending}
  <Dialog width={460} onclose={() => (pending = null)}>
    <p>{editorText.form.leaveAsk}</p>
    {#snippet actions()}
      <Button onclick={() => (pending = null)}>{editorText.form.leaveStay}</Button>
      <Button kind="danger" onclick={() => leaveNow()}>{editorText.form.leaveYes}</Button>
      {#if guard.save}<Button kind="primary" onclick={() => void saveThenLeave()}>{editorText.form.leaveSave}</Button>{/if}
    {/snippet}
  </Dialog>
{/if}

<WelcomeDialog />

{#if ed.adding}
  <AddGame oncreated={(folder, id) => guarded(() => (editing = { folder, id }))} />
{/if}

{#if adding}
  <AddToLibrary onclose={() => (adding = false)} onopened={folderOpened} />
{/if}

<div class="shell">
  <Sidebar active={screen} onnavigate={go} editor={editorOn} {build} locked={guard.sending} />
  <div class="stage">
  <UpdateBanner />
  <main>
    {#if screen === "settings"}
      <Settings
        onsaved={() => void loadStatus()}
        oneditor={(on) => {
          editorOn = on;
        }}
      />
    {:else if screen === "editor"}
      {#if submitting}
        <Submit first={submitting.first} onclose={() => { submitting = null; void refreshRows(); }} />
      {:else if editing}
        {#key editing.folder + editing.id}
          <EditorGame
            folder={editing.folder}
            id={editing.id}
            
            onmoved={(to) => editing && (editing = { folder: to, id: editing.id })}
            onback={() => guarded(() => (editing = null))}
            onsubmit={() => (submitting = { first: editing?.id })}
          />
        {/key}
      {:else}
        <EditorHome onopen={(folder, id) => guarded(() => (editing = { folder, id }))} onsubmit={() => (submitting = {})} />
      {/if}
    {:else if view.kind === "setup"}
      {#key view.card.key}
        <InstallSetup
          card={view.card}
          focus={view.focus ?? null}
          onback={() => view.kind === "setup" && toGame(view.card)}
          onreview={(installed) => view.kind === "setup" && show({ kind: "review", card: view.card, installed })}
          onrun={() => view.kind === "setup" && show({ kind: "run", card: view.card })}
        />
      {/key}
    {:else if view.kind === "review" && !view.popup}
      {#key view.card.key}
        <InstallReview
          card={view.card}
          installed={view.installed}
          onback={() => view.kind === "review" && show({ kind: view.card.key.startsWith("folder:") ? "setup" : "game", card: view.card })}
          onstart={() => view.kind === "review" && show({ kind: "run", card: view.card })}
        />
      {/key}
    {:else if view.kind === "uninstall" && !view.popup}
      {#key view.card.key}
        <Uninstall
          card={view.card}
          onback={() => view.kind === "uninstall" && toGame(view.card)}
          onstart={() => view.kind === "uninstall" && show({ kind: "run", card: view.card })}
        />
      {/key}
    {:else if view.kind === "run" && !view.popup}
      <InstallRun card={view.card} ongame={() => view.kind === "run" && toGame(view.card)} />
    {:else if screen === "tools"}
      <Tools
        onremove={(card) => {
          screen = "library";
          show({ kind: "uninstall", card });
        }}
      />
    {:else}
      {#if startView !== null}
        <Library preset={startView} onopen={(g) => show({ kind: "game", card: g })} onadd={() => (adding = true)} />
      {/if}
    {/if}
  </main>
  </div>
</div>

{#if (view.kind === "game" || ((view.kind === "review" || view.kind === "uninstall" || view.kind === "run") && view.popup)) && screen === "library"}
  <!-- Held here so the page is still whole while the closing animation plays and `view` has already moved on. -->
  {@const shown = view}
  <!-- The library stays mounted behind it, so closing the pop-up lands on the same scroll and filters. A second modal (the prefix dialog) takes Escape first. -->
  <Dialog bare animate role="dialog" width={1240} onclose={shown.kind === "run" ? undefined : () => document.querySelectorAll("[aria-modal]").length === 1 && closeGame()}>
    <div class="popup">
      {#key shown.card.key}
        {#if shown.kind === "review"}
          <InstallReview
            card={shown.card}
            installed={shown.installed}
            onback={() => show({ kind: "game", card: shown.card })}
            onstart={() => show({ kind: "run", card: shown.card, popup: true })}
          />
        {:else if shown.kind === "uninstall"}
          <Uninstall
            card={shown.card}
            onback={() => show({ kind: "game", card: shown.card })}
            onstart={() => show({ kind: "run", card: shown.card, popup: true })}
          />
        {:else if shown.kind === "run"}
          <InstallRun card={shown.card} ongame={() => toGame(shown.card)} />
        {:else}
        <GameDetail
          card={shown.card}
          focus={shown.focus ?? null}
          onback={closeGame}
          onreview={(installed) => view.kind === "game" && show({ kind: "review", card: view.card, installed, popup: true })}
          onrun={() => view.kind === "game" && show({ kind: "run", card: view.card, popup: true })}
          onuninstall={() => view.kind === "game" && show({ kind: "uninstall", card: view.card, popup: true })}
          onfavourite={(on) => {
            if (view.kind !== "game") return;
            const key = view.card.favourite_key;
            view.card = { ...view.card, favourite: on };
            // The library draws from this before it reloads, and both stores' copies share the star.
            listed.games = listed.games?.map((g) => (g.favourite_key === key ? { ...g, favourite: on } : g)) ?? null;
          }}
        />
        {/if}
      {/key}
    </div>
  </Dialog>
{/if}

<style>
  /* The row is pinned to the window's height, or a long page stretches it and the whole window scrolls instead of main. */
  .shell { display: grid; grid-template-columns: var(--rail-w, 232px) minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); height: 100vh; overflow: hidden; }
  @media (max-width: 1100px) { .shell { --rail-w: 68px; } }
  .stage { display: flex; flex-direction: column; min-width: 0; min-height: 0; }
  .popup { width: 100%; height: min(86vh, 940px); }
  main { flex: 1; overflow: auto; min-height: 0; }
</style>
