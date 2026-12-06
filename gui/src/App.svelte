<script lang="ts">
  import { onMount } from "svelte";
  import { closeInstall, getEditor, getPrefs, listGames, onLibraryStale, type GameCard } from "./lib/api";
  import { sidebarStatus, type StatusRow } from "./lib/sidebarStatus";
  import Sidebar, { type Screen } from "./components/Sidebar.svelte";
  import GameDetail from "./screens/GameDetail.svelte";
  import InstallReview from "./screens/InstallReview.svelte";
  import InstallRun from "./screens/InstallRun.svelte";
  import InstallSetup from "./screens/InstallSetup.svelte";
  import Uninstall from "./screens/Uninstall.svelte";
  import Tools from "./screens/Tools.svelte";
  import Library from "./screens/Library.svelte";
  import Settings from "./screens/Settings.svelte";
  import Editor from "./screens/Editor.svelte";
  import EditorList from "./components/EditorList.svelte";
  import EditorFooter from "./components/EditorFooter.svelte";
  import AddGame from "./components/AddGame.svelte";
  import { ed } from "./lib/editorList.svelte";
  import EditorGame from "./screens/EditorGame.svelte";
  import Confirm from "./components/Confirm.svelte";
  import { guard } from "./lib/guard.svelte";
  import { editorText } from "./lib/strings";

  // Where the player is inside the Library: the list, a game's page, or a
  // step of installing or changing one.
  type View =
    | { kind: "library" }
    | { kind: "game"; card: GameCard }
    | { kind: "setup"; card: GameCard; focus?: string }
    | { kind: "review"; card: GameCard; installed: boolean }
    | { kind: "uninstall"; card: GameCard }
    | { kind: "run"; card: GameCard };

  let screen: Screen = $state("library");
  let view: View = $state({ kind: "library" });
  // Editor mode: the Editor page appears only while it is on.
  let editorOn = $state(false);
  let editing: { folder: string; id: string } | null = $state(null);

  let status: StatusRow[] = $state([]);
  async function loadStatus() {
    try {
      const [prefs, lib] = await Promise.all([getPrefs(), listGames()]);
      const b = prefs.openal_build;
      status = sidebarStatus({ openal: typeof b === "string" && b !== "numbered" && b !== "rolling" ? b : null, games: lib.games });
    } catch {
      status = [];
    }
  }

  onMount(() => {
    void loadStatus();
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

  /** Leaving a setup or review closes its page on the Rust side. */
  function leave() {
    if (view.kind === "setup" || view.kind === "review" || view.kind === "uninstall") void closeInstall(view.card.key);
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

  function go(s: Screen) {
    guarded(() => {
      leave();
      screen = s;
      editing = null;
      view = { kind: "library" };
    });
  }

  function toGame(card: GameCard) {
    leave();
    show({ kind: "game", card });
  }
</script>

{#if pending}
  <Confirm
    message={editorText.form.leaveAsk}
    ok={editorText.form.leaveYes}
    cancel={editorText.form.leaveStay}
    danger
    onok={() => {
      guard.dirty = false;
      const run = pending;
      pending = null;
      run?.();
    }}
    oncancel={() => (pending = null)}
  />
{/if}

{#if ed.adding}
  <AddGame oncreated={(folder, id) => (editing = { folder, id })} />
{/if}

<div class="shell">
  <Sidebar active={screen} onnavigate={go} editor={editorOn} {status}>
    {#snippet editorPane()}
      <EditorList selected={editing} onopen={(folder, id) => guarded(() => (editing = { folder, id }))} />
    {/snippet}
    {#snippet footer()}<EditorFooter />{/snippet}
  </Sidebar>
  <main>
    {#if screen === "settings"}
      <Settings
        oneditor={(on) => {
          editorOn = on;
        }}
      />
    {:else if screen === "editor"}
      {#if editing}
        {#key editing.folder + editing.id}
          <EditorGame
            folder={editing.folder}
            id={editing.id}
            onback={() => guarded(() => (editing = null))}
            onmoved={(to) => editing && (editing = { folder: to, id: editing.id })}
          />
        {/key}
      {:else}
        <Editor />
      {/if}
    {:else if view.kind === "game"}
      {#key view.card.key}
        <GameDetail
          card={view.card}
          onback={() => show({ kind: "library" })}
          oninstall={() => view.kind === "game" && show({ kind: "setup", card: view.card })}
          onuninstall={() => view.kind === "game" && show({ kind: "uninstall", card: view.card })}
        />
      {/key}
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
    {:else if view.kind === "review"}
      {#key view.card.key}
        <InstallReview
          card={view.card}
          installed={view.installed}
          onback={() => view.kind === "review" && show({ kind: "setup", card: view.card })}
          onstart={() => view.kind === "review" && show({ kind: "run", card: view.card })}
        />
      {/key}
    {:else if view.kind === "uninstall"}
      {#key view.card.key}
        <Uninstall
          card={view.card}
          onback={() => view.kind === "uninstall" && toGame(view.card)}
          onstart={() => view.kind === "uninstall" && show({ kind: "run", card: view.card })}
        />
      {/key}
    {:else if view.kind === "run"}
      <InstallRun card={view.card} ondone={() => show({ kind: "library" })} ongame={() => view.kind === "run" && show({ kind: "game", card: view.card })}
        onuninstall={() => view.kind === "run" && show({ kind: "uninstall", card: view.card })}
      />
    {:else if screen === "tools"}
      <Tools
        onpick={(card, focus) => {
          screen = "library";
          show({ kind: "setup", card, focus });
        }}
        onlibrary={() => go("library")}
      />
    {:else}
      {#key screen}
        <Library preset={screen === "installed" ? "patched" : "all"} onopen={(g) => show({ kind: "game", card: g })} />
      {/key}
    {/if}
  </main>
</div>

<style>
  /* The row is pinned to the window's height, or a long page stretches it and the whole window scrolls instead of main. */
  .shell { display: grid; grid-template-columns: 232px minmax(0, 1fr); grid-template-rows: minmax(0, 1fr); height: 100vh; overflow: hidden; }
  main { overflow: auto; min-height: 0; }
</style>
