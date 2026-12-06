<script lang="ts">
  import { ed } from "../lib/editorList.svelte";
  import { guard } from "../lib/guard.svelte";
  import { editorText as t } from "../lib/strings";
</script>

<div class="foot">
  <span><b class="blue">{guard.dirty ? 1 : 0}</b> {t.unsavedWord} · <b class="blue">{guard.problems}</b> {t.problemsWord(guard.problems)}</span>
  {#if ed.branch}<span>{t.branch} <b>{ed.branch}</b></span>{/if}
</div>

<style>
  .foot { display: grid; gap: 5px; margin-top: auto; padding: 12px 10px 0; border-top: 1px solid var(--line); color: var(--mute); font-size: var(--fs-small); }
  b { color: var(--text); font-weight: 500; }
  .blue { color: var(--blue); }
</style>
