<script lang="ts">
  import { editorText } from "../../lib/strings";

  let { verified, onchange }: { verified: boolean; onchange: (next: boolean) => void } = $props();
  const t = editorText.form;
</script>

<button class="chip" class:on={verified} title={t.verifiedHelp} aria-pressed={verified} onclick={() => onchange(!verified)}>
  {verified ? `✓ ${t.verified}` : t.unverified}
</button>

<style>
  .chip { padding: 3px 10px; border: 1px solid var(--line); border-radius: 999px; background: var(--panel); color: var(--mute); font-size: 12px; cursor: pointer; }
  .chip.on { border-color: var(--teal); color: var(--teal); }
</style>
