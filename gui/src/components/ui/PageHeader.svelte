<script lang="ts">
  import type { Snippet } from "svelte";

  let {
    title,
    crumb,
    actions,
    children,
    wrap = false,
    height = $bindable(0),
  }: { title?: string; crumb?: Snippet; actions?: Snippet; children?: Snippet; wrap?: boolean; height?: number } = $props();
</script>

<header class:wrap bind:offsetHeight={height}>
  {#if crumb}<div class="crumb">{@render crumb()}</div>{/if}
  {#if title}<h1>{title}</h1>{/if}
  {#if children}<div class="mid">{@render children()}</div>{/if}
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
  /* Pinned to the top of the scrolling page, so search and actions stay in reach. */
  header {
    position: sticky;
    top: 0;
    z-index: 20;
    display: flex;
    align-items: center;
    gap: 14px;
    height: var(--head-h, 62px);
    padding: 0 28px;
    border-bottom: 1px solid var(--line);
    background: var(--bg);
  }
  /* For a page with more actions than a narrow window holds: they drop to a second row. */
  .wrap { flex-wrap: wrap; height: auto; min-height: var(--head-h, 62px); padding-top: 12px; padding-bottom: 12px; row-gap: 10px; }
  /* The name keeps this much before the actions give way, rather than being squeezed to a letter. */
  .wrap .mid { flex: 1 1 220px; }
  .wrap .actions { flex-wrap: wrap; }
  h1 { flex: none; max-width: 40%; overflow: hidden; font-size: var(--fs-title); font-weight: 600; text-overflow: ellipsis; white-space: nowrap; }
  .crumb { color: var(--mute); }
  /* A page with nowhere to go back to shouldn't push its title along by the gap. */
  .crumb:empty { display: none; }
  .mid { display: flex; flex: 1; gap: 10px; align-items: center; min-width: 0; }
  .actions { display: flex; gap: 10px; align-items: center; margin-left: auto; }
</style>
