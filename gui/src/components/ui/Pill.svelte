<script lang="ts">
  import type { Snippet } from "svelte";

  let { tone = "neutral", children }: { tone?: "neutral" | "good" | "warn" | "bad" | "none"; children: Snippet } = $props();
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
  i { width: 7px; height: 7px; border-radius: 50%; background: #55626d; }
  .good { color: var(--teal); border-color: #245a52; background: #12241f; }
  .good i { background: var(--teal); }
  .warn { color: var(--brass); border-color: #5a4a22; background: #231d0e; }
  .warn i { background: var(--brass); }
  .bad { color: var(--red); border-color: #5a2e26; background: #24130f; }
  .bad i { background: var(--red); }
  .none { color: var(--mute); }
</style>
