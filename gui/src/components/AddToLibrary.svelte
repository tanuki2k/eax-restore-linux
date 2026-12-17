<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import { launcherGames, openFolderGame, type LauncherGame, type OpenedFolder } from "../lib/api";
  import { search } from "../lib/search";
  import { addToLibrary as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Dialog from "./ui/Dialog.svelte";
  import PickList from "./ui/PickList.svelte";

  let { onclose, onopened }: { onclose: () => void; onopened: (r: Exclude<OpenedFolder, { kind: "choose" }>) => void } = $props();

  let step = $state<"menu" | "launchers" | "folder">("menu");
  let busy = $state(false);
  let error: string | null = $state(null);

  // null while the launchers are being read.
  let games = $state<LauncherGame[] | null>(null);
  let query = $state("");
  const shown = $derived(search(games ?? [], query, (g) => g.name));

  let path = $state("");
  /** The launchers that all have this folder, when the player has to pick one. */
  let launchers: string[] = $state([]);

  const icons = {
    launchers: "M5.5 4h13A2.5 2.5 0 0 1 21 6.500v11a2.500 2.500 0 0 1-2.500 2.500h-13A2.500 2.500 0 0 1 3 17.500v-11A2.500 2.500 0 0 1 5.500 4zM7 9h.01M7 12h.01M7 15h.01M11 9h6M11 12h6M11 15h4",
    folder: "M3 7a2 2 0 0 1 2-2h4l2 2.5h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z",
  };

  function go(to: typeof step) {
    step = to;
    error = null;
    if (to === "launchers") void read();
  }

  async function read() {
    games = null;
    try {
      games = await launcherGames();
    } catch (e) {
      games = [];
      error = String(e);
    }
  }

  async function browse() {
    const picked = await open({ directory: true, multiple: false, title: t.pick });
    // Cancelling the picker leaves things as they were.
    if (typeof picked === "string") {
      path = picked;
      launchers = [];
    }
  }

  async function setUp(folder: string, launcher?: string) {
    if (busy) return;
    busy = true;
    error = null;
    try {
      const r = await openFolderGame(folder, launcher);
      if (r.kind === "choose") launchers = r.launchers;
      else onopened(r);
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const title = $derived(step === "menu" ? t.title : t[step].title);
</script>

<Dialog id="add-game-title" role="dialog" width={580} bare {onclose}>
  <div class="head">
    <Button onclick={() => (step === "menu" ? onclose() : go("menu"))}>{step === "menu" ? t.cancel : t.back}</Button>
    <h2 id="add-game-title">{title}</h2>
  </div>
  <div class="body">
    {#if step === "menu"}
      <div class="menu">
        {#each ["launchers", "folder"] as const as to (to)}
          <button type="button" class="choice" onclick={() => go(to)}>
            <svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d={icons[to]} /></svg>
            <span><b>{t[to].title}</b><small>{t[to].hint}</small></span>
            <svg class="chev" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 6l6 6-6 6" /></svg>
          </button>
        {/each}
      </div>
    {:else if step === "launchers"}
      {#if games === null}
        <p class="mute">{t.loading}</p>
      {:else if games.length === 0}
        {#if !error}<p>{t.none}</p>{/if}
      {:else}
        <input type="search" placeholder={t.search} aria-label={t.search} bind:value={query} />
        <PickList items={shown} key={(g) => g.launcher + g.folder} empty={t.noMatch} onpick={(g) => void setUp(g.folder, g.launcher)}>
          {#snippet tail(g)}<small>{g.launcher}</small>{/snippet}
        </PickList>
      {/if}
    {:else}
      <p>{t.intro}</p>
      <form onsubmit={(e) => { e.preventDefault(); void setUp(path); }}>
        <input type="text" aria-label={t.label} bind:value={path} oninput={() => (launchers = [])} placeholder={t.placeholder} spellcheck="false" autocomplete="off" />
        <Button onclick={browse}>{t.browse}</Button>
        <Button type="submit" kind="primary" disabled={busy || !path.trim()}>{t.go}</Button>
      </form>
      {#if launchers.length}
        <p>{t.chooseLauncher}</p>
        <div class="pick">
          {#each launchers as l (l)}<Button disabled={busy} onclick={() => setUp(path, l)}>{l}</Button>{/each}
        </div>
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </div>
</Dialog>

<style>
  .head { display: grid; grid-template-columns: 90px 1fr 90px; align-items: center; padding: 12px; border-bottom: 1px solid var(--line); }
  .head :global(button) { justify-self: start; }
  h2 { font-size: var(--fs-head); text-align: center; }
  .body { display: grid; gap: 12px; padding: 16px; --pick-h: 50vh; }
  .menu { overflow: hidden; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--bg); }
  .choice { display: flex; align-items: center; gap: 16px; width: 100%; padding: 14px 16px; border: 0; background: none; color: var(--text); text-align: left; cursor: pointer; }
  .choice + .choice { border-top: 1px solid var(--line); }
  .choice:hover { background: var(--panel2); }
  .choice:focus-visible { outline-offset: -2px; }
  .choice span { flex: 1; }
  .choice b, .choice small { display: block; }
  svg { flex: none; fill: none; stroke: currentColor; stroke-width: 1.7; stroke-linecap: round; stroke-linejoin: round; }
  .ico { width: 28px; height: 28px; color: var(--brass); }
  .chev { width: 18px; height: 18px; color: var(--mute); }
  small, .mute { color: var(--mute); font-size: var(--fs-small); }
  .error { color: var(--red); }
  form { display: flex; align-items: center; gap: 8px; }
  form input { flex: 1; min-width: 0; }
  form :global(button) { flex: none; }
  .pick { display: flex; flex-wrap: wrap; gap: 8px; }
</style>
