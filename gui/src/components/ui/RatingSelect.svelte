<script lang="ts">
  import type { Rating } from "../../lib/api";
  import { strings } from "../../lib/strings";
  import Select from "./Select.svelte";

  /** The rating choices with their icons; `none` is the empty choice's text. */
  let { value = "", none, label, onchange }: { value?: string; none: string; label: string; onchange?: (v: string) => void } = $props();
  const choices = $derived([{ id: "", text: none }, ...(Object.keys(strings.rating) as Rating[]).map((id) => ({ id, text: strings.rating[id], rating: id }))]);
</script>

<Select {value} {choices} {label} {onchange} />
