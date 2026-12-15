<script lang="ts">
  import { dismissTip, tipDismissed } from "../lib/editorTip";
  import Banner from "./ui/Banner.svelte";
  import { editorText as t } from "../lib/strings";

  let hidden = $state(tipDismissed(localStorage));

  function dismiss() {
    dismissTip(localStorage);
    hidden = true;
  }
</script>

{#if !hidden}
  <Banner tone="blue">
    <p><b>{t.banner}</b> {t.bannerText}</p>
    <button type="button" onclick={dismiss} aria-label={t.bannerDismiss} title={t.bannerDismiss}>✕</button>
  </Banner>
{/if}

<style>
  p { flex: 1; margin: 0; }
  b { margin-right: 8px; color: var(--blue); font-weight: 600; }
  button { flex: none; width: var(--h-compact); height: var(--h-compact); padding: 0; border: 0; border-radius: var(--r-btn); background: none; color: var(--mute); cursor: pointer; }
  button:hover { background: var(--panel2); color: var(--text); }
</style>
