<script lang="ts">
  import { onMount } from "svelte";
  import { deletePrefix, prefixPlan, type GameCard, type PrefixPlan } from "../lib/api";
  import { formatSize } from "../lib/format";
  import { nameMatches } from "../lib/prefix";
  import { prefixText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  let { card, onclose, ondeleted }: { card: GameCard; onclose: () => void; ondeleted: () => void } = $props();

  let plan: PrefixPlan | null = $state(null);
  let error: string | null = $state(null);
  let deleting = $state(false);
  // Like deleting a repository on GitHub: which folder, then what goes with it, then the name.
  let step: 1 | 2 | 3 = $state(1);
  let typed = $state("");
  const confirmed = $derived(nameMatches(typed, card.name));

  onMount(async () => {
    try {
      plan = await prefixPlan(card.key);
    } catch (e) {
      error = String(e);
    }
  });

  async function remove() {
    // Enter in the box gets here without the button, so the check can't live on the button alone.
    if (!confirmed || deleting) return;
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

  function next(e: MouseEvent) {
    // The next button appears under the pointer, so a double-click would skip past the warnings.
    if (e.detail > 1) return;
    step = step === 1 ? 2 : 3;
  }

  const can = $derived(!!(plan as PrefixPlan | null) && !(plan as PrefixPlan | null)?.blocked);
</script>

<div class="backdrop" role="presentation">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="prefix-title">
    <h2 id="prefix-title">{t.title(card.name)}</h2>
    {#if !plan && !error}
      <p class="mute">{t.checking}</p>
    {:else if plan}
      {#if plan.blocked || step === 1}
        {#if plan.path}<p class="path">{plan.path}{#if plan.bytes}<span class="size">({formatSize(plan.bytes)})</span>{/if}</p>{/if}
        {#if plan.blocked}<p>{plan.blocked}</p>{/if}
      {:else if step === 2}
        <p>{t.rebuild(plan.launcher)}</p>
        <p class="warn">{t.saves}</p>
        {#if plan.shared_with.length}<p class="warn">{t.shared(plan.shared_with)}</p>{/if}
        {#if plan.installed}<p class="warn">{t.installed}</p>{/if}
      {:else}
        <label class="confirm">
          <span>{t.confirmBefore} <span class="name">{card.name}</span> {t.confirmAfter}</span>
          <input
            type="text"
            autocomplete="off"
            spellcheck="false"
            disabled={deleting}
            bind:value={typed}
            onkeydown={(e) => e.key === "Enter" && remove()}
            {@attach (el) => el.focus()}
          />
        </label>
      {/if}
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions">
      <Button disabled={deleting} onclick={onclose}>{can ? t.cancel : t.close}</Button>
      {#if can}
        <!-- A new button for each step, so a held Enter key can't carry focus through all of them. -->
        {#key step}
          {#if step < 3}
            <Button kind="danger" onclick={next}>{step === 1 ? t.want : t.understand}</Button>
          {:else}
            <Button kind="danger" disabled={deleting || !confirmed} onclick={remove}>{deleting ? t.deleting : t.ok}</Button>
          {/if}
        {/key}
      {/if}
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
  .confirm { display: grid; gap: 6px; margin-top: 6px; }
  .name { padding: 1px 5px; border-radius: 4px; background: var(--panel2); font-family: var(--mono); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
