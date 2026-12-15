<script lang="ts">
  import Section from "../components/ui/Section.svelte";
  import Select from "../components/ui/Select.svelte";
  import { onMount } from "svelte";
  import { chooseSetting, getSettings, loadBuilds, resetSettings, type Setting } from "../lib/api";
  import { formatBytes } from "../lib/format";
  import type { CacheInfo } from "../lib/api";
  import { cacheSettings as tc, settings as t, settingsSections as names } from "../lib/strings";
  import EditorSettings from "../components/EditorSettings.svelte";
  import ArtworkSettings from "../components/ArtworkSettings.svelte";
  import AdvancedSettings from "../components/AdvancedSettings.svelte";
  import CacheClearDialog from "../components/CacheClearDialog.svelte";
  import CacheSettings from "../components/CacheSettings.svelte";
  import SourcesSettings from "../components/SourcesSettings.svelte";
  import ThemeSettings from "../components/ThemeSettings.svelte";
  import PageHeader from "../components/ui/PageHeader.svelte";
  import ScrollPage from "../components/ui/ScrollPage.svelte";
  import Card from "../components/ui/Card.svelte";
  import Row from "../components/ui/Row.svelte";
  import Button from "../components/ui/Button.svelte";
  import Segmented from "../components/ui/Segmented.svelte";

  let { oneditor, onsaved }: { oneditor: (enabled: boolean) => void; onsaved?: () => void } = $props();

  const SECTIONS = ["library", "installs", "appearance", "cache", "advanced"] as const;
  type Section = (typeof SECTIONS)[number];
  // Outline paths on a 24 by 24 grid, drawn like the sidebar's.
  const ICONS: Record<Section, string> = {
    library: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
    installs: "M12 3v12M7 10l5 5 5-5M4 20h16",
    appearance: "M12 3a9 9 0 100 18c1.4 0 2-1 2-2 0-1.5-1-1.6-1-3 0-1 1-2 2.5-2H18a3 3 0 003-3c0-4.4-4-8-9-8zM7.5 11a.5.5 0 100 1 .5.5 0 000-1zM10 7a.5.5 0 100 1 .5.5 0 000-1zM15 7a.5.5 0 100 1 .5.5 0 000-1z",
    cache: "M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3zM4 6v6c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12v6c0 1.7 3.6 3 8 3s8-1.3 8-3v-6",
    advanced: "M4 7h9M17 7h3M4 17h3M11 17h9M13 4h4v6h-4zM7 14h4v6H7z",
  };
  let section: Section = $state("library");

  // The clear-cache dialog is drawn here, not in the cache card: the page below is a size container, which would box a fixed dialog in.
  let clearing: CacheInfo | null = $state(null);
  let cacheNote: string | null = $state(null);
  let cacheKey = $state(0);

  let rows: Setting[] = $state([]);
  let error: string | null = $state(null);
  let lookingUp = $state(true);
  let asking = $state(false);

  const byField = $derived(new Map(rows.map((r) => [r.field, r])));

  async function refresh() {
    try {
      rows = await getSettings();
    } catch (e) {
      error = String(e);
    }
  }

  async function pick(field: string, index: number) {
    try {
      await chooseSetting(field, index);
      onsaved?.();
      error = null;
    } catch (e) {
      error = String(e);
    }
    await refresh();
  }

  async function reset() {
    asking = false;
    try {
      await resetSettings();
      error = null;
    } catch (e) {
      error = String(e);
    }
    await refresh();
  }

  onMount(async () => {
    await refresh();
    // The saved build choices show now; the lists fill in when GitHub answers.
    try {
      await loadBuilds();
      await refresh();
    } catch (e) {
      error = String(e);
    } finally {
      lookingUp = false;
    }
  });
</script>

<ScrollPage>
  {#snippet header()}
  <PageHeader title={t.title}>
      {#snippet actions()}
        {#if asking}
          <span class="mute">{t.resetAsk}</span>
          <Button kind="danger" onclick={reset}>{t.resetYes}</Button>
          <Button onclick={() => (asking = false)}>{t.resetNo}</Button>
        {:else}
          <Button onclick={() => (asking = true)}>{t.reset}</Button>
        {/if}
      {/snippet}
    </PageHeader>
  {/snippet}

  <div class="page">
    {#if error}<p class="error" role="alert">{error}</p>{/if}

    {#snippet group(name: string)}
      {@const g = t.groups.find((x) => x.name === name)}
      {#if g}
        <Section title={g.name}>
          <Card>
            {#each g.fields as field}
              {@const row = byField.get(field)}
              {#if row}
                <Row label={row.title} hint={row.options[row.selected]?.help} alts={row.options.map((o) => o.help).filter((h): h is string => !!h)}>
                  {#if row.options.length <= 4}
                    <Segmented
                      label={row.title}
                      options={row.options.map((o, i) => ({ id: String(i), label: t.short[field]?.[o.label] ?? (o.label.startsWith("Latest") ? "Latest" : o.label) }))}
                      value={String(row.selected)}
                      onchange={(id) => pick(field, Number(id))}
                    />
                  {:else}
                    <Select value={String(row.selected)} label={row.title} onchange={(v) => pick(field, Number(v))} choices={row.options.map((opt, i) => ({ id: String(i), text: opt.label.startsWith("Latest") ? "Latest" : opt.label }))} />
                  {/if}
                </Row>
              {/if}
            {/each}
          </Card>
          {#if name === "Builds" && lookingUp}<p class="mute">{t.loadingBuilds}</p>{/if}
</Section>
      {/if}
    {/snippet}

    <div class="layout">
      <nav aria-label={t.title}>
        {#each SECTIONS as id}
          <button class:on={section === id} aria-current={section === id ? "page" : undefined} onclick={() => (section = id)}>
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d={ICONS[id]} /></svg>
            {names[id]}
          </button>
        {/each}
      </nav>

      <div class="content">
        {#if section === "library"}
          {@render group("Library")}
          <SourcesSettings onsaved={() => onsaved?.()} />
          <ArtworkSettings />
        {:else if section === "installs"}
          <p class="mute">{t.intro}</p>
          {@render group("Builds")}
          {@render group("Installs")}
        {:else if section === "appearance"}
          <ThemeSettings />
        {:else if section === "cache"}
          {#key cacheKey}<CacheSettings note={cacheNote} onask={(info) => (clearing = info)} />{/key}
        {:else}
          <AdvancedSettings />
          <EditorSettings onchange={oneditor} />
        {/if}
      </div>
    </div>
  </div>

  {#if clearing}
    <CacheClearDialog
      info={clearing}
      onclose={() => (clearing = null)}
      ondone={(freed) => {
        clearing = null;
        cacheNote = tc.cleared(formatBytes(freed));
        cacheKey++;
      }}
    />
  {/if}
</ScrollPage>

<style>
  /* The page is the size container, so the section list follows the window's width, not the viewport's. */
  .page { container-type: inline-size; padding: 24px 28px 40px; }
  .layout { display: grid; grid-template-columns: 200px minmax(0, 1fr); gap: 28px; align-items: start; }
  /* Pinned at the top of the scrolling part while a long section scrolls. */
  nav { position: sticky; top: 24px; display: grid; gap: 4px; }
  nav button { display: flex; align-items: center; gap: 10px; padding: 9px 12px; border: 1px solid transparent; border-radius: var(--r-card); background: none; color: var(--mute); font-weight: 500; text-align: left; cursor: pointer; }
  nav button:hover { color: var(--text); }
  nav button.on { border-color: var(--line-strong); background: var(--panel); color: var(--text); }
  nav svg { flex: none; width: 18px; height: 18px; fill: none; stroke: currentColor; stroke-width: 1.7; }
  nav button.on svg { stroke: var(--brass); }
  .content { display: grid; gap: 22px; max-width: 720px; min-width: 0; }
  .mute { color: var(--mute); }
  .error { margin-bottom: 14px; color: var(--red); }
  @container (max-width: 700px) {
    .layout { grid-template-columns: minmax(0, 1fr); gap: 18px; }
    nav { position: static; display: flex; gap: 6px; overflow-x: auto; scrollbar-width: none; }
    nav button { flex: none; white-space: nowrap; }
  }
</style>
