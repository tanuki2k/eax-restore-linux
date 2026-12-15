<script lang="ts">
  import type { Snippet } from "svelte";

  /**
   * A message strip. By default it runs the full width of the page under the header; `inline` makes it a rounded strip
   * that sits in the page's content. `tone` is the colour: blue for a tip, brass for something to act on, good and bad for an outcome.
   */
  let {
    tone = "brass",
    inline = false,
    role = "status",
    children,
  }: { tone?: "blue" | "brass" | "good" | "bad"; inline?: boolean; role?: "status" | "alert"; children: Snippet } = $props();
</script>

<div class="banner {tone}" class:inline {role}>{@render children()}</div>

<style>
  .banner { display: flex; gap: 10px; align-items: center; padding: 8px 28px; border-bottom: 1px solid var(--line); color: var(--text); font-size: var(--fs-medium); }
  .inline { justify-content: space-between; padding: 9px 14px; border: 1px solid var(--line); border-radius: var(--r-card); }
  .blue { background: var(--blue-bg); color: var(--mute); }
  .brass { background: var(--brass-bg); }
  .good { background: var(--teal-bg); }
  .bad { background: color-mix(in srgb, var(--red) 14%, transparent); }
  .inline.good { border-color: var(--teal-line); }
</style>
