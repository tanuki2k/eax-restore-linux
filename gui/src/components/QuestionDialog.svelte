<script lang="ts">
  import type { Answer, RunQuestion } from "../lib/api";
  import { run as t } from "../lib/strings";

  let { question, onanswer }: { question: RunQuestion; onanswer: (a: Answer) => void } = $props();

  // The backend answers for itself when the countdown ends; this only shows it.
</script>

<div class="backdrop" role="presentation">
  <div class="dialog" role="alertdialog" aria-modal="true" aria-labelledby="q-text">
    <p id="q-text" class="text">{question.text}</p>
    <p class="ask">{question.ask}</p>
    {#if question.countdown_secs !== null}
      <p class="mute">{t.secondsLeft(question.countdown_secs)}</p>
    {/if}
    <div class="actions">
      {#if question.waiting}
        <button onclick={() => onanswer("no")}>{t.skip}</button>
      {:else}
        <button onclick={() => onanswer("no")}>{t.no}</button>
        <button class="primary" onclick={() => onanswer("yes")}>{t.yes}</button>
      {/if}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; display: grid; place-items: center; background: rgb(0 0 0 / 0.55); }
  .dialog { width: min(480px, 90vw); padding: 20px; border: 1px solid var(--line); border-radius: 12px; background: var(--panel); }
  .text { white-space: pre-line; margin-bottom: 10px; }
  .ask { font-weight: 600; }
  .mute { margin-top: 6px; color: var(--mute); }
  .actions { display: flex; justify-content: flex-end; gap: 10px; margin-top: 18px; }
  button { padding: 7px 14px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel2); cursor: pointer; }
  .primary { background: var(--brass); border-color: var(--brass); color: #11161a; font-weight: 600; }
</style>
