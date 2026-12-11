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
  import TypedConfirm from "./ui/TypedConfirm.svelte";

  // One game's logs ask for its name; every game's ask for a fixed phrase, since there's no single name to type.
  let {
    text,
    games,
    size,
    onconfirm,
    onclose,
  }: { text: LogDialogText; games: string[]; size: string; onconfirm: () => void; onclose: () => void } = $props();

  const all = $derived(games.length !== 1);
  const phrase = $derived(all ? text.phraseAll : games[0]);
</script>

<TypedConfirm
  id="logs-title"
  title={all ? text.titleAll : text.title(games[0])}
  {phrase}
  confirmBefore={text.confirmBefore}
  confirmAfter={text.confirmAfter}
  cancel={text.cancel}
  want={text.want}
  understand={text.understand}
  ok={text.ok}
  {onconfirm}
  {onclose}
>
  {#snippet first()}
    <p class="size">{all ? text.foundAll(size) : text.found(games[0], size)}</p>
  {/snippet}
  {#snippet second()}
    <p class="warn">{all ? text.keepAll(games.length) : text.keep}</p>
  {/snippet}
</TypedConfirm>

<style>
  p { margin: 0; }
  .size { font-variant-numeric: tabular-nums; }
  .warn { color: var(--warn); }
</style>
