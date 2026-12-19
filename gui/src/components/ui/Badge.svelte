<script lang="ts">
  import type { Snippet } from "svelte";

  /** A small outlined tag beside a name or a state: "Unverified", "Changed", "Ready". The tone says how much to worry; `Pill` adds a status dot, `Chip` is a toggle. */
  let { tone = "mute", title, children }: { tone?: "mute" | "blue" | "warn" | "red" | "teal" | "brass"; title?: string; children: Snippet } = $props();
</script>

<span class="badge {tone}" {title}>{@render children()}</span>

<style>
  .badge { padding: 1px 9px; border: 1px solid var(--line); border-radius: 99px; color: var(--mute); font-size: var(--fs-small); white-space: nowrap; }
  .blue { border-color: var(--blue-line); color: var(--blue); }
  .warn { border-color: var(--warn-line); color: var(--warn); }
  .red { border-color: var(--red-line); color: var(--red); }
  .teal { border-color: var(--teal-line); color: var(--teal); }
  .brass { border-color: var(--brass); color: var(--brass); }
</style>
