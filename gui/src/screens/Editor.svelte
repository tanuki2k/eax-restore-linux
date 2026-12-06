<script lang="ts">
  import { ed } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import EditorActions from "../components/EditorActions.svelte";
  import EditorBanner from "../components/EditorBanner.svelte";
</script>

<section>
  <EditorBanner />
  <PageHeader title={t.pageTitle}>
    {#snippet actions()}<EditorActions />{/snippet}
  </PageHeader>
  <div class="page">
    {#if ed.error}<p class="error" role="alert">{ed.error}</p>{/if}
    {#if ed.rebuilt}<p class="mute">{t.rebuilt}</p>{/if}
    {#if ed.stale.length > 0}<p class="mute">{t.stale(ed.stale)}</p>{/if}
    <p class="mute">{t.intro}</p>
    <p class="mute">{t.pick}</p>
  </div>
</section>

<style>
  .page { display: grid; gap: 10px; padding: 24px 28px; }
  .mute { color: var(--mute); }
  .error { color: var(--red); }
</style>
