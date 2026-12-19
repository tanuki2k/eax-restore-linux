<script lang="ts">
  import { ready, type SubmitCheck } from "../../lib/submit";
  import { submitText as t } from "../../lib/strings";
  import Card from "../ui/Card.svelte";

  let {
    checks,
    selected = $bindable(),
    acks = $bindable(),
    installTick = $bindable(),
    idsTick = $bindable(),
    notes = $bindable(),
    onnote,
  }: {
    checks: SubmitCheck[];
    selected: string;
    acks: Record<string, boolean>;
    installTick: Record<string, boolean>;
    idsTick: Record<string, boolean>;
    notes: Record<string, string>;
    onnote: (id: string, text: string) => void;
  } = $props();

  const current = $derived(checks.find((c) => c.id === selected) ?? checks[0]);
</script>

{#if current}
  <div class="two">
    <Card title={current.name}>
      {#if current.findings.length > 0}
        <div class="personal">
          <strong>{t.check.personal}</strong>
          {#each current.findings as f}
            <div class="finding"><code>{f.where}</code><span>“{f.value}”</span><span>{f.why}</span></div>
          {/each}
          <label class="tick"><input type="checkbox" bind:checked={acks[current.id]} />{t.check.fine}</label>
        </div>
      {:else}
        <p class="help">{t.check.nothingFound}</p>
      {/if}
      <label class="tick"><input type="checkbox" bind:checked={installTick[current.id]} />{t.check.onInstall}</label>
      <label class="tick"><input type="checkbox" bind:checked={idsTick[current.id]} />{t.check.storeIds}</label>
      <textarea rows="3" placeholder={t.check.note} bind:value={notes[current.id]} oninput={() => onnote(current.id, notes[current.id] ?? "")}></textarea>
    </Card>

    <Card title={t.check.list}>
      {#each checks as c (c.id)}
        {@const ok = ready(c, !!acks[c.id])}
        <button class="pick" class:on={c.id === current.id} onclick={() => (selected = c.id)}>
          <span class="name">{c.name}</span>
          <span class="state" class:ok>{ok ? t.check.ready : t.check.needsOk}</span>
        </button>
      {/each}
    </Card>
  </div>
{/if}

<style>
  .two { display: grid; grid-template-columns: 1fr 340px; gap: 22px; align-items: start; }
  .help { margin: 0 0 10px; color: var(--mute); font-size: var(--fs-small); }
  .personal { display: grid; gap: 8px; margin-bottom: 14px; padding: 12px 14px; border: 1px solid var(--warn-line); border-radius: 9px; background: color-mix(in srgb, var(--warn) 9%, var(--bg)); font-size: var(--fs-medium); }
  .finding { display: grid; gap: 2px; }
  .finding span { color: var(--mute); }
  code { color: var(--blue); font-size: var(--fs-small); }
  .tick { display: flex; gap: 10px; align-items: center; padding: 5px 0; color: var(--mute); font-size: var(--fs-medium); }
  input[type="checkbox"] { accent-color: var(--brass); }
  textarea { box-sizing: border-box; width: 100%; margin-top: 10px; resize: vertical; }
  .pick { display: flex; width: 100%; gap: 10px; align-items: center; justify-content: space-between; padding: 9px 10px; border: 1px solid transparent; border-radius: var(--r-btn); background: none; color: var(--text); font: inherit; text-align: left; cursor: pointer; }
  .pick.on { border-color: var(--brass-line); background: var(--brass-bg); }
  .name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .state { padding: 2px 9px; border: 1px solid var(--warn-line); border-radius: 99px; color: var(--warn); font-size: var(--fs-tiny); white-space: nowrap; }
  .state.ok { border-color: var(--teal-line); color: var(--teal); }
</style>
