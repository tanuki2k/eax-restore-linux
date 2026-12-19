<script lang="ts">
  import type { Snippet } from "svelte";
  import type { IconName } from "../../lib/icons";
  import Icon from "./Icon.svelte";

  let { on = false, icon, onclick, children }: { on?: boolean; icon?: IconName; onclick?: () => void; children: Snippet } = $props();
</script>

<button type="button" class:on aria-pressed={on} {onclick}>{#if icon}<span class="ico"><Icon name={icon} size={14} /></span>{/if}{@render children()}</button>

<style>
  button { padding: 5px 13px; border: 1px solid var(--line); border-radius: 99px; background: none; white-space: nowrap; color: var(--mute); font-size: var(--fs-medium); cursor: pointer; }
  .ico { margin-right: 6px; vertical-align: -2px; }
  .ico :global(svg) { display: inline-block; }
  button.on .ico { color: var(--brass); }
  button:hover { color: var(--text); }
  button.on { border-color: var(--line-strong); background: var(--panel2); color: var(--text); }
</style>
