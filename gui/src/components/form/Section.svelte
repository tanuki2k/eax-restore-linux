<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, why, children }: { title: string; why: string; children: Snippet } = $props();
</script>

<section>
  <header>
    <h3>{title}</h3>
    <p>{why}</p>
  </header>
  <div class="fields">{@render children()}</div>
</section>

<style>
  section { display: grid; grid-template-columns: 220px minmax(0, 640px); gap: 36px; padding: 24px 0; border-bottom: 1px solid var(--line); }
  section:last-child { border-bottom: 0; }
  h3 { font-size: var(--fs-section); font-weight: 600; }
  p { margin-top: 4px; color: var(--mute); font-size: var(--fs-small); }
  .fields { display: grid; gap: 18px; align-content: start; min-width: 0; }
  @container page (max-width: 860px) {
    section { grid-template-columns: minmax(0, 640px); gap: 14px; }
  }
</style>
