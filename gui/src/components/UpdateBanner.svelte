<script lang="ts">
  import { onMount } from "svelte";
  import { checkUpdate, openReleasesPage } from "../lib/api";
  import { dismiss, dismissed, offered } from "../lib/update";
  import { updateBanner as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  let build: number | null = $state(null);
  let skipped = $state(dismissed(localStorage));

  onMount(() => {
    // A failed or switched-off check just leaves the banner out.
    checkUpdate().then((n) => (build = n)).catch(() => {});
  });

  function hide() {
    if (build !== null) dismiss(localStorage, build);
    skipped = build ?? skipped;
  }
</script>

{#if offered(build, skipped)}
  <div class="banner" role="status">
    <span>{t.text}</span>
    <Button onclick={() => void openReleasesPage().catch(() => {})}>{t.open}</Button>
    <Button onclick={hide}>{t.dismiss}</Button>
  </div>
{/if}

<style>
  .banner { display: flex; gap: 10px; align-items: center; padding: 8px 28px; border-bottom: 1px solid var(--line); background: var(--brass-bg); color: var(--text); font-size: 13px; }
  .banner span { flex: 1; }
</style>
