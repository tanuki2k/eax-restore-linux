<script lang="ts">
  import type { Snippet } from "svelte";
  import "./form.css";

  let {
    label,
    help = "",
    wide = false,
    req = false,
    extra,
    children,
  }: { label: string; help?: string; wide?: boolean; req?: boolean; extra?: Snippet; children: Snippet } = $props();
</script>

<div class="f" class:wide>
  <div class="flabel">
    <span>{label}{#if req}<b class="req" aria-hidden="true">*</b>{/if}</span>
    {#if help}<span class="qm" title={help} role="img" aria-label="What is this?">?</span>{/if}
  </div>
  <div class="ctl">
    {@render children()}
    {#if extra}{@render extra()}{/if}
  </div>
</div>
