<script lang="ts">
  import SettingDetail from "./SettingDetail.svelte";
  import Button from "../ui/Button.svelte";
  import type { FormCtx, Setting } from "../../lib/form/ctx";
  import { setAt } from "../../lib/form/paths";
  import { isUnsaved } from "../../lib/form/unsaved";
  import { speakersOf } from "../../lib/form/layout";
  import { moveBetween, moveItem } from "../../lib/form/settings";
  import { editorText } from "../../lib/strings";

  type Kind = "audio_settings" | "optional_settings";
  let { ctx, kind }: { ctx: FormCtx; kind: Kind } = $props();
  const t = editorText.form;
  const speakerNames = t.speakers as Record<string, string>;
  const storeNames: Record<string, string> = { steam: "Steam", gog: "GOG" };

  const items = $derived(((ctx.game.game_config as Record<string, unknown> | undefined)?.[kind] ?? []) as Setting[]);
  let picked = $state(0);
  const shown = $derived(Math.min(picked, Math.max(0, items.length - 1)));

  const when = (s: Setting) => [...(s.only_if?.stores ?? []).map((x) => storeNames[x] ?? x), ...speakersOf(s.only_if).map((x) => speakerNames[x] ?? x)].join(", ");
  const problem = (i: number) => Object.keys(ctx.errors).some((k) => k.startsWith(`["game_config","${kind}",${i},`) || k === `["game_config","${kind}",${i}]`);

  // A problem inside another setting selects it.
  $effect(() => {
    const r = ctx.reveal;
    if (r?.[0] === "game_config" && r[1] === kind && typeof r[2] === "number") picked = r[2];
  });

  function put(list: Setting[]) {
    setAt(ctx.game, ["game_config", kind], list, { keep: true });
    ctx.change();
  }
  function add() {
    put([...items, { title: "", reason: "", changes: {} }]);
    picked = items.length - 1;
  }
  function move(i: number, by: -1 | 1) {
    put(moveItem(items, i, by));
    picked = i + by;
  }
  function transfer(i: number) {
    moveBetween(ctx.game, kind, i);
    picked = Math.max(0, i - 1);
    ctx.change();
  }
  function remove(i: number) {
    ctx.ask({
      message: t.deleteSettingAsk(items[i]?.title || t.untitled),
      ok: t.deleteSetting,
      onok: () => {
        put(items.filter((_, j) => j !== i));
        picked = Math.max(0, i - 1);
      },
    });
  }
</script>

{#if items.length === 0}
  <div class="empty" data-path={JSON.stringify(["game_config", kind])}>
    <span>{kind === "audio_settings" ? t.noAudio : t.noOptional}</span>
    <Button onclick={add}>{t.addSetting}</Button>
  </div>
{:else}
  <div class="split" data-path={JSON.stringify(["game_config", kind])}>
    <div class="list">
      {#each items as s, i (s)}
        <button type="button" class="item" class:on={i === shown} aria-current={i === shown} onclick={() => (picked = i)}>
          <span class="tick" class:done={s.verified} title={s.verified ? t.checked : t.notChecked}>{s.verified ? "✓" : "○"}</span>
          <span>
            <b>{s.title || t.newSetting}
              {#if isUnsaved(ctx.game, ctx.saved, ["game_config", kind, i])}<i class="dot edited" aria-hidden="true"></i>{/if}
              {#if problem(i)}<i class="dot problem" aria-hidden="true"></i>{/if}
            </b>
            <small>{when(s) ? t.onlyIf(when(s)) : t.alwaysOffered}</small>
          </span>
        </button>
      {/each}
      <Button onclick={add}>{t.addSetting}</Button>
    </div>
    <!-- Every editor stays mounted and only one shows, so a half-filled change row isn't lost by looking elsewhere. -->
    <div class="editors">
      {#each items as s, i (s)}
        <div hidden={i !== shown}>
          <SettingDetail {ctx} {kind} {s} {i} count={items.length} onmove={(by) => move(i, by)} ontransfer={() => transfer(i)} ondelete={() => remove(i)} />
        </div>
      {/each}
    </div>
  </div>
{/if}

<style>
  .split { display: grid; grid-template-columns: 280px minmax(0, 660px); gap: 24px; align-items: start; padding-top: 18px; }
  .list { display: grid; gap: 6px; }
  .item { display: grid; grid-template-columns: 18px minmax(0, 1fr); gap: 8px; padding: 9px 11px; border: 1px solid var(--line); border-radius: 9px; background: var(--panel); text-align: left; cursor: pointer; }
  .item.on { border-color: var(--brass); background: var(--brass-bg); }
  .tick { color: var(--dim); }
  .tick.done { color: var(--teal); }
  b { display: block; font-weight: 500; line-height: 1.35; overflow-wrap: anywhere; }
  small { display: block; color: var(--mute); font-size: var(--fs-small); }
  .editors { min-width: 0; }
  @container page (max-width: 860px) {
    .split { grid-template-columns: minmax(0, 1fr); gap: 18px; }
    .list { grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); }
  }
</style>
