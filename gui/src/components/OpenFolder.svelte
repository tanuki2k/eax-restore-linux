<script lang="ts">
  import { openFolder } from "../lib/api";
  import { extras as t } from "../lib/strings";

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

<button onclick={open}>{t.openFolder}</button>
{#if error}<span class="error" role="alert">{error}</span>{/if}

<style>
  button { padding: 7px 12px; border: 1px solid var(--line); border-radius: 8px; background: var(--panel); color: var(--text); cursor: pointer; }
  .error { margin-left: 10px; color: var(--red); }
</style>
