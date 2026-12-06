<script lang="ts">
  import { closeInstall, type GameCard } from "./lib/api";
  import Sidebar, { type Screen } from "./components/Sidebar.svelte";
  import GameDetail from "./screens/GameDetail.svelte";
  import InstallReview from "./screens/InstallReview.svelte";
  import InstallRun from "./screens/InstallRun.svelte";
  import InstallSetup from "./screens/InstallSetup.svelte";
  import Uninstall from "./screens/Uninstall.svelte";
  import Tools from "./screens/Tools.svelte";
  import Library from "./screens/Library.svelte";
  import Settings from "./screens/Settings.svelte";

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

  /** Leaving a setup or review closes its page on the Rust side. */
  function leave() {
    if (view.kind === "setup" || view.kind === "review" || view.kind === "uninstall") void closeInstall(view.card.key);
  }

  function show(next: View) {
    view = next;
  }

  function go(s: Screen) {
    leave();
    screen = s;
    view = { kind: "library" };
  }

  function toGame(card: GameCard) {
    leave();
    show({ kind: "game", card });
  }
</script>

<div class="shell">
  <Sidebar active={screen} onnavigate={go} />
  <main>
    {#if screen === "settings"}
      <Settings />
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
  .shell { display: grid; grid-template-columns: 232px 1fr; height: 100vh; }
  main { overflow: auto; }
</style>
