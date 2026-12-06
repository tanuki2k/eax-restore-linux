<script lang="ts">
  import type { Snippet } from "svelte";
  import "./form.css";

  let {
    label,
    help = "",
    wide = false,
    req = false,
    pkey = "",
    error = "",
    unsaved = false,
    extra,
    children,
  }: { label: string; help?: string; wide?: boolean; req?: boolean; pkey?: string; error?: string; unsaved?: boolean; extra?: Snippet; children: Snippet } = $props();
</script>

<div class="f" class:wide class:unsaved class:bad={!!error} data-path={pkey || undefined}>
  <div class="flabel">
    <span>{label}{#if req}<b class="req" aria-hidden="true">*</b>{/if}</span>
    {#if help}<span class="qm" title={help} role="img" aria-label="What is this?">?</span>{/if}
  </div>
  <div class="ctl">
    {@render children()}
    {#if extra}{@render extra()}{/if}
  </div>
  {#if error}<div class="err" role="alert">{error}</div>{/if}
</div>

<style>
  .unsaved { padding: 6px 8px; margin: -6px -8px; border-radius: 8px; background: var(--brass-bg); box-shadow: inset 0 0 0 1px var(--brass-line); }
  .bad :global(input), .bad :global(select), .bad :global(.face), .bad :global(textarea) { border-color: var(--red); }
  .err { color: var(--red); font-size: 12px; }
</style>
