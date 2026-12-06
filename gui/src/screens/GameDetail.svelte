<script lang="ts">
  import { onMount } from "svelte";
  import { getGame, type GameCard, type GameDetail } from "../lib/api";
  import OpenFolder from "../components/OpenFolder.svelte";
  import { detail as t, install as ti, uninstall as tu } from "../lib/strings";
  import { apiLabel, formatReleased, storeLabel } from "../lib/format";
  import Cover from "../components/Cover.svelte";
  import Rating from "../components/Rating.svelte";
  import StatusBadge from "../components/StatusBadge.svelte";

  let {
    card,
    onback,
    oninstall,
    onuninstall,
  }: { card: GameCard; onback: () => void; oninstall: () => void; onuninstall: () => void } = $props();

  let game: GameDetail | null = $state(null);
  let error: string | null = $state(null);

  onMount(async () => {
    try {
      game = await getGame(card.key);
    } catch (e) {
      error = String(e);
    }
  });
</script>

<section>
  <button class="back" onclick={onback}>← {t.back}</button>

  {#if error}
    <p class="note">{error}</p>
  {:else if !game}
    <p class="note">{t.loading}</p>
  {:else}
    <div class="hero">
      <div class="cover"><Cover art={card.art} name={card.name} /></div>
      <div class="info">
        <h1>{game.name}</h1>
        <div class="line"><Rating rating={game.rating} /><StatusBadge status={game.status} /></div>
        {#if card.status === "ready" || card.status === "enabled"}
          <div><button class="act" onclick={oninstall}>{card.status === "ready" ? ti.openInstall : ti.openChange}</button>{#if card.status === "enabled"} <button class="act plain" onclick={onuninstall}>{tu.go}</button>{/if}</div>
        {#if card.status === "ready" || card.status === "enabled"}<div><OpenFolder key={card.key} /></div>{/if}
        {/if}
        {#if game.released}<p class="mute">{t.released} {formatReleased(game.released)}</p>{/if}
        {#if game.folder}<p class="mute mono">{t.folder}: {game.folder}</p>{/if}
        {#if game.description}<p>{game.description}</p>{:else if game.stores.length === 0 && !game.eax_api}
          <p class="mute">{t.noRecord}</p>
        {/if}
      </div>
    </div>

    {#if game.eax_api}
      <h2>{t.api}</h2>
      <p>{apiLabel(game.eax_api)}{game.eax_versions.length ? ` · ${game.eax_versions.join(", ")}` : ""}</p>
    {/if}
    {#if game.problem}<h2>{t.problem}</h2><p>{game.problem}</p>{/if}
    {#if game.notes}<h2>{t.notes}</h2><p>{game.notes}</p>{/if}

    {#if game.stores.length}
      <h2>{t.stores}</h2>
      <div class="stores">
        {#each game.stores as s (s.store)}
          <div class="store">
            <div class="line">
              <strong>{storeLabel(s.store)}</strong>
              <Rating rating={s.compatibility} />
            </div>
            {#if s.delisted}<p class="mute">{t.delisted}</p>{/if}
            {#if s.rollback}<p class="mute">{t.rollback}</p>{/if}
            {#if s.patches}<p><span class="mute">{t.patches}:</span> {s.patches}</p>{/if}
            {#if s.store_details}<p>{s.store_details}</p>{/if}
            {#if s.problem && s.problem !== game.problem}<p>{s.problem}</p>{/if}
          </div>
        {/each}
      </div>
    {/if}
  {/if}
</section>

<style>
  section { padding: 22px 28px; max-width: 900px; }
  .back { position: sticky; top: 10px; z-index: 5; margin-bottom: 18px; padding: 6px 10px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); cursor: pointer; }
  .hero { display: flex; gap: 24px; margin-bottom: 18px; }
  .cover { flex: 0 0 180px; overflow: hidden; border: 1px solid var(--line); border-radius: 9px; }
  .info { display: grid; gap: 8px; align-content: start; }
  .line { display: flex; gap: 12px; align-items: center; }
  h1 { font-size: 24px; }
  h2 { margin: 20px 0 6px; font-size: 13px; font-weight: 600; color: var(--mute); }
  .mute { color: var(--mute); }
  .mono { font-family: var(--mono); font-size: 12.5px; }
  .stores { display: grid; gap: 10px; }
  .store { display: grid; gap: 4px; padding: 12px 14px; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); }
  p { margin: 0; }
  .note { color: var(--mute); }
  .act { padding: 7px 14px; border: 1px solid var(--brass); border-radius: 8px; background: var(--brass); color: #11161a; font-weight: 600; cursor: pointer; }
  .plain { background: var(--panel); border-color: var(--line); color: var(--text); font-weight: 400; }
</style>
