<script lang="ts">
  import { isSectioned, rowsToChanges, changesToRows, syncRows, type ChangeRow } from "../../lib/form/settings";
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

  // A rename or an undo made elsewhere changes `changes` under us; show it, or the next edit here would undo it.
  $effect(() => {
    const next = syncRows(rows, changes, formatOf);
    if (next !== rows) rows = next;
  });

  function commit() {
    onchange(rowsToChanges(rows, formatOf));
  }
  const kind = (v: ChangeRow["value"]) => (v === null ? "null" : v === true ? "true" : v === false ? "false" : "text");
  function setKind(r: ChangeRow, k: string) {
    r.value = k === "null" ? null : k === "true" ? true : k === "false" ? false : typeof r.value === "string" ? r.value : "";
    commit();
  }
</script>

{#if names.length === 0 && rows.length === 0}
  <p class="muted">{t.needFile}</p>
{:else}
  <table>
    <thead><tr><th>{t.colFile}</th><th>{t.colSection}</th><th>{t.colKey}</th><th colspan="2">{t.colValue}</th><th></th></tr></thead>
    <tbody>
      {#each rows as r, i}
        <tr>
          <td>
            <select bind:value={r.file} onchange={commit}>
              <option value="">–</option>
              {#each names as n}<option value={n}>{n}</option>{/each}
              {#if r.file && !names.includes(r.file)}<option value={r.file}>{r.file}</option>{/if}
            </select>
          </td>
          <td><input type="text" bind:value={r.section} disabled={!isSectioned(formatOf(r.file))} oninput={commit} /></td>
          <td><input type="text" bind:value={r.key} oninput={commit} /></td>
          <td>
            <select value={kind(r.value)} onchange={(e) => setKind(r, e.currentTarget.value)}>
              <option value="text">{t.valueText}</option>
              <option value="true">{t.valueTrue}</option>
              <option value="false">{t.valueFalse}</option>
              <option value="null">{t.valueNull}</option>
            </select>
          </td>
          <td>{#if typeof r.value === "string"}<input type="text" bind:value={r.value} oninput={commit} />{/if}</td>
          <td><button class="icon" aria-label={t.removeItem} title={t.removeItem} onclick={() => { rows.splice(i, 1); commit(); }}>✕</button></td>
        </tr>
      {/each}
    </tbody>
  </table>
  <button class="add" onclick={() => rows.push({ file: names[0] ?? "", section: "", key: "", value: "" })}>+ {t.addChange}</button>
{/if}

<style>
  table { width: 100%; border-collapse: collapse; }
  th { text-align: left; font-size: 12px; font-weight: 500; color: var(--mute); padding: 2px 4px; }
  td { padding: 2px 4px; }
  input, select { width: 100%; min-width: 0; padding: 5px 8px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel); color: var(--text); font: inherit; }
  input:disabled { opacity: 0.45; }
  .icon, .add { padding: 4px 9px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel2); color: var(--text); cursor: pointer; }
  .add { margin-top: 6px; }
  .muted { color: var(--mute); font-size: 12.5px; }
</style>
