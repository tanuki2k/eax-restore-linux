<script lang="ts">
  import type { Answer, RunQuestion } from "../lib/api";
  import { run as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";
  import Dialog from "./ui/Dialog.svelte";

  let { question, onanswer }: { question: RunQuestion; onanswer: (a: Answer) => void } = $props();

  // The backend answers for itself when the countdown ends; this only shows it, so Escape doesn't close it.
</script>

<Dialog>
  <p class="text">{question.text}</p>
  <p class="ask">{question.ask}</p>
  {#if question.countdown_secs !== null}
    <p class="mute">{t.secondsLeft(question.countdown_secs)}</p>
  {/if}
  {#snippet actions()}
    {#if question.waiting}
      <Button onclick={() => onanswer("no")}>{t.skip}</Button>
    {:else}
      <Button onclick={() => onanswer("no")}>{t.no}</Button>
      <Button kind="primary" onclick={() => onanswer("yes")}>{t.yes}</Button>
    {/if}
  {/snippet}
</Dialog>

<style>
  .text { white-space: pre-line; }
  .ask { font-weight: 600; }
  .mute { color: var(--mute); }
</style>
