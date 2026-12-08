<script lang="ts">
  import Field from "./Field.svelte";
  import Choice from "./Choice.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { setAt } from "../../lib/form/paths";
  import { DS_ONLY, usesDirectSound } from "../../lib/form/layout";
  import { revertTweak, tweakUnsaved } from "../../lib/form/marks";
  import { property, resolveRef } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";

  let { ctx, tweaks }: { ctx: FormCtx; tweaks: readonly string[] } = $props();
  const t = editorText.form;

  const ticked = $derived(((ctx.game.install as { tweaks?: string[] } | undefined)?.tweaks ?? []) as string[]);
  const order = $derived((resolveRef(ctx.root, property(ctx.root, ctx.root, "install", "tweaks").items as never).enum ?? []) as string[]);
  const directSound = $derived(usesDirectSound(ctx.game));
  const words = t.tweaks as Record<string, readonly [string, string]>;

  function toggle(name: string) {
    const next = ticked.includes(name) ? ticked.filter((x) => x !== name) : [...ticked, name];
    setAt(ctx.game, ["install", "tweaks"], [...order.filter((x) => next.includes(x)), ...next.filter((x) => !order.includes(x))]);
    ctx.change();
  }
  function undo(name: string) {
    revertTweak(ctx.game, ctx.saved, name);
    ctx.change();
  }
</script>

<div class="choices" data-path={JSON.stringify(["install", "tweaks"])}>
  {#each tweaks as name (name)}
    {@const unsaved = tweakUnsaved(ctx.game, ctx.saved, name)}
    {@const useless = DS_ONLY.includes(name) && !directSound}
    <Field mark={unsaved ? "box" : "none"} undo={unsaved ? () => undo(name) : undefined}>
      <div class="stack">
        <!-- A tick that's already there can still be taken off. -->
        <Choice box on={ticked.includes(name)} disabled={useless && !ticked.includes(name)} title={words[name][0]} help={useless ? t.dsOnly : words[name][1]} onclick={() => toggle(name)} />
      </div>
    </Field>
  {/each}
</div>
