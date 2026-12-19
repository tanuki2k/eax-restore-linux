<script lang="ts">
  import type { Snippet } from "svelte";

  let { tone = "neutral", children }: { tone?: "neutral" | "good" | "warn" | "bad" | "blue" | "alert" | "none"; children: Snippet } = $props();
</script>

<span class="pill {tone}"><i></i>{@render children()}</span>

<style>
  .pill {
    display: inline-flex;
    gap: 7px;
    align-items: center;
    width: max-content;
    padding: 2px 10px 2px 8px;
    border: 1px solid var(--line);
    border-radius: 99px;
    font-size: var(--fs-small);
    font-weight: 500;
    white-space: nowrap;
  }
  i { width: 7px; height: 7px; border-radius: 50%; background: var(--dim); }
  .good { color: var(--teal); border-color: var(--teal-line); background: var(--teal-bg); }
  .good i { background: var(--teal); }
  .warn { color: var(--brass); border-color: var(--brass-line); background: var(--brass-bg); }
  .warn i { background: var(--brass); }
  .bad { color: var(--red); border-color: var(--red-line); background: var(--red-bg); }
  .bad i { background: var(--red); }
  .blue { color: var(--blue); border-color: var(--blue-line); background: var(--blue-bg); }
  .blue i { background: var(--blue); }
  .alert { color: var(--warn); border-color: var(--warn-line); }
  .alert i { background: var(--warn); }
  .none { color: var(--mute); }
</style>
