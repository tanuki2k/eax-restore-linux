<script lang="ts" module>
  import type { GameDetail as Detail } from "../lib/api";
  // Details already read this run, so a game opened a second time has its page at once.
  const seen = new Map<string, Detail>();
</script>

<script lang="ts">
  import { onMount } from "svelte";
  import { getGame, type GameCard, type GameDetail } from "../lib/api";
  import OpenFolder from "../components/OpenFolder.svelte";
  import { detail as t, install as ti, uninstall as tu } from "../lib/strings";
  import { apiLabel, formatReleased, storeLabel } from "../lib/format";
  import Cover from "../components/Cover.svelte";
  import Rating from "../components/Rating.svelte";
  import StatusBadge from "../components/StatusBadge.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import Card from "../components/ui/Card.svelte";
  import Button from "../components/ui/Button.svelte";
  import { library } from "../lib/strings";

  let {
    card,
    onback,
    oninstall,
    onuninstall,
  }: { card: GameCard; onback: () => void; oninstall: () => void; onuninstall: () => void } = $props();

  // svelte-ignore state_referenced_locally
  let game: GameDetail | null = $state(seen.get(card.key) ?? null);
  let error: string | null = $state(null);

  onMount(async () => {
    try {
      game = await getGame(card.key);
      seen.set(card.key, game);
    } catch (e) {
      error = String(e);
    }
  });
</script>

<section>
  <PageHeader title={game?.name ?? card.name}>
    {#snippet actions()}<Button onclick={onback}>← {t.back}</Button>{/snippet}
  </PageHeader>

  <div class="page">
    {#if error}
      <p class="note">{error}</p>
    {:else}
      <!-- The top of the page comes from the card at once; the rest fills in when the details arrive. -->
      <div class="hero">
        <div class="cover"><Cover art={card.art} name={card.name} /></div>
        <div class="info">
          <h2>{game?.name ?? card.name}</h2>
          <div class="line"><Rating rating={game?.rating ?? card.rating} /><StatusBadge status={game?.status ?? card.status} /></div>
          {#if !game}
            <p class="mute">{t.loading}</p>
          {:else}
            {#if game.released}<p class="mute">{t.released} {formatReleased(game.released)}</p>{/if}
            {#if game.description}<p class="notes">{game.description}</p>{:else if game.stores.length === 0 && !game.eax_api}
              <p class="mute">{t.noRecord}</p>
            {/if}
          {/if}
          {#if card.status === "ready" || card.status === "enabled"}
            <div class="actions">
              <Button kind="primary" onclick={oninstall}>{card.status === "ready" ? ti.openInstall : ti.openChange}</Button>
              {#if card.status === "enabled"}<Button kind="danger" onclick={onuninstall}>{tu.go}</Button>{/if}
              <OpenFolder key={card.key} />
            </div>
          {/if}
        </div>
      </div>

      {#if game}
      <div class="cols">
        <div class="col">
          {#if game.eax_api}
            <Card title={t.api}><p>{apiLabel(game.eax_api)}{game.eax_versions.length ? ` · ${game.eax_versions.join(", ")}` : ""}</p></Card>
          {/if}
          {#if game.problem}<Card title={t.problem}><p class="notes">{game.problem}</p></Card>{/if}
          {#if game.notes}<Card title={t.notes}><p class="notes">{game.notes}</p></Card>{/if}
          {#each game.stores as s (s.store)}
            <Card title={storeLabel(s.store)}>
              <div class="line"><Rating rating={s.compatibility} /></div>
              {#if s.delisted}<p class="mute">{t.delisted}</p>{/if}
              {#if s.rollback}<p class="mute">{t.rollback}</p>{/if}
              {#if s.patches}<p><span class="mute">{t.patches}:</span> {s.patches}</p>{/if}
              {#if s.store_details}<p>{s.store_details}</p>{/if}
              {#if s.problem && s.problem !== game.problem}<p>{s.problem}</p>{/if}
            </Card>
          {/each}
        </div>
        <div class="col">
          <Card title={library.columns.status}>
            <div class="line"><StatusBadge status={game.status} /></div>
            {#if game.folder}<p class="mute mono folder">{t.folder}: {game.folder}</p>{/if}
          </Card>
        </div>
      </div>
      {/if}
    {/if}
  </div>
</section>

<style>
  .page { display: grid; gap: 18px; padding: 24px 28px 28px; }
  .hero { display: flex; gap: 20px; align-items: center; padding: 18px 20px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .cover { flex: none; width: 150px; overflow: hidden; border-radius: var(--r-card); }
  .info { display: grid; gap: 8px; min-width: 0; }
  .info h2 { overflow-wrap: anywhere; font-size: var(--fs-hero); font-weight: 600; letter-spacing: -0.015em; }
  .actions { display: flex; flex-wrap: wrap; gap: 10px; align-items: center; margin-top: 8px; }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) 330px; gap: 22px; align-items: start; }
  .col { display: grid; gap: 18px; align-content: start; }
  .line { display: flex; gap: 12px; align-items: center; }
  .mute { color: var(--mute); }
  .mono { font-family: var(--mono); font-size: var(--fs-small); }
  .folder { margin-top: 10px; overflow-wrap: anywhere; }
  .notes { max-width: 70ch; color: var(--mute); }
  p { margin: 0; }
  .note { color: var(--mute); }
</style>
