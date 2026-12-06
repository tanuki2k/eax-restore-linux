<script lang="ts">
  import Sidebar, { type Screen } from "./components/Sidebar.svelte";

  let screen: Screen = $state("library");
</script>

<div class="shell">
  <Sidebar active={screen} onnavigate={(s) => (screen = s)} />
  <main>{screen}</main>
</div>

<style>
  .shell {
    display: grid;
    grid-template-columns: 232px 1fr;
    height: 100vh;
  }
  main {
    overflow: auto;
  }
</style>
