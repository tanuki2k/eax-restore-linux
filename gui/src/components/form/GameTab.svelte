<script lang="ts">
  import SubTabs from "./SubTabs.svelte";
  import FileCards from "./FileCards.svelte";
  import SettingsPane from "./SettingsPane.svelte";
  import type { FormCtx, Setting } from "../../lib/form/ctx";
  import { isUnsaved } from "../../lib/form/unsaved";
  import { editorText } from "../../lib/strings";

  let { ctx }: { ctx: FormCtx } = $props();
  const t = editorText.form;
  type Sub = "files" | "audio" | "optional";
  const keys = { files: "files", audio: "audio_settings", optional: "optional_settings" } as const;

  const config = $derived((ctx.game.game_config ?? {}) as { files?: Record<string, unknown>; audio_settings?: Setting[]; optional_settings?: Setting[] });
  const counts = $derived({
    files: Object.keys(config.files ?? {}).length,
    audio: config.audio_settings?.length ?? 0,
    optional: config.optional_settings?.length ?? 0,
  });
  let picked: Sub | null = $state(null);
  // Settings need a file to edit, so without one the files page is the only one open (unless settings are already there).
  const locked = (k: Sub) => k !== "files" && counts.files === 0 && counts[k] === 0;
  const sub = $derived<Sub>(picked && !locked(picked) ? picked : counts.files || counts.audio ? "audio" : "files");

  $effect(() => {
    const r = ctx.reveal;
    if (r?.[0] !== "game_config") return;
    const found = (Object.keys(keys) as Sub[]).find((k) => keys[k] === r[1]);
    if (found) picked = found;
  });
</script>

<SubTabs
  value={sub}
  onchange={(id) => (picked = id as Sub)}
  options={(Object.keys(keys) as Sub[]).map((k) => ({
    id: k,
    label: t.gameSubs[k],
    icon: ({ files: "file", audio: "speaker", optional: "plus-circle" } as const)[k],
    count: counts[k],
    disabled: locked(k),
    title: locked(k) ? t.needFileFirst : undefined,
    edited: isUnsaved(ctx.game, ctx.saved, ["game_config", keys[k]]),
    problem: Object.keys(ctx.errors).some((e) => e.startsWith(`["game_config","${keys[k]}"`)),
  }))}
/>

<!-- All three stay mounted, so a half-filled row survives switching between them. -->
<div hidden={sub !== "files"}><FileCards {ctx} /></div>
<div hidden={sub !== "audio"}><SettingsPane {ctx} kind="audio_settings" /></div>
<div hidden={sub !== "optional"}><SettingsPane {ctx} kind="optional_settings" /></div>
