<script lang="ts">
  import Section from "./Section.svelte";
  import SchemaField from "./SchemaField.svelte";
  import Field from "./Field.svelte";
  import Choice from "./Choice.svelte";
  import Optional from "./Optional.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { getAt, pathKey, setAt, type Path } from "../../lib/form/paths";
  import { isUnsaved, revertAt } from "../../lib/form/unsaved";
  import { keeps } from "../../lib/form/visible";
  import { property } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";

  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;
  const field = (...k: string[]) => property(ctx.root, ctx.root, ...k);

  const rating = $derived((getAt(ctx.game, ["compatibility"]) as string | undefined) ?? "");
  const api = $derived((getAt(ctx.game, ["eax", "api"]) as string | undefined) ?? "");
  const bad = $derived(rating === "playable" || rating === "unsupported");
  const ratings = ["", "verified", "playable", "unsupported"] as const;
  const apis = ["directsound3d", "openal"] as const;

  function set(path: Path, v: unknown) {
    setAt(ctx.game, path, v);
    ctx.change();
  }
  const mark = (path: Path) => (isUnsaved(ctx.game, ctx.saved, path) ? ("box" as const) : ("none" as const));
  const undo = (path: Path) =>
    isUnsaved(ctx.game, ctx.saved, path)
      ? () => {
          revertAt(ctx.game, ctx.saved, path);
          ctx.change();
        }
      : undefined;
</script>

{#snippet problem()}
  <SchemaField {ctx} schema={field("eax", "problem")} name="problem" path={["eax", "problem"]} label={(t.problemLabel as Record<string, string>)[rating] ?? t.problemLabel[""]} />
{/snippet}
{#snippet fix()}
  <Optional shown={keeps(ctx, ["eax", "fix"])} link={t.addFix}>
    <SchemaField {ctx} schema={field("eax", "fix")} name="fix" path={["eax", "fix"]} />
  </Optional>
{/snippet}

<Section title={t.parts.rating[0]} why={t.parts.rating[1]}>
  <Field pkey={pathKey(["compatibility"])} error={ctx.errors[pathKey(["compatibility"])]} mark={mark(["compatibility"])} undo={undo(["compatibility"])}>
    <div class="stack">
      <div class="choices row" role="radiogroup" aria-label={t.parts.rating[0]}>
        {#each ratings as r (r)}
          <Choice on={rating === r} rating={r || "unknown"} title={t.ratings[r][0]} help={t.ratings[r][1]} onclick={() => set(["compatibility"], r)} />
        {/each}
      </div>
    </div>
  </Field>
  {#if bad}
    <div class="reveal">
      {@render problem()}
      {@render fix()}
    </div>
  {:else}
    <Optional shown={keeps(ctx, ["eax", "problem"])} link={t.addLimitation}>{@render problem()}</Optional>
    {@render fix()}
  {/if}
</Section>

<Section title={t.parts.sound[0]} why={t.parts.sound[1]}>
  <Field label={t.labels["eax.api"]} help={String(field("eax", "api").description ?? "")} pkey={pathKey(["eax", "api"])} error={ctx.errors[pathKey(["eax", "api"])]} mark={mark(["eax", "api"])} undo={undo(["eax", "api"])}>
    <div class="stack">
      <div class="choices row" role="radiogroup" aria-label={t.labels["eax.api"]}>
        {#each apis as a (a)}
          <Choice on={api === a} title={t.choices["eax.api"][a]} help={t.apiHelp[a]} onclick={() => set(["eax", "api"], a)} />
        {/each}
      </div>
    </div>
  </Field>
  <SchemaField {ctx} schema={field("eax", "versions")} name="versions" path={["eax", "versions"]} />
  <SchemaField {ctx} schema={field("eax", "built_in")} name="built_in" path={["eax", "built_in"]} />
  <SchemaField {ctx} schema={field("eax", "sound_system")} name="sound_system" path={["eax", "sound_system"]} />
</Section>
