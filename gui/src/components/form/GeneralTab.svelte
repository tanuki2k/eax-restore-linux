<script lang="ts">
  import Section from "./Section.svelte";
  import SchemaField from "./SchemaField.svelte";
  import Button from "../ui/Button.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { property } from "../../lib/form/schema";
  import { hasStoreId } from "../../lib/form/layout";
  import { keeps } from "../../lib/form/visible";
  import { editorText } from "../../lib/strings";

  /** `move` is left out where the build tools aren't there to move a profile. */
  let { ctx, move }: { ctx: FormCtx; move?: { label: string; disabled: boolean; why: string; run: () => void } } = $props();
  const p = editorText.form.parts;
  const field = (k: string) => property(ctx.root, ctx.root, k);
</script>

<Section title={p.game[0]} why={p.game[1]}>
  <SchemaField {ctx} schema={field("name")} name="name" path={["name"]} />
  <SchemaField {ctx} schema={field("description")} name="description" path={["description"]} />
  <div class="two">
    <SchemaField {ctx} schema={field("released")} name="released" path={["released"]} />
    <SchemaField {ctx} schema={field("exe")} name="exe" path={["exe"]} />
  </div>
  {#if !hasStoreId(ctx.game) || keeps(ctx, ["marker_files"])}
    <SchemaField {ctx} schema={field("marker_files")} name="marker_files" path={["marker_files"]} />
  {/if}
</Section>
<Section title={p.player[0]} why={p.player[1]}>
  <SchemaField {ctx} schema={field("notes")} name="notes" path={["notes"]} />
</Section>
<Section title={p.sources[0]} why={p.sources[1]}>
  <SchemaField {ctx} schema={field("sources")} name="sources" path={["sources"]} bare />
</Section>
{#if move}
  <Section title={p.database[0]} why={p.database[1]}>
    <div><Button disabled={move.disabled} title={move.why} onclick={move.run}>{move.label}</Button></div>
  </Section>
{/if}
