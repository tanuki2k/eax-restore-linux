<script lang="ts">
  import SchemaField from "./SchemaField.svelte";
  import Rail from "./Rail.svelte";
  import FileCards from "./FileCards.svelte";
  import SettingCards from "./SettingCards.svelte";
  import Confirm from "../Confirm.svelte";
  import type { Schema } from "../../lib/api";
  import { tick as settle } from "svelte";
  import type { FormCtx } from "../../lib/form/ctx";
  import { parseProblem, pathKey, prune, sectionOf, setAt, removeAt, type Path, type Section } from "../../lib/form/paths";
  import { resolveRef } from "../../lib/form/schema";
  import { editorText } from "../../lib/strings";
  import "./form.css";

  let {
    game,
    saved,
    schema,
    problems,
    checking,
    onchange,
  }: {
    game: Record<string, unknown>;
    saved: Record<string, unknown>;
    schema: Schema;
    problems: string[];
    checking: boolean;
    onchange: () => void;
  } = $props();

  const t = editorText.form;
  let section: Section = $state("overview");
  let removing: "steam" | "gog" | null = $state(null);
  // Bumped on every change so the preview and the markers recompute; the game is edited in place.
  let tick = $state(0);

  const fields = $derived((resolveRef(schema, schema).properties ?? {}) as Record<string, Schema>);
  const json = $derived.by(() => {
    void tick; // the game is edited in place, so this is what makes the preview notice
    return JSON.stringify(prune(game), null, 2);
  });
  const marked = $derived(new Set(problems.map((p) => sectionOf(parseProblem(p).path))));
  const storeSchema = $derived(resolveRef(schema, resolveRef(schema, fields.stores).properties?.steam));
  const steamOnly = ["beta_branch", "companion_apps"];

  const stores = ["steam", "gog"] as const;
  const storeName = { steam: "Steam", gog: "GOG" };
  const has = (k: string) => (game.stores as Record<string, unknown> | undefined)?.[k] !== undefined;

  let alsoftCleared = $state(false);
  function alsoftEdited(e: Event) {
    const holder = (e.target as HTMLElement).closest("[data-path]");
    if (!holder || !holder.getAttribute("data-path")?.includes('"alsoft_ini"')) return;
    const install = game.install as Record<string, unknown> | undefined;
    if (install?.alsoft_verified) {
      delete install.alsoft_verified;
      alsoftCleared = true;
      changed();
    }
  }

  function changed() {
    tick++;
    onchange();
  }
  function addStore(k: string) {
    setAt(game, ["stores", k], {}, { keep: true });
    changed();
  }
  function removeStore() {
    if (removing) removeAt(game, ["stores", removing]);
    removing = null;
    changed();
  }

  const overview = ["name", "description", "released", "exe", "compatibility", "eax", "sources", "notes"];
  const tabs: Section[] = ["overview", "stores", "audio", "settings"];

  /** Switches to the problem's section, opens the cards around it, then scrolls to it, flashes it and focuses it. */
  async function jump(problem: string) {
    const { path } = parseProblem(problem);
    section = sectionOf(path);
    revealPath = path;
    await settle();
    await settle();
    // The exact field if it's there, else the nearest thing around it (a missing block shows its parent).
    const all = [...document.querySelectorAll<HTMLElement>("[data-path]")];
    for (let n = path.length; n >= 0; n--) {
      const want = pathKey(path.slice(0, n));
      const el = all.find((e) => e.getAttribute("data-path") === want);
      if (!el) continue;
      el.scrollIntoView({ block: "center", behavior: "smooth" });
      el.classList.add("flash");
      setTimeout(() => el.classList.remove("flash"), 1400);
      el.querySelector<HTMLElement>("input, select, textarea, button")?.focus({ preventScroll: true });
      break;
    }
    revealPath = null;
  }
  let revealPath: Path | null = $state(null);
  const errors = $derived.by(() => {
    const out: Record<string, string> = {};
    for (const p of problems) {
      const { path, message } = parseProblem(p);
      const k = pathKey(path);
      out[k] = out[k] ? `${out[k]} ${message}` : message;
    }
    return out;
  });
  const fctx: FormCtx = {
    get root() { return schema; },
    get game() { return game; },
    get saved() { return saved; },
    get errors() { return errors; },
    get reveal() { return revealPath; },
    change: changed,
  };
</script>

<div class="form">
  <div class="main">
    <nav class="tabs" aria-label="Sections">
      {#each tabs as k}
        <button class:on={section === k} onclick={() => (section = k)}>
          {t.sections[k]}{#if marked.has(k)}<i class="dot" aria-label="has a problem"></i>{/if}
        </button>
      {/each}
    </nav>

    {#if section === "overview"}
      <div class="grid">
        {#each overview as k (k)}
          {#if fields[k]}<SchemaField ctx={fctx} schema={fields[k]} name={k} path={[k]} />{/if}
        {/each}
      </div>
    {:else if section === "stores"}
      <div class="stack">
        {#each stores as k (k)}
          {#if has(k)}
            <div class="group">
              <div class="row">
                <strong>{storeName[k]}</strong>
                <button class="quiet" onclick={() => (removing = k)}>{t.removeStore(storeName[k])}</button>
              </div>
              <div class="grid">
                {#each Object.entries(storeSchema.properties ?? {}) as [f, sub] (f)}
                  {#if k === "steam" || !steamOnly.includes(f)}
                    <SchemaField ctx={fctx} schema={sub as Schema} name={f} path={["stores", k, f]} />
                  {/if}
                {/each}
              </div>
            </div>
          {:else}
            <button class="add" onclick={() => addStore(k)}>+ {t.addStore(storeName[k])}</button>
          {/if}
        {/each}
      </div>
    {:else if section === "audio"}
      <!-- Changing an alsoft.ini value means the old check no longer covers it. -->
      <div oninput={alsoftEdited} onchange={alsoftEdited} role="presentation">
        {#if fields.install}<SchemaField ctx={fctx} schema={fields.install} name="install" path={["install"]} label={t.sections.audio} />{/if}
      </div>
      {#if alsoftCleared}<p class="note" role="status">{t.alsoftCleared}</p>{/if}
    {:else}
      <div class="stack">
        <h3>{t.configFiles}</h3>
        <FileCards ctx={fctx} />
        <SettingCards ctx={fctx} kind="audio_settings" heading={t.audioSettings} />
        <SettingCards ctx={fctx} kind="optional_settings" heading={t.optionalSettings} />
      </div>
    {/if}
  </div>
  <Rail {problems} {json} {checking} onjump={jump} />
</div>

{#if removing}
  <Confirm message={t.removeStoreAsk(storeName[removing])} ok={t.remove} cancel={t.keep} danger onok={removeStore} oncancel={() => (removing = null)} />
{/if}

<style>
  .form { display: grid; grid-template-columns: minmax(0, 1fr) minmax(260px, 340px); gap: 22px; align-items: start; }
  .main { min-width: 0; display: grid; gap: 14px; }
  .tabs { position: sticky; top: var(--head-h, 0px); z-index: 15; display: flex; gap: 4px; border-bottom: 1px solid var(--line); background: var(--bg); }
  .tabs button { position: relative; padding: 8px 14px; border: 0; border-bottom: 2px solid transparent; background: none; color: var(--mute); cursor: pointer; }
  .tabs button.on { color: var(--text); border-bottom-color: var(--brass); }
  .dot { display: inline-block; width: 7px; height: 7px; margin-left: 6px; border-radius: 50%; background: var(--red); }
  .stack { display: grid; gap: 12px; }
  .stack h3 { margin: 4px 0 0; font-size: 14px; }
  .note { margin: 0; color: var(--brass); font-size: 12.5px; }
  :global(.flash) { animation: flash 1.4s ease-out; }
  @keyframes flash { from { background: rgb(224 112 90 / 0.28); } to { background: transparent; } }
  .row { display: flex; justify-content: space-between; align-items: center; }
  .quiet, .add { padding: 5px 10px; border: 1px solid var(--line); border-radius: 7px; background: var(--panel2); color: var(--text); cursor: pointer; }
  .add { justify-self: start; }
</style>
