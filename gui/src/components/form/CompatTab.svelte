<script lang="ts">
  import Section from "./Section.svelte";
  import TweakList from "./TweakList.svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { TWEAKS } from "../../lib/form/layout";
  import { editorText } from "../../lib/strings";

  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;
</script>

<Section title={t.parts.dependencies[0]} why={t.parts.dependencies[1]}>
  <TweakList {ctx} tweaks={TWEAKS.dependencies} />
</Section>
<Section title={t.parts.workarounds[0]} why={t.parts.workarounds[1]}>
  <TweakList {ctx} tweaks={TWEAKS.workarounds} />
</Section>
<p class="hint">{t.tweakNote}</p>
