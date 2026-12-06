<script lang="ts">
  import { openFolder } from "../lib/api";
  import { extras as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  let { key }: { key: string } = $props();
  let error: string | null = $state(null);

  async function open() {
    error = null;
    try {
      await openFolder(key);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<Button onclick={open}>{t.openFolder}</Button>
{#if error}<span class="error" role="alert">{error}</span>{/if}

<style>
  .error { margin-left: 10px; color: var(--red); }
</style>
