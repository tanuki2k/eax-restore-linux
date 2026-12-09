<script lang="ts">
  import JsonView from "./JsonView.svelte";
  import Segmented from "../ui/Segmented.svelte";
  import { editorText } from "../../lib/strings";

  /** The file as it will be written, beside the form or under it. */
  let { json, file, dock, ondock }: { json: string; file: string; dock: "side" | "bottom"; ondock: (d: "side" | "bottom") => void } = $props();
  const t = editorText.form;
</script>

<aside class={dock}>
  <div class="top">
    <span>{file}</span>
    <Segmented label={t.dockLabel} options={[{ id: "side", label: t.dockSide }, { id: "bottom", label: t.dockBottom }]} value={dock} onchange={(d) => ondock(d as "side" | "bottom")} />
  </div>
  <JsonView value={json} />
</aside>

<style>
  aside { min-width: 0; overflow: auto; padding: 0 20px 16px; background: var(--bg); }
  .side { position: sticky; top: var(--top, 0px); align-self: start; max-height: calc(var(--scroll-h, 100vh) - var(--top, 0px)); border-left: 1px solid var(--line); }
  /* Under the scrolling part (the page's footer), so the page scrollbar ends above it. */
  .bottom { flex: none; max-height: 38vh; border-top: 1px solid var(--line); }
  .top { position: sticky; top: 0; display: flex; gap: 10px; align-items: center; justify-content: space-between; padding: 10px 0; background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  .top span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
