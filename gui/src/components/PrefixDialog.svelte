<script lang="ts">
  import { onMount } from "svelte";
  import { deletePrefix, prefixPlan, type GameCard, type PrefixPlan } from "../lib/api";
  import { formatSize } from "../lib/format";
  import { prefixText as t } from "../lib/strings";
  import TypedConfirm from "./ui/TypedConfirm.svelte";

  let { card, onclose, ondeleted }: { card: GameCard; onclose: () => void; ondeleted: () => void } = $props();

  let plan: PrefixPlan | null = $state(null);
  let error: string | null = $state(null);
  let deleting = $state(false);

  onMount(async () => {
    try {
      plan = await prefixPlan(card.key);
    } catch (e) {
      error = String(e);
    }
  });

  async function remove() {
    if (deleting) return;
    deleting = true;
    error = null;
    try {
      await deletePrefix(card.key);
      ondeleted();
    } catch (e) {
      error = String(e);
      deleting = false;
    }
  }

  const can = $derived(!!(plan as PrefixPlan | null) && !(plan as PrefixPlan | null)?.blocked);
</script>

<TypedConfirm
  id="prefix-title"
  title={t.title(card.name)}
  phrase={card.name}
  confirmBefore={t.confirmBefore}
  confirmAfter={t.confirmAfter}
  cancel={can ? t.cancel : t.close}
  want={t.want}
  understand={t.understand}
  ok={t.ok}
  working={t.deleting}
  {can}
  busy={deleting}
  {error}
  onconfirm={remove}
  onclose={onclose}
>
  {#snippet first()}
    {#if !plan && !error}
      <p class="mute">{t.checking}</p>
    {:else if plan}
      {#if plan.path}<p class="path">{plan.path}{#if plan.bytes}<span class="size">({formatSize(plan.bytes)})</span>{/if}</p>{/if}
      {#if plan.blocked}<p>{plan.blocked}</p>{/if}
    {/if}
  {/snippet}
  {#snippet second()}
    {#if plan}
      <p>{t.rebuild(plan.launcher)}</p>
      <p class="warn">{t.saves}</p>
      {#if plan.shared_with.length}<p class="warn">{t.shared(plan.shared_with)}</p>{/if}
      {#if plan.installed}<p class="warn">{t.installed}</p>{/if}
    {/if}
  {/snippet}
</TypedConfirm>

<style>
  p { margin: 0; }
  .path { overflow-wrap: anywhere; font-family: var(--mono); font-size: var(--fs-small); }
  .mute { color: var(--mute); }
  .size { margin-left: 1ch; color: var(--mute); }
  .warn { color: var(--warn); }
</style>
