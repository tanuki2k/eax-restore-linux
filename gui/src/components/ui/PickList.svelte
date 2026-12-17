<script lang="ts" generics="T extends { name: string; icon?: string | null }">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import type { Snippet } from "svelte";

  /** A bordered list of games to pick one from: its icon, its name and whatever `tail` adds. */
  let {
    items,
    key,
    onpick,
    picked,
    empty,
    tail,
  }: {
    items: T[];
    key: (item: T) => string;
    onpick: (item: T) => void;
    /** Marks the chosen row, for a list that keeps its choice. */
    picked?: T | null;
    empty: string;
    tail: Snippet<[T]>;
  } = $props();
</script>

<ul>
  {#each items as item (key(item))}
    <li><button type="button" class:on={picked === item} aria-pressed={picked === undefined ? undefined : picked === item} onclick={() => onpick(item)}>
      <span class="icon" aria-hidden="true">{item.name.slice(0, 1)}{#if item.icon}<img src={convertFileSrc(item.icon)} alt="" loading="lazy" onerror={(e) => (e.currentTarget as HTMLImageElement).remove()} />{/if}</span>
      <span class="title">{item.name}</span>
      {@render tail(item)}
    </button></li>
  {:else}
    <li class="none">{empty}</li>
  {/each}
</ul>

<style>
  ul { display: grid; gap: 2px; align-content: start; max-height: var(--pick-h, 260px); margin: 0; padding: 4px; overflow: auto; border: 1px solid var(--line); border-radius: var(--r-input); list-style: none; }
  .none { padding: 4px 8px; color: var(--mute); font-size: var(--fs-small); }
  button { display: flex; gap: 10px; align-items: center; width: 100%; padding: 5px 8px; border: 1px solid transparent; border-radius: 6px; background: none; color: var(--text); text-align: left; cursor: pointer; }
  button:hover { background: var(--panel2); }
  button.on { border-color: var(--brass); background: var(--brass-bg); }
  .title { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  /* The first letter shows through when there's no picture, or it fails to load. */
  .icon { position: relative; display: grid; flex: none; place-items: center; width: 24px; height: 24px; overflow: hidden; border-radius: 5px; background: var(--panel2); color: var(--mute); font-size: var(--fs-small); font-weight: 600; }
  .icon img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; background: var(--panel2); }
</style>
