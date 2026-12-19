<script lang="ts">
  import type { EditorProblem } from "../../lib/editor";
  import { editorText } from "../../lib/strings";
  import Button from "../ui/Button.svelte";
  import Dialog from "../ui/Dialog.svelte";

  /** What went wrong in the editor, in plain sentences, with a button on each that is about one profile. */
  let {
    title,
    intro,
    problems,
    onopen,
    onclose,
  }: { title: string; intro?: string; problems: EditorProblem[]; onopen?: (folder: string, id: string) => void; onclose: () => void } = $props();
  const t = editorText.alert;
</script>

<Dialog {title} id="editor-error-title" width={560} {onclose}>
  {#if intro}<p class="intro">{intro}</p>{/if}
  <ul>
    {#each problems as p, i (i)}
      <li>
        <span>{p.text}</span>
        {#if p.id && onopen}<Button onclick={() => onopen(p.folder, p.id)}>{t.open}</Button>{/if}
      </li>
    {/each}
  </ul>
  {#snippet actions()}
    <Button onclick={onclose}>{t.close}</Button>
  {/snippet}
</Dialog>

<style>
  .intro { margin: 0 0 10px; color: var(--mute); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 8px; max-height: 50vh; overflow-y: auto; padding-right: 4px; }
  li { display: flex; gap: 12px; align-items: center; justify-content: space-between; padding: 9px 11px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); line-height: 1.45; }
  li span { min-width: 0; overflow-wrap: anywhere; }
</style>
