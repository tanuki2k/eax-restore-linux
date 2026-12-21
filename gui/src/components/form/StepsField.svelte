<script lang="ts">
  import { untrack } from "svelte";
  import ListField from "./ListField.svelte";
  import { stepsOf, textOfSteps } from "../../lib/form/rows";
  import { editorText } from "../../lib/strings";

  let { value, label, onchange }: { value: string; label: string; onchange: (v: string | undefined) => void } = $props();
  const t = editorText.form;
  // About three lines of the game page's 62-character step column; the longest step in the database is 122.
  const STEP_MAX = 180;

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
    <!-- Enter is blocked: a line break would split the step in two when saved. -->
    <textarea
      rows="1"
      maxlength={STEP_MAX}
      aria-label={label}
      value={item}
      onkeydown={(e) => e.key === "Enter" && e.preventDefault()}
      oninput={(e) => update(e.currentTarget.value)}
    ></textarea>
  {/snippet}
</ListField>

<style>
  /* The box grows with its text, so a single-line step stays a single line. */
  textarea { min-height: 0; }
</style>
