<script lang="ts">
  import type { GameCard } from "./lib/api";
  import Sidebar, { type Screen } from "./components/Sidebar.svelte";
  import GameDetail from "./screens/GameDetail.svelte";
  import Library from "./screens/Library.svelte";
  import Settings from "./screens/Settings.svelte";

  let screen: Screen = $state("library");
  let open: GameCard | null = $state(null);

  function go(s: Screen) {
    screen = s;
    open = null;
  }
</script>

<div class="shell">
  <Sidebar active={screen} onnavigate={go} />
  <main>
    {#if screen === "library" && open}
      {#key open.key}<GameDetail card={open} onback={() => (open = null)} />{/key}
    {:else if screen === "library"}
      <Library onopen={(g) => (open = g)} />
    {:else}
      <Settings />
    {/if}
  </main>
</div>

<style>
  .shell { display: grid; grid-template-columns: 232px 1fr; height: 100vh; }
  main { overflow: auto; }
</style>
