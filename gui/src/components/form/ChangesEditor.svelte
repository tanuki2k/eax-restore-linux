<script lang="ts">
  import Select from "../ui/Select.svelte";
  import { groupRows, isSectioned, rowsToChanges, changesToRows, syncRows, type ChangeRow } from "../../lib/form/settings";
  import { editorText } from "../../lib/strings";

  let {
    changes,
    files,
    onchange,
  }: { changes: Record<string, unknown>; files: Record<string, { format?: string }>; onchange: (next: Record<string, unknown>) => void } = $props();
  const t = editorText.form;

  const formatOf = (f: string) => files[f]?.format;
  // The rows live here, not derived from `changes` each time: a row that's still blank would vanish.
  // svelte-ignore state_referenced_locally
  let rows: ChangeRow[] = $state(changesToRows(changes, formatOf));
  const names = $derived(Object.keys(files));
  const grouped = $derived(groupRows(rows));
  const unused = $derived(names.filter((n) => !rows.some((r) => r.file === n)));

  // A rename or an undo made elsewhere changes `changes` under us; show it, or the next edit here would undo it.
  $effect(() => {
    const next = syncRows(rows, changes, formatOf);
    if (next !== rows) rows = next;
  });

  let added = 0;
  const commit = () => onchange(rowsToChanges(rows, formatOf));
  const add = (file: string, section: string, fresh?: number) => rows.push({ file, section, key: "", value: "", fresh });
  function remove(row: ChangeRow) {
    rows.splice(rows.indexOf(row), 1);
    commit();
  }
  // Committed when the box is left, not per letter: a half-typed name that matched another section would merge with it.
  function rename(group: ChangeRow[], section: string) {
    for (const r of [...group]) {
      r.section = section;
      delete r.fresh;
    }
    commit();
  }
  const kind = (v: ChangeRow["value"]) => (v === null ? "null" : v === true ? "true" : v === false ? "false" : "text");
  function setKind(r: ChangeRow, k: string) {
    r.value = k === "null" ? null : k === "true" ? true : k === "false" ? false : typeof r.value === "string" ? r.value : "";
    commit();
  }
  const kinds = [
    { id: "text", text: t.valueSet },
    { id: "true", text: t.valueOn },
    { id: "false", text: t.valueOff },
    { id: "null", text: t.valueRemove },
  ];
</script>

{#if names.length === 0 && rows.length === 0}
  <p class="muted">{t.needFileFirst}</p>
{:else}
  {#if rows.length === 0}<p class="muted">{t.noChangesYet}</p>{/if}
  {#each grouped as file (file.file)}
    {@const sectioned = isSectioned(formatOf(file.file))}
    <div class="filehead">{file.file}<span>{formatOf(file.file) ?? ""}</span></div>
    {#each file.groups as group (group.rows[0])}
      <div class="group">
        {#if sectioned}
          <label class="gname">
            <span>{formatOf(file.file) === "registry" ? t.registryKey : t.colSection}</span>
            <input type="text" value={group.section} onchange={(e) => rename(group.rows, e.currentTarget.value)} />
          </label>
        {/if}
        <div class="head" aria-hidden="true"><span>{t.colKey}</span><span>{t.colValue}</span></div>
        {#each group.rows as r (r)}
          <div class="kv">
            <input type="text" aria-label={t.colKey} bind:value={r.key} oninput={commit} />
            <div class="val">
              <Select value={kind(r.value)} label={t.valueType} onchange={(v) => setKind(r, v)} choices={kinds} />
              {#if typeof r.value !== "boolean" && r.value !== null}<input type="text" aria-label={t.colValue} bind:value={r.value} oninput={commit} />{/if}
            </div>
            <button type="button" class="plain" aria-label={t.removeItem} title={t.removeItem} onclick={() => remove(r)}>✕</button>
          </div>
        {/each}
        <button type="button" class="addlink" onclick={() => add(file.file, group.section, group.rows[0].fresh)}>+ {t.addKey}</button>
      </div>
    {/each}
    {#if sectioned}<button type="button" class="addlink" onclick={() => add(file.file, "", ++added)}>+ {t.addSection}</button>{/if}
  {/each}
  {#if unused.length > 0}
    <div class="another">
      <Select value="" label={t.changeAnother} onchange={(v) => v && add(v, "")} choices={[{ id: "", text: t.changeAnother }, ...unused.map((n) => ({ id: n, text: n }))]} />
    </div>
  {/if}
{/if}

<style>
  .filehead { display: flex; gap: 8px; align-items: baseline; font: 500 13px var(--mono); overflow-wrap: anywhere; }
  .filehead span { color: var(--mute); font: var(--fs-small) var(--font); }
  .group { display: grid; gap: 6px; padding: 12px; border: 1px solid var(--line); border-radius: var(--r-card); background: var(--panel); }
  .gname { display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 10px; align-items: center; margin-bottom: 4px; color: var(--mute); font-size: var(--fs-small); }
  input { min-width: 0; width: 100%; font: var(--fs-code) var(--mono); }
  .head, .kv { display: grid; grid-template-columns: minmax(0, 2fr) minmax(0, 3fr) 34px; gap: 6px; align-items: start; }
  .head { color: var(--mute); font-size: var(--fs-small); }
  .val { display: flex; gap: 4px; min-width: 0; }
  .val :global(.rs) { flex: none; width: 130px; }
  .another { max-width: 320px; }
  .another :global(.rs) { width: 100%; }
  @container page (max-width: 640px) {
    .val { flex-direction: column; }
    .val :global(.rs) { width: 100%; }
  }
</style>
