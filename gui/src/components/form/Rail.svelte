<script lang="ts">
  import { editorText } from "../../lib/strings";

  let { json, file }: { json: string; file: string } = $props();
  const t = editorText.form;
</script>

<aside class="rail">
  <div class="top"><h3>{t.preview}</h3><span class="file">{file}</span></div>
  <pre>{json}</pre>
</aside>

<style>
  /* A column of its own beside the form, as tall as the page, with the file's JSON as it will be written. */
  .rail { position: sticky; top: calc(var(--head-h, 62px) + 0px); align-self: start; display: grid; gap: 12px; align-content: start; min-width: 0; max-height: calc(100vh - var(--head-h, 62px)); padding: 18px 20px; overflow: auto; border-left: 1px solid var(--line); }
  .top { display: flex; gap: 10px; align-items: baseline; justify-content: space-between; }
  h3 { font-size: var(--fs-head); font-weight: 600; }
  .file { overflow: hidden; color: var(--mute); font-size: 13px; text-overflow: ellipsis; white-space: nowrap; }
  pre { margin: 0; overflow: auto; color: var(--mute); font: 12px/1.65 var(--mono); }
</style>
