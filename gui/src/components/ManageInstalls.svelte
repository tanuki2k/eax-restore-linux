<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { GameCard } from "../lib/api";
  import { search } from "../lib/search";
  import { manageText as t, prefixText, uninstall as tu } from "../lib/strings";
  import type { InstalledGame } from "../lib/tools";
  import PrefixDialog from "./PrefixDialog.svelte";
  import Button from "./ui/Button.svelte";

  let { games, onremove }: { games: InstalledGame[]; onremove: (card: GameCard) => void } = $props();

  let query = $state("");
  let deleting: GameCard | null = $state(null);
  let deleted: string | null = $state(null);
  const shown = $derived(search(games, query, (g) => g.label));
</script>

{#if games.length === 0}
  <p class="mute">{t.none}</p>
{:else}
  <div class="bar"><input type="search" placeholder={t.search} aria-label={t.search} bind:value={query} /></div>
  {#if deleted}<p role="status">{deleted}</p>{/if}
  <ul>
    {#each shown as g (g.card.key)}
      {@const art = g.card.icon ?? g.card.art}
      <li>
        {#if art}<img src={convertFileSrc(art)} alt="" />{:else}<span class="noart"></span>{/if}
        <span class="name">{g.label}</span>
        {#if g.card.status === "enabled"}
          <span class="mute">{t.installed}</span>
          <Button kind="danger" onclick={() => onremove(g.card)}>{tu.go}</Button>
        {/if}
        <Button kind="danger" onclick={() => (deleting = g.card)}>{prefixText.button}</Button>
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
      deleted = deleting ? prefixText.done(deleting.name) : null;
      deleting = null;
    }}
  />
{/if}

<style>
  /* Pinned at the top of the scrolling part. The margins reach the page's padding (24px above, 28px beside) so the bar starts where it pins and
     doesn't slide up when scrolling begins, and the list doesn't show past its edges. */
  .bar { position: sticky; top: 0; z-index: 10; margin: -24px -28px 0; padding: 24px 28px 12px; background: var(--bg); }
  input { width: min(360px, 100%); }
  p { margin: 0 0 12px; }
  ul { max-width: 900px; margin: 0; padding: 0; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); list-style: none; }
  li { display: flex; flex-wrap: wrap; gap: 8px 12px; align-items: center; padding: 8px 14px; border-top: 1px solid var(--line); }
  li:first-child { border-top: 0; }
  img, .noart { flex: none; width: 34px; height: 34px; border-radius: 7px; object-fit: cover; background: var(--panel2); }
  .name { flex: 1; min-width: 180px; overflow-wrap: anywhere; }
  .mute { color: var(--mute); font-size: var(--fs-small); }
</style>
