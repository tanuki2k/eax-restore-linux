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
  <div class="view"><JsonView value={json} /></div>
</aside>

<style>
  /* The header is a row of its own and only the file scrolls under it. A sticky header over scrolling text lets a
     hairline of the text show above it when the panel's top lands between two pixels. */
  aside { display: flex; flex-direction: column; min-width: 0; overflow: hidden; background: var(--bg); }
  .side { position: sticky; top: var(--top, 0px); align-self: start; max-height: calc(var(--scroll-h, 100vh) - var(--top, 0px)); border-left: 1px solid var(--line); }
  /* Under the scrolling part (the page's footer), so the page scrollbar ends above it. */
  .bottom { flex: none; max-height: 38vh; border-top: 1px solid var(--line); }
  .top { position: relative; z-index: 1; flex: none; display: flex; gap: 10px; align-items: center; justify-content: space-between; padding: 10px 20px; background: var(--bg); color: var(--mute); font-size: var(--fs-small); }
  .top span { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* Tucked 2px under the opaque header: if WebKit rounds this box's clip edge outwards, the spare pixels land there. */
  .view { flex: 1; min-height: 0; margin-top: -2px; overflow: auto; padding: 2px 20px 16px; }
</style>
