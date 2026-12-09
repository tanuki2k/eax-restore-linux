<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { fade } from "svelte/transition";
  import type { GameCard } from "../lib/api";
  import { search } from "../lib/search";
  import { manageText as t, prefixText, uninstall as tu } from "../lib/strings";
  import type { InstalledGame } from "../lib/tools";
  import PrefixDialog from "./PrefixDialog.svelte";
  import Button from "./ui/Button.svelte";
  import Pill from "./ui/Pill.svelte";
  import Segmented from "./ui/Segmented.svelte";

  let { games, onremove }: { games: InstalledGame[]; onremove: (card: GameCard) => void } = $props();

  type Filter = "all" | "installed" | "none";

  let query = $state("");
  let filter: Filter = $state("all");
  let deleting: GameCard | null = $state(null);
  let deleted: string | null = $state(null);

  const has = (g: InstalledGame) => g.card.status === "enabled";
  const found = $derived(search(games, query, (g) => g.label));
  const shown = $derived(found.filter((g) => filter === "all" || (filter === "installed") === has(g)));
  // The fade is the one motion here and it answers the delete, so it still goes when reduced motion is asked for, only instantly.
  const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  let timer: ReturnType<typeof setTimeout> | undefined;
  function announce(message: string) {
    deleted = message;
    clearTimeout(timer);
    timer = setTimeout(() => (deleted = null), 8000);
  }
  $effect(() => () => clearTimeout(timer));
</script>

{#if games.length === 0}
  <p class="mute">{t.none}</p>
{:else}
  <div class="bar">
    <div class="inner">
      <input type="search" placeholder={t.search} aria-label={t.search} bind:value={query} />
      <Segmented
        compact
        label={t.filterLabel}
        value={filter}
        onchange={(id) => (filter = id as Filter)}
        options={[
          { id: "all", label: t.filterAll },
          { id: "installed", label: t.filterInstalled },
          { id: "none", label: t.filterNone },
        ]}
      />
    </div>
  </div>
  {#if deleted}
    <div class="done" role="status" transition:fade={{ duration: still ? 0 : 180 }}>
      <span>{deleted}</span>
      <button type="button" class="quiet" onclick={() => (deleted = null)}>{t.dismiss}</button>
    </div>
  {/if}
  <ul>
    {#each shown as g (g.card.key)}
      {@const art = g.card.icon ?? g.card.art}
      <li>
        {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart" aria-hidden="true">{g.card.name.trim().charAt(0).toUpperCase()}</span>{/if}
        <span class="name">{g.label}</span>
        <span class="chip"><Pill tone={has(g) ? "good" : "none"}>{has(g) ? t.installed : t.notInstalled}</Pill></span>
        <span class="act">
          {#if has(g)}<Button title={t.uninstallHint(g.card.name)} onclick={() => onremove(g.card)}>{tu.go}</Button>{/if}
        </span>
        <button type="button" class="quiet danger" title={t.prefixHint(g.card.name)} onclick={() => (deleting = g.card)}>{prefixText.button}</button>
      </li>
    {:else}
      <li class="mute">{t.noMatch}</li>
    {/each}
  </ul>
{/if}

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
  .bar { position: sticky; top: 0; z-index: 10; margin: -24px -28px 0; padding: 24px 28px 12px; background: var(--bg); }
  /* The same 900px as the list, so the filter ends where the rows do. */
  .inner { display: flex; flex-wrap: wrap; gap: 10px 16px; align-items: center; justify-content: space-between; max-width: 900px; }
  input { flex: 0 1 360px; min-width: 0; }
  p { margin: 0 0 12px; }
  .done { display: flex; gap: 12px; align-items: center; justify-content: space-between; max-width: 900px; margin: 0 0 12px; padding: 9px 14px; border: 1px solid var(--teal-line); border-radius: var(--r-card); background: var(--teal-bg); }
  ul { max-width: 900px; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); list-style: none; }
  /* Fixed cells so the pills, Uninstall buttons and prefix buttons line up down the page whichever games have EAX. */
  li { display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; padding: 8px 14px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  img, .noart { flex: none; width: 34px; height: 34px; border-radius: 7px; object-fit: cover; background: var(--panel2); }
  .noart { display: grid; place-items: center; color: var(--mute); font-weight: 600; }
  .name { flex: 1; min-width: 180px; overflow-wrap: anywhere; }
  .chip { display: flex; justify-content: flex-end; min-width: 120px; }
  .act { display: flex; justify-content: flex-end; min-width: 90px; }
  .mute { color: var(--mute); font-size: var(--fs-small); }
  /* A plain text button: Delete prefix is the destructive one, so it stays quiet until it's pointed at. */
  .quiet { padding: 6px 8px; border: 0; border-radius: var(--r-btn); background: none; color: var(--mute); font: inherit; font-size: 13.5px; cursor: pointer; white-space: nowrap; }
  .quiet:hover, .quiet:focus-visible { color: var(--text); background: var(--panel2); }
  .danger:hover, .danger:focus-visible { color: var(--red); background: var(--red-bg); }
</style>
