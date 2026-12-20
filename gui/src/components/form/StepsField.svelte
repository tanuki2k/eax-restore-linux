<script lang="ts">
  import { untrack } from "svelte";
  import ListField from "./ListField.svelte";
  import { stepsOf, textOfSteps } from "../../lib/form/rows";
  import { editorText } from "../../lib/strings";

  let { value, label, onchange }: { value: string; label: string; onchange: (v: string | undefined) => void } = $props();
  const t = editorText.form;

  // A blank row lives here only: the file keeps the filled ones, so "Add a step" doesn't vanish before it's typed in.
  let rows = $state(stepsOf(untrack(() => value)));
  $effect(() => {
    if (textOfSteps(rows) !== (value || undefined)) rows = stepsOf(value);
  });
</script>

<ListField
  items={rows}
  blank=""
  addLabel={t.addStep}
  reorder
  numbered
  onchange={(next) => {
    rows = next;
    onchange(textOfSteps(next));
  }}
>
  {#snippet row(item, update)}
    <input type="text" aria-label={label} value={item} oninput={(e) => update(e.currentTarget.value)} />
  {/snippet}
</ListField>
