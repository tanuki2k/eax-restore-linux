<script lang="ts">
  import type { Snippet } from "svelte";
  import { directMusicSurvey, queueDirectMusic, type GameCard } from "../lib/api";
  import { musicText as t } from "../lib/strings";
  import BulkTable, { type BulkRow, type BulkText } from "./BulkTable.svelte";
  import Card from "./ui/Card.svelte";

  let { cards, ontray }: { cards: GameCard[]; ontray?: (tray: Snippet | null) => void } = $props();

  let parts: string[] = $state([]);

  async function load(): Promise<BulkRow[]> {
    const found = await directMusicSurvey();
    parts = found.parts;
    return found.games.map((g) => ({
      key: g.key,
      state: g.state === "installed" ? "have" : g.state === "missing" ? "lack" : "blocked",
      why: g.state === "no_prefix" ? "no_prefix" : null,
      engine: g.engine,
      next: g.state === "missing" ? t.parts(g.parts) : undefined,
      tag: g.dsound ? t.addsDsound : undefined,
    }));
  }

  const text: BulkText = {
    lead: t.lead,
    loading: t.loading,
    none: t.none,
    game: t.game,
    now: t.now,
    next: t.willAdd,
    states: { have: t.state.installed, lack: t.state.missing },
    blocked: { no_prefix: t.state.no_prefix, no_launcher: "" },
    blockedHint: { no_prefix: t.launchFirst, no_launcher: "" },
    willDo: { have: t.nothing, lack: "" },
    waiting: t.waiting,
    working: t.installing,
    failed: t.failed,
    selected: t.selected,
    selectAll: t.selectAll,
    add: t.add,
    apply: t.apply,
    keep: true,
    addOne: t.addOne,
    changes: t.changes,
  };
</script>

<BulkTable {cards} {ontray} {text} {load} queue={(key) => queueDirectMusic(key)}>
  {#snippet side()}
    {#if parts.length}
      <Card title={t.whatTitle}>
        <p class="mute">{t.what}</p>
        <ul class="parts">
          {#each parts as part}<li class:extra={part === "dsound"}>{part}</li>{/each}
        </ul>
        <p class="mute">{t.dsound}</p>
      </Card>
      <Card title={t.goodTitle}>
        <ul class="tips"><li>{t.kept}</li></ul>
      </Card>
    {/if}
  {/snippet}
</BulkTable>

<style>
  .mute { color: var(--mute); }
  .parts { display: grid; grid-template-columns: 1fr 1fr; gap: 5px 14px; margin: 10px 0 14px; padding: 0; list-style: none; color: var(--mute); font: var(--fs-small) var(--mono); }
  .extra { color: var(--brass); }
  .tips { display: grid; gap: 10px; margin: 0; padding: 0 0 0 18px; color: var(--mute); }
</style>
