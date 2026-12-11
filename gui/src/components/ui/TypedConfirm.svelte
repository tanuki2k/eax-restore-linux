<script lang="ts">
  import type { Snippet } from "svelte";
  import { nameMatches } from "../../lib/prefix";
  import Button from "./Button.svelte";
  import Dialog from "./Dialog.svelte";

  /**
   * Like deleting a repository on GitHub: what goes, what that means, then typing the name. A step shows only
   * after the last one's button, and the typed words must match before the last button works.
   */
  let {
    title,
    id,
    phrase,
    confirmBefore,
    confirmAfter,
    cancel,
    want,
    understand,
    ok,
    working = ok,
    first,
    second,
    can = true,
    busy = false,
    error = null,
    onconfirm,
    onclose,
  }: {
    title: string;
    id: string;
    phrase: string;
    confirmBefore: string;
    confirmAfter: string;
    cancel: string;
    want: string;
    understand: string;
    ok: string;
    /** The last button's label while it works. */
    working?: string;
    first: Snippet;
    second: Snippet;
    /** False while there is nothing to go on with: only the cancel button shows. */
    can?: boolean;
    busy?: boolean;
    error?: string | null;
    onconfirm: () => void;
    onclose: () => void;
  } = $props();

  let step: 1 | 2 | 3 = $state(1);
  let typed = $state("");
  const confirmed = $derived(nameMatches(typed, phrase));

  function next(e: MouseEvent) {
    // The next button appears under the pointer, so a double-click would skip past the warnings.
    if (e.detail > 1) return;
    step = step === 1 ? 2 : 3;
  }

  function go() {
    // Enter in the box gets here without the button, so the check can't live on the button alone.
    if (confirmed && !busy) onconfirm();
  }
</script>

<Dialog {title} {id} onclose={() => !busy && onclose()}>
  {#if step === 1 || !can}
    {@render first()}
  {:else if step === 2}
    {@render second()}
  {:else}
    <label class="confirm">
      <span>{confirmBefore} <span class="name">{phrase}</span> {confirmAfter}</span>
      <input
        type="text"
        autocomplete="off"
        spellcheck="false"
        disabled={busy}
        bind:value={typed}
        onkeydown={(e) => e.key === "Enter" && go()}
        {@attach (el) => el.focus()}
      />
    </label>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  {#snippet actions()}
    <Button disabled={busy} onclick={onclose}>{cancel}</Button>
    {#if can}
      <!-- A new button for each step, so a held Enter key can't carry focus through all of them. -->
      {#key step}
        {#if step < 3}
          <Button kind="danger" onclick={next}>{step === 1 ? want : understand}</Button>
        {:else}
          <Button kind="danger" disabled={busy || !confirmed} onclick={go}>{busy ? working : ok}</Button>
        {/if}
      {/key}
    {/if}
  {/snippet}
</Dialog>

<style>
  .confirm { display: grid; gap: 6px; margin-top: 6px; }
  .name { padding: 1px 5px; border-radius: 4px; background: var(--panel2); font-family: var(--mono); }
  .error { margin: 0; color: var(--red); }
</style>
