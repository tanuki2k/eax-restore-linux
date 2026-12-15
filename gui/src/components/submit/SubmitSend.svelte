<script lang="ts">
  import { submitText as t } from "../../lib/strings";
  import type { SubmitPhase } from "../../lib/api";
  import Card from "../ui/Card.svelte";

  export interface Progress {
    id: string;
    name: string;
    state: "waiting" | "running" | "done" | "failed";
    phases: SubmitPhase[];
    url?: string;
    error?: string;
  }

  let { items }: { items: Progress[] } = $props();
  const order: SubmitPhase[] = ["fork", "branch", "file", "database", "pull"];
  const finished = $derived(items.filter((i) => i.state === "done" || i.state === "failed").length);
</script>

<Card title={t.send.heading(items.length)}>
  <div class="prog"><b style:width={`${(finished / Math.max(items.length, 1)) * 100}%`}></b></div>
  {#each items as i (i.id)}
    <div class="item">
      <span class="mark" class:ok={i.state === "done"} class:bad={i.state === "failed"}>{i.state === "done" ? "✓" : i.state === "failed" ? "!" : i.state === "running" ? "●" : "○"}</span>
      <div>
        <div class="name">{i.name}</div>
        <div class="sub">{i.state === "done" ? t.send.sent : i.state === "failed" ? (i.error ?? "") : i.state === "running" ? t.send.working : t.send.waiting}</div>
        {#if i.state === "running"}
          <ul>
            {#each order as p, n}
              <li class:done={i.phases.includes(p)} class:now={n === i.phases.length}>
                <span aria-hidden="true">{i.phases.includes(p) ? "✓" : n === i.phases.length ? "●" : "○"}</span>
                {i.phases.includes(p) ? t.send.done[p] : t.send.running[p]}
              </li>
            {/each}
          </ul>
        {/if}
      </div>
    </div>
  {/each}
  <p class="sub">{t.send.firstFork}</p>
</Card>

<style>
  .prog { height: 6px; margin: 0 0 14px; overflow: hidden; border-radius: 99px; background: var(--panel2); }
  .prog b { display: block; height: 100%; background: var(--brass); }
  .item { display: grid; grid-template-columns: 22px 1fr; gap: 10px; padding: 9px 0; border-top: 1px solid var(--line); }
  .mark { color: var(--brass); }
  .mark.ok { color: var(--teal); }
  .mark.bad { color: var(--red); }
  .name { font-weight: 500; }
  .sub { color: var(--mute); font-size: var(--fs-small); }
  ul { margin: 6px 0 0; padding: 0; list-style: none; font-size: var(--fs-small); color: var(--dim); }
  li { display: flex; gap: 8px; padding: 2px 0; }
  li.done { color: var(--mute); }
  li.done span { color: var(--teal); }
  li.now { color: var(--text); }
  li.now span { color: var(--brass); }
</style>
