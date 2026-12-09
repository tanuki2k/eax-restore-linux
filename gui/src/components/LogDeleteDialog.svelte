<script lang="ts" module>
  export interface LogDialogText {
    title: (name: string) => string;
    titleAll: string;
    found: (name: string, size: string) => string;
    foundAll: (size: string) => string;
    want: string;
    understand: string;
    keep: string;
    keepAll: (games: number) => string;
    phraseAll: string;
    confirmBefore: string;
    confirmAfter: string;
    ok: string;
    cancel: string;
  }
</script>

<script lang="ts">
  import { nameMatches } from "../lib/prefix";

  import Button from "./ui/Button.svelte";

  // One game's logs ask for its name; every game's ask for a fixed phrase, since there's no single name to type.
  let {
    text,
    games,
    size,
    onconfirm,
    onclose,
  }: { text: LogDialogText; games: string[]; size: string; onconfirm: () => void; onclose: () => void } = $props();

  // Like deleting a repository on GitHub: what goes, what that means, then typing the name.
  let step: 1 | 2 | 3 = $state(1);
  let typed = $state("");
  const all = $derived(games.length !== 1);
  const phrase = $derived(all ? text.phraseAll : games[0]);
  const confirmed = $derived(nameMatches(typed, phrase));

  function next(e: MouseEvent) {
    // The next button appears under the pointer, so a double-click would skip past the warning.
    if (e.detail > 1) return;
    step = step === 1 ? 2 : 3;
  }

  function remove() {
    // Enter in the box gets here without the button, so the check can't live on the button alone.
    if (confirmed) onconfirm();
  }
</script>

<div class="backdrop" role="presentation">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="logs-title">
    <h2 id="logs-title">{all ? text.titleAll : text.title(games[0])}</h2>
    {#if step === 1}
      <p class="size">{all ? text.foundAll(size) : text.found(games[0], size)}</p>
    {:else if step === 2}
      <p class="warn">{all ? text.keepAll(games.length) : text.keep}</p>
    {:else}
      <label class="confirm">
        <span>{text.confirmBefore} <span class="name">{phrase}</span> {text.confirmAfter}</span>
        <input
          type="text"
          autocomplete="off"
          spellcheck="false"
          bind:value={typed}
          onkeydown={(e) => e.key === "Enter" && remove()}
          {@attach (el) => el.focus()}
        />
      </label>
    {/if}
    <div class="actions">
      <Button onclick={onclose}>{text.cancel}</Button>
      <!-- A new button for each step, so a held Enter key can't carry focus through all of them. -->
      {#key step}
        {#if step < 3}
          <Button kind="danger" onclick={next}>{step === 1 ? text.want : text.understand}</Button>
        {:else}
          <Button kind="danger" disabled={!confirmed} onclick={remove}>{text.ok}</Button>
        {/if}
      {/key}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 20; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { display: grid; gap: 10px; width: min(500px, 92vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  h2 { font-size: 16px; }
  p { margin: 0; }
  .size { font-variant-numeric: tabular-nums; }
  .warn { color: var(--warn); }
  .confirm { display: grid; gap: 6px; margin-top: 6px; }
  .name { padding: 1px 5px; border-radius: 4px; background: var(--panel2); font-family: var(--mono); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 8px; }
</style>
