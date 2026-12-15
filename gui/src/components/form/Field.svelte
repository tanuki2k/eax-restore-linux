<script lang="ts">
  import type { Snippet } from "svelte";
  import { editorText } from "../../lib/strings";
  import "./form.css";

  let {
    label = "",
    help = "",
    hint = "",
    wide = false,
    req = false,
    pkey = "",
    error = "",
    mark = "none",
    undo,
    extra,
    children,
  }: {
    label?: string;
    /** The schema's full description, kept behind the "?". */
    help?: string;
    /** One line under the label. */
    hint?: string;
    wide?: boolean;
    req?: boolean;
    pkey?: string;
    error?: string;
    mark?: "none" | "input" | "box";
    undo?: () => void;
    extra?: Snippet;
    children: Snippet;
  } = $props();
  const t = editorText.form;
</script>

<div class="f" class:wide class:inputmark={mark === "input"} class:boxmark={mark === "box"} class:bad={!!error} data-path={pkey || undefined}>
  {#if label}
    <div class="flabel">
      <span>{label}{#if req}<b class="req" aria-hidden="true">*</b>{/if}</span>
      {#if help}<span class="qm" title={help} role="img" aria-label={t.help}>?</span>{/if}
    </div>
  {/if}
  {#if hint}<span class="hint">{hint}</span>{/if}
  <div class="ctl">
    {@render children()}
    {#if extra}{@render extra()}{/if}
  </div>
  {#if error}<div class="err" role="alert">{error}</div>{/if}
  {#if undo}<button type="button" class="addlink" onclick={undo}>{t.undo}</button>{/if}
</div>

<style>
  .bad :global(input), .bad :global(.face), .bad :global(textarea) { border-color: var(--red); }
  .err { color: var(--red); font-size: var(--fs-small); }
</style>
