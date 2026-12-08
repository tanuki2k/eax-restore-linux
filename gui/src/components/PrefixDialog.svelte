<script lang="ts">
  import { onMount } from "svelte";
  import { deletePrefix, prefixPlan, type GameCard, type PrefixPlan } from "../lib/api";
  import { formatSize } from "../lib/format";
  import { prefixText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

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

<div class="backdrop" role="presentation">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="prefix-title">
    <h2 id="prefix-title">{t.title(card.name)}</h2>
    {#if !plan && !error}
      <p class="mute">{t.checking}</p>
    {:else if plan}
      {#if plan.path}<p class="path">{plan.path}{#if plan.bytes}<span class="size">({formatSize(plan.bytes)})</span>{/if}</p>{/if}
      {#if plan.blocked}
        <p>{plan.blocked}</p>
      {:else}
        <p>{t.rebuild(plan.launcher)}</p>
        <p class="warn">{t.saves}</p>
        {#if plan.shared_with.length}<p class="warn">{t.shared(plan.shared_with)}</p>{/if}
        {#if plan.installed}<p class="warn">{t.installed}</p>{/if}
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <Button disabled={deleting} onclick={onclose}>{can ? t.cancel : t.close}</Button>
      {#if can}<Button kind="danger" disabled={deleting} onclick={remove}>{deleting ? t.deleting : t.ok}</Button>{/if}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 20; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { display: grid; gap: 10px; width: min(500px, 92vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  h2 { font-size: 16px; }
  p { margin: 0; }
  .path { overflow-wrap: anywhere; font-family: var(--mono); font-size: var(--fs-small); }
  .mute { color: var(--mute); }
  .size { margin-left: 1ch; color: var(--mute); }
  .warn { color: var(--warn); }
  .error { color: var(--red); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
