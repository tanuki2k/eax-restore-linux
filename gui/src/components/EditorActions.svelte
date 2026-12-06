<script lang="ts">
  import type { Snippet } from "svelte";
  import { ed, rebuild } from "../lib/editorList.svelte";
  import { editorText as t } from "../lib/strings";
  import Button from "./ui/Button.svelte";

  let { children }: { children?: Snippet } = $props();
</script>

<Button onclick={() => (ed.adding = true)}>{t.add}</Button>
{#if ed.tools}<Button disabled={ed.rebuilding} onclick={rebuild}>{ed.rebuilding ? t.rebuilding : t.rebuild}</Button>{/if}
<Button disabled title={t.submitSoon}>{t.submit}</Button>
{@render children?.()}
